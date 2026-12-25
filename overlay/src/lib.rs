//! Overlay de conquistas dentro do jogo (DirectX 11 ou 12). No Elden Ring também desenha o mapa interativo em cima do mapa do próprio jogo;
//! no Baldur's Gate 3, marca o passo e o que falta no minimapa e no mapa grande.
//! Só liga se o tracker abriu o jogo: a variável TRACKER_OVERLAY aponta para os dados que ele grava.
mod categorias;
mod controle;
mod eldenring;
mod mapa;
mod minimapa;
mod pinos;
mod tema;
#[cfg(test)]
mod foto;
use idioma::{tf, tr};
use hudhook::hooks::{dx11::ImguiDx11Hooks, dx12::ImguiDx12Hooks};
use hudhook::imgui::{Condition, Context, FontConfig, FontGlyphRanges, FontId, FontSource, StyleColor, StyleVar, Ui, WindowFlags};
use hudhook::windows::Win32::Foundation::HINSTANCE;
use hudhook::windows::Win32::System::Threading::GetCurrentProcessId;
use hudhook::windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use hudhook::windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetSystemMetrics, GetWindowThreadProcessId, SM_CYSCREEN};
use hudhook::imgui::Io;
use hudhook::{Hudhook, ImguiRenderLoop, MessageFilter, RenderContext};
use serde::Deserialize;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{fs, thread};

#[derive(Deserialize, Default)]
struct Passo { #[serde(default)] id: serde_json::Value, nome: String, local: Option<String>, como: Option<Vec<String>>, aviso: Option<String>, #[serde(default)] fase: Option<String>, /** Graças de onde sair, a melhor primeiro. */ #[serde(default)] graca: Option<Vec<u32>>, /** Flag do objetivo. */ #[serde(default)] ponto: Option<u32>, /** Nome, quantos pede e quantos você tem. */ #[serde(default)] leve: Option<(String, u32, u32)> }
#[derive(Deserialize, Default)]
struct Evento { nome: String, quando: u64 }
#[derive(Deserialize, Default)]
struct Dados { cor: Option<String>, /** Teclas de mapa, tamanho, passo anterior e próximo. */ #[serde(default)] teclas: Option<[String; 4]>, #[serde(default)] claro: bool, #[serde(default)] ingles: bool, /** O que foi personalizado no tracker. */ #[serde(default)] cores: tema::Cores, feitas: u32, total: u32, contadores: Vec<(String, u32, u32)>, passos: Vec<Passo>, eventos: Vec<Evento>, #[serde(default)] manual: Vec<String>, #[serde(default)] itens: Vec<String> }

#[derive(PartialEq, Clone, Copy)]
enum Modo { Compacto, Completo, Oculto }
struct Hud { arquivo: PathBuf, mini: Option<minimapa::Minimapa>, mtime: Option<SystemTime>, lido: Instant, dados: Dados, modo: Modo, passo: usize, teclas: [bool; 4], /** O passo está sendo mostrado no mapa; qual dos lugares dele. */ rota: Option<usize>, pedido: Option<Instant>, /** O jogo não atendeu da primeira vez. */ de_novo: bool, recado: Option<(&'static str, Instant)>, destinos: Vec<pinos::Destino>, vistos: Option<(Instant, usize)>, /** Uma família por jeito de escrever: comum, a da Edição e a do Comando. */ fontes: Option<Fontes>, escala: f32, avisou: bool, pinos: Option<pinos::Pinos> }
#[derive(Clone, Copy)]
pub struct Fontes { normal: FontId, titulo: FontId, forte: FontId, pequena: FontId }

// FontId guarda um ponteiro, mas o Hud só é usado na thread de desenho do jogo.
unsafe impl Send for Hud {}
unsafe impl Sync for Hud {}

const BRANCO: [f32; 4] = [0.95, 0.955, 0.97, 1.0];
const FUNDO: [f32; 4] = [0.055, 0.06, 0.08, 1.0];

/// O id do passo pode ser número ou texto.
fn chave(v: &serde_json::Value) -> String { v.as_str().map_or_else(|| v.to_string(), String::from) }
/// "Shift+Delete": código da tecla e se pede Shift.
fn tecla(t: &str) -> (i32, bool) {
    let (com, n) = t.strip_prefix("Shift+").map_or((false, t), |n| (true, n));
    (match n { "Insert" => 0x2d, "Delete" => 0x2e, "End" => 0x23, "Home" => 0x24, "Pause" => 0x13, _ => n.strip_prefix('F').and_then(|n| n.parse::<i32>().ok()).map_or(0xff, |n| 0x6f + n) }, com)
}

/// "#rrggbb" do jogo.json; azul claro se o jogo não definir.
fn cor(c: &Option<String>) -> [f32; 4] {
    let n = c.as_deref().and_then(|c| u32::from_str_radix(c.trim_start_matches('#'), 16).ok()).unwrap_or(0x8ab4ff);
    [(n >> 16 & 255) as f32 / 255.0, (n >> 8 & 255) as f32 / 255.0, (n & 255) as f32 / 255.0, 1.0]
}

const FLAGS: WindowFlags = WindowFlags::NO_DECORATION.union(WindowFlags::NO_INPUTS).union(WindowFlags::NO_NAV).union(WindowFlags::NO_MOVE).union(WindowFlags::ALWAYS_AUTO_RESIZE).union(WindowFlags::NO_SAVED_SETTINGS).union(WindowFlags::NO_FOCUS_ON_APPEARING);

impl Hud {
    fn new(arquivo: PathBuf) -> Self {
        let pinos = (|| eldenring::aqui().then_some(pinos::Pinos::novo(arquivo.parent()?, arquivo.file_stem()?.to_str()?.strip_prefix("overlay-")?)))();
        let mini = (|| minimapa::aqui().then_some(minimapa::Minimapa::novo(arquivo.parent()?.join(arquivo.file_stem()?.to_str()?.strip_prefix("overlay-")?))))();
        let mut h = Hud { pinos, mini, arquivo, mtime: None, lido: Instant::now(), dados: Dados::default(), modo: Modo::Compacto, passo: 0, teclas: [false; 4], rota: None, pedido: None, de_novo: false, recado: None, destinos: vec![], vistos: None, fontes: None, escala: 1.0, avisou: false };
        h.reler();
        h
    }
    fn reler(&mut self) {
        self.lido = Instant::now();
        let m = fs::metadata(&self.arquivo).and_then(|m| m.modified()).ok();
        if m.is_none() || m == self.mtime { return; }
        if let Some(d) = fs::read_to_string(&self.arquivo).ok().and_then(|t| serde_json::from_str::<Dados>(&t).ok()) {
            idioma::usa(d.ingles);
            // Mantém o passo que o jogador estava olhando, se ele ainda falta.
            let atual = self.dados.passos.get(self.passo).map(|p| p.nome.clone());
            self.passo = d.passos.iter().position(|p| Some(&p.nome) == atual.as_ref()).unwrap_or(0);
            if let Some(p) = &mut self.pinos { p.progresso(&d.manual, &d.itens); }
            tema::Tema::usa(d.claro, cor(&d.cor), &d.cores);
            self.dados = d; self.mtime = m; self.vistos = None;
        }
    }
    fn teclado(&mut self) {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)); }
        let foco = pid == unsafe { GetCurrentProcessId() };
        // F7, F8, F9, F10 (ou as teclas do jogo): os mesmos comandos de R3 com o direcional.
        let shift = unsafe { GetAsyncKeyState(0x10) } < 0;
        let dados = controle::comandos();
        let mut quer = if foco { dados } else { 0 };
        for i in 0..4 {
            // Bit alto: apertada agora. Bit baixo: apertada desde a última leitura (toque mais curto que um quadro).
            // Lê mesmo sem foco, para um toque dado em outra janela não valer ao voltar.
            let (tecla, com) = self.dados.teclas.as_ref().map_or((0x76 + i as i32, false), |t| tecla(&t[i]));
            // Só diferencia o Shift quando a mesma tecla faz as duas coisas.
            let vale = self.dados.teclas.is_none() || com == shift;
            let k = unsafe { GetAsyncKeyState(tecla) } as u16;
            let agora = foco && k & 0x8000 != 0;
            if foco && vale && k & 0x8001 != 0 && !self.teclas[i] {
                quer |= [controle::BAIXO, controle::CIMA, controle::ESQUERDA, controle::DIREITA][i];
            }
            self.teclas[i] = agora;
        }
        // No mapa grande do BG3, a mesma tecla abre e recolhe o menu de categorias.
        if quer & controle::CIMA != 0 && let Some(m) = self.mini.as_mut().filter(|m| m.tela == minimapa::Tela::Grande) { m.menu.recolhe(); }
        else if quer & controle::CIMA != 0 { self.modo = match self.modo { Modo::Compacto => Modo::Completo, Modo::Completo => Modo::Oculto, Modo::Oculto => Modo::Compacto }; }
        let n = self.dados.passos.len();
        if n == 0 { return; }
        if quer & controle::ESQUERDA != 0 { self.passo = (self.passo + n - 1) % n; }
        if quer & controle::DIREITA != 0 { self.passo = (self.passo + 1) % n; }
        let trocou = quer & (controle::ESQUERDA | controle::DIREITA) != 0;
        if trocou { self.vistos = None; }
        if quer & controle::BAIXO != 0 || trocou && self.rota.is_some() { self.mostra(trocou); }
    }
    /// Onde ficam a graça e o objetivo do passo; refaz de vez em quando, porque uma graça pode ter sido achada.
    fn lugares(&mut self) {
        if self.vistos.is_some_and(|(q, p)| p == self.passo && q.elapsed() < Duration::from_secs(2)) { return; }
        self.vistos = Some((Instant::now(), self.passo));
        self.destinos = self.dados.passos.get(self.passo).zip(self.pinos.as_ref()).map_or(vec![], |(p, m)| m.destinos(p.graca.as_deref().unwrap_or(&[]), p.ponto));
        if let Some(r) = &mut self.rota { *r = (*r).min(self.destinos.len().saturating_sub(1)); }
    }
    /// Leva o mapa do jogo até o passo: primeiro a graça; de novo, o objetivo. Abre o mapa se ele estiver fechado.
    fn mostra(&mut self, outro: bool) {
        if let Some(m) = &mut self.mini {
            if outro { return; }
            m.mostra = (m.mostra + 1) % 3;
            let tem = self.dados.passos.get(self.passo).is_some_and(|p| m.tem(&chave(&p.id)));
            self.recado = Some((match m.mostra { 0 => tr("No mapa: o passo e o que falta"), 1 if tem => tr("No mapa: só o passo"), 1 => tr("Este passo não tem um lugar no mapa."), _ => tr("No mapa: nada") }, Instant::now()));
            return;
        }
        let Some(pinos) = &mut self.pinos else { return };
        pinos.fecha = true;
        let aberto = mapa::agora().is_some();
        self.vistos = None;
        self.lugares();
        if self.destinos.is_empty() { self.recado = Some((tr("Este passo não tem um lugar no mapa."), Instant::now())); self.rota = None; return; }
        let k = match self.rota { Some(k) if aberto && !outro => (k + 1) % self.destinos.len(), _ => 0 };
        self.rota = Some(k);
        mapa::ir(self.destinos[k].p, self.destinos[k].camada);
        if !aberto {
            (self.pedido, self.de_novo) = (Some(Instant::now()), false);
            if controle::em_uso() { controle::abre_mapa(); } else { self.recado = Some((tr("Abra o mapa: ele vai direto para o lugar."), Instant::now())); }
        }
    }
}

impl ImguiRenderLoop for Hud {
    fn initialize<'a>(&'a mut self, ctx: &mut Context, _: &'a mut dyn RenderContext) {
        ctx.set_ini_filename(None);
        self.escala = (unsafe { GetSystemMetrics(SM_CYSCREEN) } as f32 / 1080.0).clamp(0.8, 2.5);
        let mut add = |file: &str, px: f32| fs::read(format!("C:\\Windows\\Fonts\\{file}")).ok().map(|d| ctx.fonts().add_font(&[FontSource::TtfData { data: &d, size_pixels: px,
            config: Some(FontConfig { glyph_ranges: FontGlyphRanges::from_slice(&[0x20, 0xFF, 0x2010, 0x2026, 0x2190, 0x2193, 0]), ..Default::default() }) }]));
        let (comum, forte, e) = ("segoeui.ttf", "segoeuib.ttf", self.escala);
        self.fontes = (|| Some(Fontes { normal: add(comum, 17. * e)?, titulo: add(forte, 20. * e)?, forte: add(forte, 16. * e)?, pequena: add(comum, 14.5 * e)? }))();
    }

    fn before_render<'a>(&'a mut self, _: &mut Context, r: &'a mut dyn RenderContext) { if let Some(p) = &mut self.pinos { p.carrega(r); } if let Some(m) = &mut self.mini { m.carrega(r); } }
    /// Com o mouse em cima do menu, o clique e a roda são dele, não do mapa do jogo.
    fn message_filter(&self, _: &Io) -> MessageFilter { if self.mini.as_ref().is_some_and(|m| m.menu.segura()) { MessageFilter::InputMouse | MessageFilter::InputRaw } else { MessageFilter::empty() } }

    fn render(&mut self, ui: &mut Ui) {
        if !self.avisou { self.avisou = true; let _ = fs::write(self.arquivo.with_extension("ok"), "ok"); }
        if self.lido.elapsed() > Duration::from_millis(250) { self.reler(); }
        self.teclado();
        let e = self.escala;
        let [larg, _] = ui.io().display_size;
        let agora = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        let (tm, fontes) = (tema::agora(), self.fontes);
        let _base = fontes.map(|f| ui.push_font(f.normal));
        let _estilo = (ui.push_style_var(StyleVar::WindowPadding([16.0 * e, 14.0 * e])), ui.push_style_var(StyleVar::WindowRounding(tm.raio * e)), ui.push_style_var(StyleVar::WindowBorderSize(0.0)),
            ui.push_style_color(StyleColor::WindowBg, tm.fundo), ui.push_style_color(StyleColor::PlotHistogram, tm.cor), ui.push_style_color(StyleColor::FrameBg, tm.veu(0.14)), ui.push_style_var(StyleVar::FrameRounding(4.0 * e)), ui.push_style_color(StyleColor::Text, tm.texto));
        let destaque = tm.cor;
        if let Some(m) = &mut self.mini { m.desenha(ui, fontes, self.dados.passos.get(self.passo).map(|p| chave(&p.id)).as_deref()); }
        // O minimapa do Baldur's Gate 3 mora no canto: o painel fica embaixo dele.
        let mut y = if self.mini.is_some() { 742. * (larg / 3840.).min(ui.io().display_size[1] / 2160.) } else { 18. * e };

        let novos: Vec<&str> = self.dados.eventos.iter().filter(|v| agora.saturating_sub(v.quando) < 12_000).map(|v| v.nome.as_str()).collect();
        if !novos.is_empty() {
            let _c = (ui.push_style_color(StyleColor::WindowBg, destaque), ui.push_style_color(StyleColor::Text, tm.sobre));
            ui.window("##feito").position([larg - 18.0 * e, y], Condition::Always).position_pivot([1.0, 0.0]).bg_alpha(0.96).flags(FLAGS).build(|| {
                ui.text(tr("Concluído"));
                let _t = fontes.map(|f| ui.push_font(f.titulo));
                for n in novos { ui.text(n); }
                y += ui.window_size()[1] + 10.0 * e;
            });
        }
        self.lugares();
        let rota = self.rota.zip(self.dados.passos.get(self.passo)).filter(|_| !self.destinos.is_empty()).map(|(em, p)| pinos::Rota { titulo: tf!("Passo {} de {}", self.passo + 1, self.dados.passos.len()), nome: p.nome.clone(), destinos: self.destinos.clone(), em });
        // Com o mapa do jogo aberto, o canto é da ficha do ponto.
        let no_mapa = self.pinos.as_mut().is_some_and(|p| p.desenha(ui, fontes, destaque, rota.as_ref()));
        if no_mapa { self.pedido = None; self.recado = self.recado.filter(|r| r.0 == tr("Este passo não tem um lugar no mapa.")); }
        else if let Some(q) = self.pedido {
            if controle::em_uso() && !self.de_novo && q.elapsed() > Duration::from_millis(1200) { self.de_novo = true; controle::abre_mapa(); }
            if controle::em_uso() && q.elapsed() > Duration::from_millis(2500) && self.recado.is_none() { self.recado = Some((tr("O mapa não abriu agora. Abra quando der: ele vai direto para o lugar."), Instant::now())); }
            if q.elapsed() > Duration::from_secs(20) { self.pedido = None; self.rota = None; }
        } else { self.rota = None; }
        self.recado = self.recado.filter(|r| r.1.elapsed() < Duration::from_secs(5));
        if let Some((t, _)) = self.recado {
            ui.window("##recado").position([larg / 2.0, 96.0 * e], Condition::Always).position_pivot([0.5, 0.0]).bg_alpha(0.95).flags(FLAGS).build(|| ui.text(t));
        }
        if no_mapa { return; }
        if self.modo != Modo::Oculto && self.mini.as_ref().is_none_or(|m| m.tela != minimapa::Tela::Outra) { self.cartao(ui, y); }
    }
}

impl Hud {
    /// O passo numa pílula fina, uma linha só, que se abre para baixo. `y` é onde ela começa.
    fn cartao(&self, ui: &Ui, y: f32) {
        let (e, tm, d) = (self.escala, tema::agora(), &self.dados);
        let f = self.fontes;
        let [larg, alt] = ui.io().display_size;
        // No mapa grande, só a linha curta, no meio embaixo: os lados são do jogo.
        let grande = self.mini.as_ref().is_some_and(|m| m.tela == minimapa::Tela::Grande);
        let controle = self.pinos.is_some() && controle::em_uso();
        let eu = self.pinos.as_ref().and_then(|p| p.eu());
        let cheio = self.modo == Modo::Completo && !grande;
        let com = |id: Option<FontId>, s: &dyn Fn()| { let _f = id.map(|x| ui.push_font(x)); s(); };
        let pinta = |c: [f32; 4], t: &str| { let _c = ui.push_style_color(StyleColor::Text, c); ui.text_wrapped(t); };
        let cinza = |t: &str| pinta(tm.cinza, t);
        let caixa = |id: &str, pos: [f32; 2], f: &dyn Fn()| {
            let (pos, eixo) = if grande { ([larg / 2., alt - 18. * e], [0.5, 1.]) } else { (pos, [1., 0.]) };
            ui.window(id).position(pos, Condition::Always).position_pivot(eixo).bg_alpha(if cheio { tm.alfa.max(0.94) } else { tm.alfa }).flags(FLAGS).build(f);
        };
        let feitas = tf!("{} de {} conquistas", d.feitas, d.total);
        let Some(p) = d.passos.get(self.passo) else {
            caixa("##tracker", [larg - 18. * e, y], &|| ui.text(&feitas));
            return;
        };

        // De onde sair e a que distância está o objetivo.
        let longe = |x: &pinos::Destino| match eu { Some((p, c)) if c == x.camada => format!("{}, {}", pinos::metros((x.p[0] - p[0]).hypot(x.p[1] - p[1])), pinos::rumo(x.p[0] - p[0], x.p[1] - p[1])), Some(_) => [tr("na superfície"), tr("no subterrâneo"), tr("na Terra das Sombras")][x.camada.min(2) as usize].into(), None => String::new() };
        let distancia = self.destinos.iter().find(|x| !x.graca).or(self.destinos.first()).map(|o| (o.graca, longe(o))).filter(|x| !x.1.is_empty()).map(|(g, t)| format!("{} {t}", if g { tr("Você está a:") } else { tr("Objetivo:") }));
        let (no_mapa, longe) = (self.mini.as_ref().and_then(|m| m.lugar(&chave(&p.id))), self.mini.as_ref().and_then(|m| m.distancia(&chave(&p.id))));
        let distancia = distancia.or(longe.map(|t| format!("{} {t}", tr("Objetivo:"))));
        let lugar = || {
            if let Some((n, v)) = no_mapa { cinza(n); if let Some(v) = v { cinza(&tf!("Viagem: {}", v)); } } else if let Some(l) = &p.local { cinza(l); }
            if let Some(g) = self.destinos.iter().find(|x| x.graca) {
                ui.dummy([0.0, 2.0 * e]);
                ui.text_wrapped(tf!("Graça: {}", g.nome));
                // Na tela inicial o jogo ainda não diz o que já foi encontrado.
                if !g.achada && eldenring::jogador().is_some() {
                    cinza(tr("Ainda não encontrada"));
                    if cheio && let Some(o) = self.destinos.iter().skip(1).find(|x| x.graca) { cinza(&tf!("A mais perto que você tem: {}", o.nome)); }
                }
            }
            if self.mini.is_none() && let Some(t) = &distancia { cinza(t); }
            if let Some((n, q, tem)) = &p.leve { pinta(if tem >= q { tm.cinza } else { tm.legivel([1.0, 0.62, 0.5, 1.0]) }, &tf!("Leve {} {} (você tem {})", q, n, tem)); }
        };
        let proprias = d.teclas.as_ref().map(|t| tf!("{} mapa   {} tamanho   {} e {} passo", t[0], t[1], t[2], t[3]));
        let teclas = if let Some(t) = &proprias { t.as_str() } else if controle { tr("R3 com   ↓ mapa   ← → passo   ↑ tamanho") } else if self.pinos.is_some() { tr("F7 mapa   F8 tamanho   F9 F10 passo") } else { tr("F8 tamanho   F9 F10 passo") };
        let como = || {
            for (i, c) in p.como.iter().flatten().enumerate() { ui.text_wrapped(format!("{}. {c}", i + 1)); }
            if let Some(a) = &p.aviso { ui.dummy([0.0, 2.0 * e]); pinta(tm.tinta, &tf!("Atenção: {}", a)); }
        };
        // Duas colunas: metade da altura.
        let contadores = |larg: f32, x0: f32| for l in d.contadores.chunks(2) {
            for (k, (n, f, t)) in l.iter().enumerate() {
                let x = x0 + (larg / 2. + 5.) * k as f32;
                if k > 0 { ui.same_line_with_pos(x * e); }
                ui.text_colored(tm.cinza, n); ui.same_line_with_pos((x + larg / 2. - 50.) * e); ui.text(format!("{f}/{t}"));
            }
        };
        let resto = || {
            if let Some(f) = &p.fase { cinza(&tf!("Parte: {}", f)); let depois: Vec<&str> = d.passos.iter().skip(self.passo + 1).take(2).map(|p| p.nome.as_str()).collect(); if !depois.is_empty() { cinza(&tf!("Depois: {}", depois.join(", "))); } }
        };

        let _s = ui.push_style_var(StyleVar::WindowPadding([26. * e, 13. * e]));
        caixa("##passo", [larg - 18. * e, y], &|| {
            let w = if cheio { 640. } else { 0. };
            com(f.map(|f| f.titulo), &|| ui.text(&p.nome));
            if let Some(t) = distancia.as_ref().map(|t| t.trim_start_matches(tr("Objetivo:")).trim_start_matches(tr("Você está a:")).trim_start()).or(p.local.as_deref().filter(|_| !cheio)) { ui.same_line_with_spacing(0., 16. * e); ui.align_text_to_frame_padding(); ui.text_colored(tm.cinza, t); }
            let l = if cheio { w } else { ui.window_size()[0] / e - 52. };
            if cheio { let _w = ui.push_text_wrap_pos_with_pos((w + 26.) * e); lugar(); ui.dummy([w * e, 5. * e]); como(); ui.dummy([0., 5. * e]); contadores(w, 26.); resto(); cinza(&format!("{feitas}   {teclas}")); ui.dummy([0., 5. * e]); }
            // O fio do progresso fecha a pílula.
            if l > 40. { let (o, t) = (ui.window_pos(), ui.window_size()); let (a, b, h) = (o[0] + 26. * e, o[0] + t[0] - 26. * e, o[1] + t[1] - 7. * e); let dl = ui.get_window_draw_list(); dl.add_line([a, h], [b, h], tm.veu(0.16)).thickness(3. * e).build(); dl.add_line([a, h], [a + (b - a) * d.feitas as f32 / d.total.max(1) as f32, h], tm.cor).thickness(3. * e).build(); }
        });
    }
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllMain(module: HINSTANCE, reason: u32, _: *mut std::ffi::c_void) -> i32 {
    if reason == 1 {
        let m = module.0 as usize;
        thread::spawn(move || {
            let Some(arquivo) = std::env::var_os("TRACKER_OVERLAY") else { return };
            if let Some(d) = std::path::Path::new(&arquivo).parent() { eldenring::iniciar(d.into()); minimapa::iniciar(d.into()); }
            let (b, h) = (Hudhook::builder(), Hud::new(arquivo.into()));
            let b = if std::env::var("TRACKER_API").is_ok_and(|a| a == "dx11") { b.with::<ImguiDx11Hooks>(h) } else { b.with::<ImguiDx12Hooks>(h) };
            let _ = b.with_hmodule(HINSTANCE(m as _)).build().apply();
        });
    }
    1
}
