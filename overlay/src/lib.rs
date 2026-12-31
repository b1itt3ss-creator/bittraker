//! Overlay de conquistas dentro do jogo (DirectX 11 ou 12). No Elden Ring também desenha o mapa interativo em cima do mapa do próprio jogo;
//! no Baldur's Gate 3, marca o passo e o que falta no minimapa e no mapa grande; no Abiotic Factor e nos Dark Souls, que não têm mapa, traz um.
//! Só liga se o tracker abriu o jogo: a variável TRACKER_OVERLAY aponta para os dados que ele grava.
mod abiotic;
mod abiotic_feito;
mod alvo;
mod busca;
mod bussola;
mod categorias;
mod controle;
mod cyberpunk;
mod darksouls1;
mod darksouls2;
mod darksouls3;
mod eldenring;
mod entidades;
mod feito;
mod mapa;
mod minimapa;
mod osiris;
mod painel;
mod pinos;
mod souls;
#[cfg(feature = "controle-falso")]
mod teste;
mod tema;
#[cfg(test)]
mod foto;
use idioma::{tf, tr};
use hudhook::hooks::{dx11::ImguiDx11Hooks, dx12::ImguiDx12Hooks};
use hudhook::imgui::{Condition, Context, FontConfig, FontGlyphRanges, FontId, FontSource, StyleColor, StyleVar, Ui, WindowFlags};
use hudhook::windows::Win32::Foundation::HINSTANCE;
use hudhook::windows::Win32::System::Threading::GetCurrentProcessId;
use hudhook::windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use hudhook::windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CYSCREEN};
use hudhook::imgui::Io;
use hudhook::{Hudhook, ImguiRenderLoop, MessageFilter, RenderContext};
use serde::Deserialize;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{fs, thread};

/// Uma parada do passo: onde, quem ou o quê, os números das etapas (vazio: é preciso antes) e o que fazer.
#[derive(Deserialize, Clone)]
pub struct Etapa { p: [f32; 3], n: String, k: Vec<usize>, t: Vec<String>, /** Graças de onde se chega aqui, da melhor para a pior. */ #[serde(default)] de: Vec<u32> }
#[derive(Deserialize, Default)]
struct Passo { #[serde(default)] etapas: Vec<Etapa>, /** Etapa em que você está. */ #[serde(default)] atual: Option<usize>, /** Por que não dá mais neste ciclo. */ #[serde(default)] perdido: Option<String>, #[serde(default)] antes: Vec<String>, #[serde(default)] duvida: Option<String>, /** O jogo confirma que ainda dá. */ #[serde(default)] da_pra: Option<bool>, #[serde(default)] id: serde_json::Value, nome: String, local: Option<String>, como: Option<Vec<String>>, aviso: Option<String>, /** Graças de onde sair, a melhor primeiro. */ #[serde(default)] graca: Option<Vec<u32>>, /** Flag do objetivo. */ #[serde(default)] ponto: Option<u32>, /** Nome, quantos pede e quantos você tem. */ #[serde(default)] leve: Option<(String, u32, u32)> }
#[derive(Deserialize, Default)]
struct Evento { nome: String, quando: u64 }
#[derive(Deserialize, Default)]
struct Dados { cor: Option<String>, /** Teclas de mapa, tamanho, passo anterior e próximo. */ #[serde(default)] teclas: Option<[String; 4]>, #[serde(default)] claro: bool, #[serde(default)] ingles: bool, /** O que foi personalizado no tracker. */ #[serde(default)] cores: tema::Cores, feitas: u32, total: u32, contadores: Vec<(String, u32, u32)>, passos: Vec<Passo>, eventos: Vec<Evento>, /** O que a pessoa desligou no tracker: "mapa", "passos", "bordas". */ #[serde(default)] sem: Vec<String>, #[serde(default)] manual: Vec<String>, #[serde(default)] itens: Vec<String> }

#[derive(PartialEq, Clone, Copy)]
enum Modo { Compacto, Completo, /** Só o ponto na bússola. */ Ponto, Oculto }
struct Hud { arquivo: PathBuf, /** A última vez que o Esc era da pesquisa. */ pesquisou: Option<Instant>, esc: bool, mini: Option<minimapa::Minimapa>, guia: Option<abiotic::Guia>, mtime: Option<SystemTime>, lido: Instant, dados: Dados, modo: Modo, passo: usize, teclas: [bool; 4], /** O passo está sendo mostrado no mapa; qual dos lugares dele. */ rota: Option<usize>, pedido: Option<Instant>, /** O jogo não atendeu da primeira vez. */ de_novo: bool, recado: Option<(String, Instant)>, destinos: Vec<pinos::Destino>, vistos: Option<(Instant, usize)>, /** Uma família por jeito de escrever: comum, a da Edição e a do Comando. */ fontes: Option<Fontes>, escala: f32, avisou: bool, pinos: Option<pinos::Pinos> }
#[derive(Clone, Copy)]
pub struct Fontes { normal: FontId, titulo: FontId, forte: FontId, pequena: FontId }

/// Desenha uma parte do overlay. Se ela falhar, só ela é desligada: um erro que saísse daqui fecharia o jogo.
fn protege(arquivo: &std::path::Path, f: impl FnOnce()) -> bool {
    let Err(e) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) else { return true };
    let t = e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|t| t.to_string())).unwrap_or_default();
    let _ = fs::write(arquivo.with_extension("falha"), t);
    false
}
#[cfg(test)]
#[test]
fn falha_no_desenho_nao_sai() {
    let a = std::env::temp_dir().join(format!("bittraker-falha-{}.json", std::process::id()));
    assert!(protege(&a, || {}) && !protege(&a, || panic!("lista {}", 1)));
    assert_eq!(fs::read_to_string(a.with_extension("falha")).unwrap(), "lista 1");
    let _ = fs::remove_file(a.with_extension("falha"));
}

// FontId guarda um ponteiro, mas o Hud só é usado na thread de desenho do jogo.
unsafe impl Send for Hud {}
unsafe impl Sync for Hud {}

const BRANCO: [f32; 4] = [0.95, 0.955, 0.97, 1.0];
const FUNDO: [f32; 4] = [0.055, 0.06, 0.08, 1.0];

/// O id do passo pode ser número ou texto.
fn chave(v: &serde_json::Value) -> String { v.as_str().map_or_else(|| v.to_string(), String::from) }
/// "Shift+Delete", "M": código da tecla e se pede Shift.
fn tecla(t: &str) -> (i32, bool) {
    let (com, n) = t.strip_prefix("Shift+").map_or((false, t), |n| (true, n));
    (match n { "Insert" => 0x2d, "Delete" => 0x2e, "End" => 0x23, "Home" => 0x24, "Pause" => 0x13, _ if n.len() == 1 => n.as_bytes()[0] as i32, /* Jogo sem essa tecla. */ "" => 0, _ => n.strip_prefix('F').and_then(|n| n.parse::<i32>().ok()).map_or(0xff, |n| 0x6f + n) }, com)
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
        let guia = (|| (abiotic::aqui() || souls::aqui() || cyberpunk::aqui()).then_some(abiotic::Guia::novo(arquivo.parent()?.join(arquivo.file_stem()?.to_str()?.strip_prefix("overlay-")?))))();
        let mut h = Hud { pinos, mini, guia, arquivo, pesquisou: None, esc: false, mtime: None, lido: Instant::now(), dados: Dados::default(), modo: Modo::Compacto, passo: 0, teclas: [false; 4], rota: None, pedido: None, de_novo: false, recado: None, destinos: vec![], vistos: None, fontes: None, escala: 1.0, avisou: false };
        h.reler();
        h
    }
    fn liga(&self, qual: &str) -> bool { !self.dados.sem.iter().any(|s| s == qual) }
    fn reler(&mut self) {
        self.lido = Instant::now();
        let m = fs::metadata(&self.arquivo).and_then(|m| m.modified()).ok();
        if m.is_none() || m == self.mtime { return; }
        if let Some(d) = fs::read_to_string(&self.arquivo).ok().and_then(|t| serde_json::from_str::<Dados>(&t).ok()) {
            idioma::usa(d.ingles);
            // Mantém o passo que o jogador estava olhando, se ele ainda falta.
            let atual = self.dados.passos.get(self.passo).map(|p| chave(&p.id));
            self.passo = d.passos.iter().position(|p| Some(chave(&p.id)) == atual).unwrap_or(0);
            if let Some(p) = &mut self.pinos { p.progresso(&d.manual, &d.itens); }
            tema::Tema::usa(d.claro, cor(&d.cor), &d.cores);
            self.dados = d; self.mtime = m; self.vistos = None;
        }
    }
    fn teclado(&mut self) {
        let foco = controle::na_frente();
        // F7, F8, F9, F10 (ou as teclas do jogo): os mesmos comandos de R3 com o direcional.
        let shift = unsafe { GetAsyncKeyState(0x10) } < 0;
        let dados = controle::comandos();
        let mut quer = if foco { dados } else { 0 };
        let teclas: Option<Vec<_>> = self.dados.teclas.as_ref().map(|t| t.iter().map(|t| tecla(t)).collect());
        // Uma letra também serve para escrever: não vale no chat nem com um menu do jogo aberto.
        // Na pesquisa do menu, todas as teclas são do campo.
        let campo = [self.mini.as_mut().map(|m| &mut m.menu), self.guia.as_mut().map(|g| &mut g.menu)].map(|m| m.map(|m| &mut m.busca)).into_iter().chain([self.pinos.as_mut().map(|p| &mut p.busca)]).flatten().map(|m| m.teclado()).fold(hudhook::typing::Wants::default(), |a, b| hudhook::typing::Wants { text: a.text || b.text, esc: a.esc || b.esc });
        hudhook::typing::set(campo);
        // Com o mapa do tracker na tela o jogo não recebe nada. Esc limpa a pesquisa e, sem ela, fecha o mapa.
        let aberto = self.guia.as_ref().is_some_and(|g| g.aberto);
        hudhook::typing::cover(aberto);
        if campo.esc { self.pesquisou = Some(Instant::now()); }
        let esc = unsafe { GetAsyncKeyState(0x1b) } < 0;
        if esc && !self.esc && foco && aberto && self.pesquisou.is_none_or(|q| q.elapsed() > Duration::from_millis(200)) && let Some(g) = &mut self.guia { g.abre(None); }
        self.esc = esc;
        let escreve = self.guia.as_mut().is_some_and(|g| g.escreve(foco));
        // A letra que abre o mapa é só nossa: no Dark Souls II ela também troca a pegada da arma. Num menu ou no chat, volta a ser do jogo.
        let letra = teclas.as_ref().map_or(0, |t| t[0].0);
        hudhook::typing::own(if foco && self.guia.is_some() && !escreve && self.liga("mapa") && (0x41..=0x5a).contains(&letra) { letra as u32 } else { 0 });
        for i in 0..4 {
            // Bit alto: apertada agora. Bit baixo: apertada desde a última leitura (toque mais curto que um quadro).
            // Lê mesmo sem foco, para um toque dado em outra janela não valer ao voltar.
            let (tecla, com) = teclas.as_ref().map_or((0x76 + i as i32, false), |t| t[i]);
            // Só diferencia o Shift quando a mesma tecla faz as duas coisas.
            let vale = tecla != 0 && !campo.text && (com == shift || !teclas.as_ref().is_some_and(|t| t.contains(&(tecla, !com)))) && !(escreve && (0x30..=0x5a).contains(&tecla));
            let k = unsafe { GetAsyncKeyState(tecla) } as u16;
            let agora = foco && k & 0x8000 != 0;
            if foco && vale && k & 0x8001 != 0 && !self.teclas[i] {
                quer |= [controle::BAIXO, controle::CIMA, controle::ESQUERDA, controle::DIREITA][i];
            }
            self.teclas[i] = agora;
        }
        let (mapa, passos) = (self.liga("mapa"), self.liga("passos"));
        // No mapa grande do BG3, a mesma tecla abre e recolhe o menu de categorias.
        if quer & controle::CIMA != 0 && mapa && let Some(m) = self.mini.as_mut().filter(|m| m.tela == minimapa::Tela::Grande) { m.menu.recolhe(); }
        else if quer & controle::CIMA != 0 && let Some(g) = self.guia.as_mut().filter(|g| g.aberto || g.do_jogo.is_some()) { g.menu.recolhe(); }
        // No mapa, com a mira em algo dentro de uma masmorra, o mesmo comando leva à porta dela.
        else if quer & controle::CIMA != 0 && mapa && self.pinos.as_mut().is_some_and(|p| p.vai_entrada()) {}
        else if quer & controle::CIMA != 0 && passos {
            self.modo = match self.modo { Modo::Compacto => Modo::Completo, Modo::Completo if self.pinos.is_some() || self.guia.is_some() => Modo::Ponto, Modo::Completo | Modo::Ponto => Modo::Oculto, Modo::Oculto => Modo::Compacto };
            // O painel não gasta uma linha com as teclas: elas aparecem ao abrir.
            self.recado = match self.modo { Modo::Ponto => Some((if self.guia.is_some() { tr("Só a marca verde no lugar do passo.") } else { tr("Só o ponto verde na bússola.") }.into(), Instant::now())), Modo::Completo => Some((self.teclas(), Instant::now())), _ => None };
        }
        if quer & controle::BAIXO != 0 && self.guia.is_some() {
            quer &= !controle::BAIXO;
            let id = self.dados.passos.get(self.passo).map(|p| chave(&p.id));
            let id = id.filter(|_| passos);
            if let Some(g) = self.guia.as_mut().filter(|_| mapa && abiotic::Guia::abre_mapa()) { if g.pronto() { g.abre(id.as_deref()); } else { self.recado = Some((tr("O mapa ainda não ficou pronto. Deixe o Bittraker aberto.").into(), Instant::now())); } }
        }
        // Com a rota toda feita, no minimapa ainda se escolhe o que aparece.
        if !passos || self.dados.passos.is_empty() && self.mini.is_none() { return; }
        let n = self.dados.passos.len().max(1);
        if quer & controle::ESQUERDA != 0 { self.passo = (self.passo + n - 1) % n; }
        if quer & controle::DIREITA != 0 { self.passo = (self.passo + 1) % n; }
        let trocou = quer & (controle::ESQUERDA | controle::DIREITA) != 0;
        if trocou { self.vistos = None; let id = self.dados.passos.get(self.passo).map(|p| chave(&p.id)); if let Some(g) = self.guia.as_mut().filter(|g| g.aberto) { g.vai_passo(id.as_deref()); } }
        if quer & controle::BAIXO != 0 || trocou && self.rota.is_some() { self.mostra(trocou); }
    }
    /// Onde ficam a graça e o objetivo do passo; refaz de vez em quando, porque uma graça pode ter sido achada.
    fn lugares(&mut self) {
        if self.vistos.is_some_and(|(q, p)| p == self.passo && q.elapsed() < Duration::from_secs(2)) { return; }
        self.vistos = Some((Instant::now(), self.passo));
        if !self.liga("passos") { self.destinos.clear(); self.rota = None; return; }
        self.destinos = self.dados.passos.get(self.passo).zip(self.pinos.as_ref()).map_or(vec![], |(p, m)| m.destinos(p.graca.as_deref().unwrap_or(&[]), p.ponto, &p.etapas));
        if let Some(r) = &mut self.rota { *r = (*r).min(self.destinos.len().saturating_sub(1)); }
    }
    /// Leva o mapa do jogo até o passo: primeiro a graça; de novo, o objetivo. Abre o mapa se ele estiver fechado.
    fn mostra(&mut self, outro: bool) {
        let mapa = self.liga("mapa");
        if let Some(m) = &mut self.mini {
            if outro { return; }
            m.mostra = (m.mostra + 1) % 3;
            // Sem o mapa interativo, só há o passo para mostrar.
            if !mapa && m.mostra == 0 { m.mostra = 1; }
            let tem = self.dados.passos.get(self.passo).is_some_and(|p| m.tem(&chave(&p.id)));
            self.recado = Some((match m.mostra { 0 => tr("No mapa: o passo e o que falta"), 1 if tem => tr("No mapa: só o passo"), 1 => tr("Este passo não tem um lugar no mapa."), _ => tr("No mapa: nada") }.into(), Instant::now()));
            return;
        }
        let Some(pinos) = &mut self.pinos else { return };
        pinos.fecha = true;
        let aberto = mapa::agora().is_some();
        self.vistos = None;
        self.lugares();
        if self.destinos.is_empty() { self.recado = Some((tr("Este passo não tem um lugar no mapa.").into(), Instant::now())); self.rota = None; return; }
        let k = match self.rota { Some(k) if aberto && !outro => (k + 1) % self.destinos.len(), _ => 0 };
        self.rota = Some(k);
        mapa::ir(self.destinos[k].p, self.destinos[k].camada);
        if !aberto {
            (self.pedido, self.de_novo) = (Some(Instant::now()), false);
            if controle::em_uso() { controle::abre_mapa(); } else { self.recado = Some((tr("Abra o mapa: ele vai direto para o lugar.").into(), Instant::now())); }
        }
    }
}

impl ImguiRenderLoop for Hud {
    fn initialize<'a>(&'a mut self, ctx: &mut Context, _: &'a mut dyn RenderContext) {
        ctx.set_ini_filename(None);
        self.escala = (unsafe { GetSystemMetrics(SM_CYSCREEN) } as f32 / 1080.0).clamp(0.8, 2.5);
        let mut add = |file: &str, px: f32| fs::read(format!("C:\\Windows\\Fonts\\{file}")).ok().map(|d| ctx.fonts().add_font(&[FontSource::TtfData { data: &d, size_pixels: px,
            config: Some(FontConfig { glyph_ranges: FontGlyphRanges::from_slice(&[0x20, 0xFF, 0x2010, 0x2026, 0x2190, 0x2193, 0]), ..Default::default() }) }]));
        // O Proton não traz a Segoe.
        let (comum, forte) = if std::path::Path::new(r"C:\Windows\Fonts\segoeui.ttf").exists() { ("segoeui.ttf", "segoeuib.ttf") } else { ("tahoma.ttf", "tahomabd.ttf") };
        let e = self.escala;
        self.fontes = (|| Some(Fontes { normal: add(comum, 17. * e)?, titulo: add(forte, 20. * e)?, forte: add(forte, 16. * e)?, pequena: add(comum, 14.5 * e)? }))();
    }

    fn before_render<'a>(&'a mut self, _: &mut Context, r: &'a mut dyn RenderContext) { if let Some(p) = &mut self.pinos { p.carrega(r); } if let Some(m) = &mut self.mini { m.carrega(r); } if let Some(g) = &mut self.guia { g.carrega(r); } }
    /// Com o mouse em cima do menu, o clique e a roda são dele, não do mapa do jogo.
    fn message_filter(&self, _: &Io) -> MessageFilter { if self.guia.as_ref().is_some_and(|g| g.aberto) || self.mini.as_ref().is_some_and(|m| m.menu.segura()) { MessageFilter::InputMouse | MessageFilter::InputRaw }
        // No mapa do próprio jogo o teclado continua dele, mesmo com o mouse no menu: Esc fecha o mapa.
        else if self.guia.as_ref().is_some_and(|g| g.do_jogo.is_some() && g.menu.segura()) { MessageFilter::InputMouse | MessageFilter::InputRawMouse }
        // Em cima de um pino, só o clique é nosso: a roda e o resto continuam do jogo.
        else if self.mini.as_ref().is_some_and(|m| m.segura_pino()) { MessageFilter::InputLeftButton } else { MessageFilter::empty() } }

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
        let (mapa, passos) = (self.liga("mapa"), self.liga("passos"));
        let id = self.dados.passos.get(self.passo).filter(|_| passos).map(|p| chave(&p.id));
        if let Some(m) = &mut self.mini && !protege(&self.arquivo, || m.desenha(ui, fontes, id.as_deref(), mapa)) { self.mini = None; }
        if let Some(g) = &mut self.guia {
            if g.tecla.is_empty() { g.tecla = self.dados.teclas.as_ref().map_or("F7".into(), |t| t[0].clone()); }
            // Desligado no tracker com o mapa aberto: fecha.
            if !mapa && g.aberto { g.abre(None); }
            if !protege(&self.arquivo, || g.desenha(ui, fontes, id.as_deref(), passos && self.modo != Modo::Oculto, mapa, e)) { self.guia = None; return; }
            // O mapa ocupa a tela toda. Num menu do jogo ou carregando, nada por cima.
            if g.aberto || g.do_jogo.is_some() || !g.jogando { return; }
        }
        // O minimapa do Baldur's Gate 3 mora no canto: o painel fica embaixo dele.
        let mut y = if self.mini.is_some() { 742. * (larg / 3840.).min(ui.io().display_size[1] / 2160.) } else if self.guia.is_some() && self.aberto() { 236. * e } else { 18. * e };

        let novos: Vec<&str> = self.dados.eventos.iter().filter(|v| passos && agora.saturating_sub(v.quando) < 12_000).map(|v| v.nome.as_str()).collect();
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
        let no_mapa = self.pinos.as_mut().is_some_and(|p| { p.desligado = !mapa; p.desenha(ui, fontes, destaque, rota.as_ref()) });
        if no_mapa { self.pedido = None; self.recado = self.recado.take().filter(|r| r.0 == tr("Este passo não tem um lugar no mapa.")); }
        else if let Some(q) = self.pedido {
            if controle::em_uso() && !self.de_novo && q.elapsed() > Duration::from_millis(1200) { self.de_novo = true; controle::abre_mapa(); }
            if controle::em_uso() && q.elapsed() > Duration::from_millis(2500) && self.recado.is_none() { self.recado = Some((tr("O mapa não abriu agora. Abra quando der: ele vai direto para o lugar.").into(), Instant::now())); }
            if q.elapsed() > Duration::from_secs(20) { self.pedido = None; self.rota = None; }
        } else { self.rota = None; }
        self.recado = self.recado.take().filter(|r| r.1.elapsed() < Duration::from_secs(5));
        if let Some((t, _)) = &self.recado {
            // No Elden Ring, embaixo da bússola do jogo.
            let y = if self.pinos.is_some() { 186. } else { 96. };
            ui.window("##recado").position([larg / 2.0, y * e], Condition::Always).position_pivot([0.5, 0.0]).bg_alpha(0.95).flags(FLAGS).build(|| ui.text(t));
        }
        if no_mapa || !passos { return; }
        // O ponto verde na bússola do jogo aponta para a etapa atual, se ela está no mesmo mapa que você.
        if self.modo != Modo::Oculto && let Some(o) = self.destinos.iter().find(|x| !x.graca).or(self.destinos.first()) && let Some(a) = bussola::olhar()
            && let Some((p, c)) = self.eu() && c == o.camada { bussola::desenha(ui, fontes, a, (o.p[0] - p[0], o.p[1] - p[1])); }
        if matches!(self.modo, Modo::Compacto | Modo::Completo) && self.mini.as_ref().is_none_or(|m| m.tela != minimapa::Tela::Outra) { if self.aberto() { self.painel(ui, y); } else { self.cartao(ui, y); } }
    }
}

impl Hud {
    /// Onde você está no mapa.
    fn eu(&self) -> Option<([f32; 2], u8)> {
        #[cfg(test)]
        if let Some(v) = foto::eu() { return Some(([v[0], v[1]], v[2] as u8)); }
        self.pinos.as_ref()?.eu()
    }
    /// O passo numa pílula fina, uma linha só. `y` é onde ela começa.
    fn cartao(&self, ui: &Ui, y: f32) {
        let (e, tm, d) = (self.escala, tema::agora(), &self.dados);
        let [larg, alt] = ui.io().display_size;
        // No mapa grande, só a linha curta, no meio embaixo: os lados são do jogo.
        let grande = self.mini.as_ref().is_some_and(|m| m.tela == minimapa::Tela::Grande);
        let eu = self.eu();
        let caixa = |id: &str, pos: [f32; 2], f: &dyn Fn()| {
            let (pos, eixo) = if grande { ([larg / 2., alt - 18. * e], [0.5, 1.]) } else if self.guia.is_some() { ([larg / 2., pos[1]], [0.5, 0.]) } else { (pos, [1., 0.]) };
            ui.window(id).position(pos, Condition::Always).position_pivot(eixo).bg_alpha(tm.alfa).flags(FLAGS).build(f);
        };
        let Some(p) = d.passos.get(self.passo) else {
            caixa("##tracker", [larg - 18. * e, y], &|| ui.text(tf!("{} de {} conquistas", d.feitas, d.total)));
            return;
        };
        // A que distância está a etapa atual.
        let longe = |x: &pinos::Destino| match eu { Some((p, c)) if c == x.camada => format!("{}, {}", pinos::metros((x.p[0] - p[0]).hypot(x.p[1] - p[1])), pinos::rumo(x.p[0] - p[0], x.p[1] - p[1])), Some(_) => [tr("na superfície"), tr("no subterrâneo"), tr("na Terra das Sombras")][x.camada.min(2) as usize].into(), None => String::new() };
        let distancia = self.destinos.iter().find(|x| !x.graca).or(self.destinos.first()).map(|o| (o, longe(o))).filter(|x| !x.1.is_empty()).map(|(o, t)| if o.t.is_empty() { t } else { format!("{}: {t}", o.nome) })
            .or(self.mini.as_ref().and_then(|m| m.distancia(&chave(&p.id)))).or(self.guia.as_ref().and_then(|g| g.distancia(&chave(&p.id)))).or(p.local.clone());

        // Das maiúsculas ao fio, a mesma folga em cima e embaixo: 13,5.
        let _s = ui.push_style_var(StyleVar::WindowPadding([26. * e, 7.8 * e]));
        caixa("##passo", [larg - 18. * e, y], &|| {
            { let _f = self.fontes.map(|f| ui.push_font(f.titulo)); ui.text(&p.nome); }
            if let Some(t) = &distancia { ui.same_line_with_spacing(0., 16. * e); let [x, y] = ui.cursor_pos(); /* letra menor: desce até a mesma linha de base */ ui.set_cursor_pos([x, y + 2.4 * e]); ui.text_colored(tm.cinza, t); }
            // O fio do progresso, embaixo do texto.
            ui.set_cursor_pos([26. * e, 42. * e]); ui.dummy([0., 0.]);
            let (o, t) = (ui.window_pos(), ui.window_size()); let (a, b, h) = (o[0] + 26. * e, o[0] + t[0] - 26. * e, o[1] + 33.5 * e);
            if b - a > 40. * e { let dl = ui.get_window_draw_list(); dl.add_line([a, h], [b, h], tm.veu(0.16)).thickness(3. * e).build(); dl.add_line([a, h], [a + (b - a) * d.feitas as f32 / d.total.max(1) as f32, h], tm.cor).thickness(3. * e).build(); }
        });
    }
}

/// O jogo já tem uma janela na tela?
fn janela() -> bool { janela_do_jogo() != 0 }
fn janela_do_jogo() -> usize {
    use hudhook::windows::core::BOOL;
    use hudhook::windows::Win32::Foundation::{HWND, LPARAM};
    use hudhook::windows::Win32::UI::WindowsAndMessaging::{EnumWindows, IsWindowVisible};
    unsafe extern "system" fn cada(h: HWND, l: LPARAM) -> BOOL { unsafe { let mut p = 0; hudhook::windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(h, Some(&mut p)); if p == GetCurrentProcessId() && IsWindowVisible(h).as_bool() { *(l.0 as *mut usize) = h.0 as usize; } } true.into() }
    let mut tem = 0usize;
    let _ = unsafe { EnumWindows(Some(cada), LPARAM(&mut tem as *mut usize as isize)) };
    tem
}

#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllMain(module: HINSTANCE, reason: u32, _: *mut std::ffi::c_void) -> i32 {
    if reason == 1 {
        let m = module.0 as usize;
        thread::spawn(move || {
            let Some(arquivo) = std::env::var_os("TRACKER_OVERLAY") else { return };
            let souls = souls::qual();
            #[cfg(feature = "controle-falso")]
            teste::iniciar(souls.is_some());
            if souls.is_some() {
                // O jogo ainda nem começou a rodar: primeiro a rede, depois esperar a janela.
                darksouls3::sem_rede(PathBuf::from(&arquivo).with_extension("rede"));
                while !janela() { thread::sleep(Duration::from_millis(200)); }
                thread::sleep(Duration::from_secs(4));
            }
            let sem = fs::read_to_string(&arquivo).ok().and_then(|t| serde_json::from_str::<Dados>(&t).ok()).map(|d| { idioma::usa(d.ingles); d.sem }).unwrap_or_default();
            let tem = |q: &str| !sem.iter().any(|s| s == q);
            if let Some(d) = std::path::Path::new(&arquivo).parent() { if souls == Some(souls::Qual::Dois) && tem("bordas") { darksouls2::iniciar(d.into()); } souls::iniciar(d.into()); darksouls3::iniciar(d.into(), tem("bordas")); eldenring::iniciar(d.into()); minimapa::iniciar(d.into()); osiris::iniciar(d.into()); abiotic::iniciar(d.into()); cyberpunk::iniciar(d.into()); }
            // Mapa e passos desligados no tracker: aqui dentro fica só o que não aparece.
            if !tem("mapa") && !tem("passos") { let _ = std::fs::write(PathBuf::from(&arquivo).with_extension("ok"), ""); return; }
            let (b, h) = (Hudhook::builder(), Hud::new(arquivo.into()));
            let b = if std::env::var("TRACKER_API").is_ok_and(|a| a == "dx11") { b.with::<ImguiDx11Hooks>(h) } else { b.with::<ImguiDx12Hooks>(h) };
            let _ = b.with_hmodule(HINSTANCE(m as _)).build().apply();
        });
    }
    1
}
