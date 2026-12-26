//! Menu do mapa (Baldur's Gate 3 e Abiotic Factor): liga e desliga cada categoria, como num mapa interativo.
use idioma::{tf, tr};
use crate::{cor, tema, Fontes, BRANCO, FUNDO};
use hudhook::imgui::{FontId, MouseButton, TextureId, Ui};
use hudhook::windows::Win32::Foundation::POINT;
use hudhook::windows::Win32::Graphics::Gdi::ScreenToClient;
use hudhook::windows::Win32::System::Threading::GetCurrentProcessId;
use hudhook::windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use hudhook::windows::Win32::UI::WindowsAndMessaging::{GetCursorInfo, GetForegroundWindow, GetWindowThreadProcessId, CURSORINFO};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Deserialize, Default)]
pub struct Cat { id: String, pub n: String, #[serde(default)] off: bool, #[serde(default)] mede: bool, cor: String }
/// Nome, cor e categorias.
#[derive(Deserialize, Default)]
pub struct Grupo(String, String, Vec<usize>);
#[derive(Deserialize, Serialize, Default)]
struct Escolha { ligadas: Vec<String>, fechados: Vec<String>, tudo: bool, recolhido: bool }
#[derive(Clone, Copy, PartialEq)]
enum Linha { Faltam, Mostrar, Esconder, Grupo(usize), Cat(usize) }

pub struct Menu {
    salvo: PathBuf, cats: Vec<Cat>, grupos: Vec<Grupo>, pub cores: Vec<[f32; 4]>,
    pub ligadas: Vec<bool>, fechados: HashSet<usize>, /** Mostra também o que já foi pego. */ pub tudo: bool, recolhido: bool, antes: Option<Vec<bool>>,
    /** Feitos e total de cada categoria no nível de agora. */ pub conta: Vec<[u32; 2]>, total: [u32; 2],
    rolagem: f32, pub mouse: [f32; 2], sobre: bool, /** Clique novo fora do menu, neste quadro. */ pub fora: bool, /** O botão foi apertado em cima do menu. */ meu: bool, botao: [bool; 2], /** Quando foi o último clique: as duas leituras podem ver o mesmo. */ ultimo: [Option<Instant>; 2],
}
fn com(c: [f32; 4], a: f32) -> [f32; 4] { [c[0], c[1], c[2], c[3] * a] }

impl Menu {
    pub fn novo(salvo: PathBuf) -> Self { Menu { salvo, cats: vec![], grupos: vec![], cores: vec![], ligadas: vec![], fechados: HashSet::new(), tudo: false, recolhido: false, antes: None, conta: vec![], total: [0; 2], rolagem: 0., mouse: [-1.; 2], sobre: false, fora: false, meu: false, botao: [false; 2], ultimo: [None; 2] } }
    /// Categorias que o tracker mandou. A escolha de antes continua valendo.
    pub fn recebe(&mut self, cats: Vec<Cat>, grupos: Vec<Grupo>) {
        let e: Escolha = fs::read(&self.salvo).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| Escolha { ligadas: cats.iter().filter(|c| !c.off).map(|c| c.id.clone()).collect(), fechados: vec![tr("Consumo").into()], ..Default::default() });
        self.ligadas = cats.iter().map(|c| e.ligadas.contains(&c.id)).collect();
        self.fechados = (0..grupos.len()).filter(|&g| e.fechados.contains(&grupos[g].0)).collect();
        (self.tudo, self.recolhido) = (e.tudo, e.recolhido);
        self.cores = cats.iter().map(|c| cor(&Some(c.cor.clone()))).collect();
        self.conta = vec![[0; 2]; cats.len()];
        (self.cats, self.grupos) = (cats, grupos);
    }
    /// Conta os pontos do nível: categorias de cada um e se já foi feito.
    pub fn soma<'a>(&mut self, pontos: impl Iterator<Item = (&'a [usize], bool)>) {
        self.conta.fill([0; 2]); self.total = [0; 2];
        for (gs, feito) in pontos {
            for g in gs { if let Some(c) = self.conta.get_mut(*g) { c[0] += feito as u32; c[1] += 1; } }
            // Um ponto em duas categorias conta uma vez só no total.
            if gs.iter().any(|g| self.cats.get(*g).is_some_and(|c| c.mede)) { self.total[0] += feito as u32; self.total[1] += 1; }
        }
    }
    fn grava(&self) {
        let e = Escolha { ligadas: self.cats.iter().zip(&self.ligadas).filter(|c| *c.1).map(|c| c.0.id.clone()).collect(), fechados: self.fechados.iter().map(|g| self.grupos[*g].0.clone()).collect(), tudo: self.tudo, recolhido: self.recolhido };
        let _ = fs::write(&self.salvo, serde_json::to_string(&e).unwrap_or_default());
    }
    pub fn recolhe(&mut self) { self.recolhido = !self.recolhido; self.grava(); }
    /// O mouse está no menu: o jogo não deve receber o clique. Um arrasto que começou no mapa continua sendo dele.
    pub fn segura(&self) -> bool { if self.botao[0] || self.botao[1] { self.meu } else { self.sobre } }
    pub fn solta(&mut self) { (self.sobre, self.meu) = (false, false); }
    /// O primeiro ligado entre as categorias de um ponto.
    pub fn mostra(&self, g: &[usize], feito: bool) -> Option<usize> { if feito && !self.tudo { return None; } g.iter().copied().find(|c| self.ligadas.get(*c) == Some(&true)) }

    fn linhas(&self) -> Vec<Linha> {
        let mut l = vec![Linha::Faltam, Linha::Mostrar, Linha::Esconder];
        for (g, x) in self.grupos.iter().enumerate() {
            let cs: Vec<usize> = x.2.iter().copied().filter(|c| self.conta.get(*c).is_some_and(|n| n[1] > 0)).collect();
            if cs.is_empty() { continue; }
            l.push(Linha::Grupo(g));
            if !self.fechados.contains(&g) { l.extend(cs.into_iter().map(Linha::Cat)); }
        }
        l
    }
    /// `outra`: botão direito, ou a palavra à direita do grupo.
    fn aciona(&mut self, l: Linha, outra: bool) {
        match l {
            Linha::Faltam => self.tudo = !self.tudo,
            Linha::Mostrar => { self.ligadas.fill(true); self.antes = None }
            Linha::Esconder => { self.ligadas.fill(false); self.antes = None }
            Linha::Grupo(g) if outra => {
                let cs: Vec<usize> = self.grupos[g].2.iter().copied().filter(|c| self.conta[*c][1] > 0).collect();
                let on = cs.iter().all(|c| self.ligadas[*c]);
                for c in cs { self.ligadas[c] = !on; }
                self.antes = None;
            }
            Linha::Grupo(g) => if !self.fechados.remove(&g) { self.fechados.insert(g); },
            Linha::Cat(c) if outra => {
                // Só esta; de novo, volta o que estava ligado antes.
                if self.ligadas[c] && self.ligadas.iter().filter(|l| **l).count() == 1 { if let Some(a) = self.antes.take() { self.ligadas = a; } } else { let a = std::mem::replace(&mut self.ligadas, vec![false; self.cats.len()]); self.antes.get_or_insert(a); self.ligadas[c] = true; }
            }
            Linha::Cat(c) => { self.ligadas[c] = !self.ligadas[c]; self.antes = None }
        }
        self.grava();
    }
    /// Lê o mouse. Devolve os cliques novos: esquerdo e direito.
    fn cliques(&mut self, ui: &Ui, dentro: impl Fn([f32; 2]) -> bool) -> [bool; 2] {
        let (mut pid, mut c) = (0, POINT::default());
        let dono = unsafe { GetForegroundWindow() };
        unsafe { GetWindowThreadProcessId(dono, Some(&mut pid)); }
        if cfg!(test) || pid != unsafe { GetCurrentProcessId() } { self.solta(); self.botao = [false; 2]; return [false; 2]; }
        if unsafe { GetCursorPos(&mut c) && ScreenToClient(dono, &mut c).as_bool() } { self.mouse = [c.x as f32, c.y as f32]; }
        self.sobre = dentro(self.mouse);
        let mut novos = [false; 2];
        for i in 0..2 {
            // Bit baixo: um clique mais curto que um quadro. O jogo pode ler antes e apagar esse bit; o imgui guarda o clique até o quadro seguinte.
            let k = unsafe { GetAsyncKeyState(i as i32 + 1) } as u16;
            let imgui = ui.is_mouse_clicked(if i == 0 { MouseButton::Left } else { MouseButton::Right });
            novos[i] = (k & 0x8001 != 0 || imgui) && !self.botao[i] && self.ultimo[i].is_none_or(|u| u.elapsed() > Duration::from_millis(90));
            if novos[i] { self.ultimo[i] = Some(Instant::now()); }
            if novos[i] { self.meu = self.sobre; }
            self.botao[i] = k & 0x8000 != 0;
        }
        self.fora = novos[0] && !self.sobre;
        novos.map(|n| n && self.sobre)
    }

    /// Desenha o menu no lugar da legenda do jogo. `o`: canto; `alt`: altura disponível.
    pub fn desenha(&mut self, ui: &Ui, fontes: Option<Fontes>, folha: Option<(TextureId, f32)>, o: [f32; 2], alt: f32, e: f32) {
        let tm = tema::agora();
        let d = ui.get_foreground_draw_list();
        let texto = |x: f32, y: f32, c: [f32; 4], t: &str, f: Option<FontId>, fim: bool| { let _f = f.map(|f| ui.push_font(f)); let s = ui.calc_text_size(t); d.add_text([if fim { x - s[0] } else { x }, y - s[1] / 2.], c, t); s[0] };
        let (titulo, normal, pequena) = (fontes.map(|f| f.titulo), fontes.map(|f| f.normal), fontes.map(|f| f.pequena));
        let larg = 326. * e;
        let cabeca = 52. * e;
        let alto = if self.recolhido { cabeca } else { alt };
        let [clique, direito] = self.cliques(ui, |m| m[0] >= o[0] && m[0] < o[0] + larg && m[1] >= o[1] && m[1] < o[1] + alto);
        let m = self.mouse;
        let no_topo = m[1] < o[1] + cabeca;
        if clique && no_topo { self.recolhe(); }
        d.add_rect(o, [o[0] + larg, o[1] + alto], com(tm.fundo, 0.97)).filled(true).rounding(tm.raio.min(18.) * e).build();
        texto(o[0] + 20. * e, o[1] + cabeca / 2., tm.texto, tr("Categorias"), titulo, false);
        let (x, y, a) = (o[0] + larg - 26. * e, o[1] + cabeca / 2., 5. * e);
        let s = if self.recolhido { a / 2. } else { -a / 2. };
        d.add_polyline(vec![[x - a, y - s], [x, y + s], [x + a, y - s]], tm.cinza).thickness(2. * e).build();
        if self.recolhido { texto(o[0] + larg - 46. * e, y, tm.cinza, "Insert", pequena, true); }
        if !self.recolhido && alto >= alt {
            let [fe, to] = self.total;
            texto(o[0] + larg - 46. * e, y, tm.cinza, &tf!("{} de {} aqui", fe, to), pequena, true);
            let passo = 32. * e;
            let (topo, area) = (o[1] + cabeca, alt - cabeca - 40. * e);
            let mut linhas = self.linhas();
            if self.sobre { self.rolagem -= ui.io().mouse_wheel * passo * 3.; }
            let max = (linhas.len() as f32 * passo - area).max(0.);
            self.rolagem = self.rolagem.clamp(0., max);
            let em = (self.sobre && m[1] >= topo && m[1] < topo + area).then(|| ((m[1] - topo + self.rolagem) / passo) as usize).filter(|n| *n < linhas.len());
            if let Some(n) = em && (clique || direito) {
                self.aciona(linhas[n], direito || matches!(linhas[n], Linha::Grupo(_)) && m[0] > o[0] + larg - 84. * e);
                linhas = self.linhas();
            }
            d.with_clip_rect([o[0], topo], [o[0] + larg, topo + area], || for (n, l) in linhas.iter().enumerate() {
                let y = topo + n as f32 * passo - self.rolagem;
                if y + passo < topo || y > topo + area { continue; }
                let meio = y + passo / 2.;
                if em == Some(n) { d.add_rect([o[0] + 8. * e, y + 1.], [o[0] + larg - 8. * e, y + passo - 1.], tm.veu(0.12)).filled(true).rounding(tm.raio.min(8.) * e).build(); }
                let chave = |on: bool| {
                    let (x, h) = (o[0] + larg - 50. * e, 17. * e);
                    d.add_rect([x, meio - h / 2.], [x + 30. * e, meio + h / 2.], if on { tm.cor } else { tm.veu(0.2) }).filled(true).rounding(h / 2.).build();
                    d.add_circle([if on { x + 21.5 * e } else { x + 8.5 * e }, meio], 6. * e, if on { tm.sobre } else { BRANCO }).filled(true).build();
                };
                match *l {
                    Linha::Faltam => { texto(o[0] + 20. * e, meio, tm.texto, tr("Só o que falta"), normal, false); chave(!self.tudo); }
                    Linha::Mostrar => { texto(o[0] + 20. * e, meio, tm.texto, tr("Mostrar tudo"), normal, false); }
                    Linha::Esconder => { texto(o[0] + 20. * e, meio, tm.texto, tr("Esconder tudo"), normal, false); }
                    Linha::Grupo(g) => {
                        let Grupo(nome, c, cs) = &self.grupos[g];
                        let c = tm.legivel(cor(&Some(c.clone())));
                        let (x, a) = (o[0] + 24. * e, 4. * e);
                        if self.fechados.contains(&g) { d.add_polyline(vec![[x - a / 2., meio - a], [x + a / 2., meio], [x - a / 2., meio + a]], c).thickness(2. * e).build(); } else { d.add_polyline(vec![[x - a, meio - a / 2.], [x, meio + a / 2.], [x + a, meio - a / 2.]], c).thickness(2. * e).build(); }
                        texto(o[0] + 40. * e, meio, c, nome, fontes.map(|f| f.forte), false);
                        let (n, t) = cs.iter().filter(|c| self.conta[**c][1] > 0).fold((0, 0), |a, c| (a.0 + self.ligadas[*c] as usize, a.1 + 1));
                        if n > 0 && n < t { texto(o[0] + larg - 58. * e, meio, tm.cinza, &tf!("{} de {} ligadas", n, t), pequena, true); }
                        chave(n == t);
                    }
                    Linha::Cat(c) => {
                        let (on, [f, t], l) = (self.ligadas[c], self.conta[c], 24. * e);
                        if tm.claro { d.add_rect([o[0] + 21. * e, meio - 13. * e], [o[0] + 47. * e, meio + 13. * e], com(tm.texto, if on { 0.9 } else { 0.4 })).filled(true).rounding(tm.raio.min(8.) * e).build(); }
                        if let Some((folha, linhas)) = folha {
                            let (u, v, a) = ((c % 16) as f32 * 64., linhas * 96. + (c / 16) as f32 * 64., linhas * 160.);
                            d.add_image(folha, [o[0] + 22. * e, meio - l / 2.], [o[0] + 22. * e + l, meio + l / 2.]).uv_min([u / 1024., v / a]).uv_max([(u + 64.) / 1024., (v + 64.) / a]).col([1., 1., 1., if on { 1. } else { 0.4 }]).build();
                        } else { d.add_circle([o[0] + 34. * e, meio], 5. * e, com(self.cores[c], if on { 1. } else { 0.4 })).filled(true).build(); }
                        texto(o[0] + 56. * e, meio, if on { tm.texto } else { com(tm.cinza, 0.75) }, &self.cats[c].n, normal, false);
                        texto(o[0] + larg - 58. * e, meio, com(tm.cinza, if on { 1. } else { 0.75 }), &if self.cats[c].mede { format!("{f}/{t}") } else { t.to_string() }, pequena, true);
                        chave(on);
                    }
                }
            });
            if max > 0. { let h = area * area / (area + max); let y = topo + (area - h) * self.rolagem / max; d.add_rect([o[0] + larg - 6. * e, y], [o[0] + larg - 3. * e, y + h], tm.veu(0.3)).filled(true).rounding(2.).build(); }
            let y = o[1] + alt - 20. * e;
            d.add_line([o[0] + 20. * e, y - 19. * e], [o[0] + larg - 20. * e, y - 19. * e], tm.veu(0.12)).build();
            texto(o[0] + 20. * e, y, tm.cinza, if matches!(em.map(|n| linhas.get(n)), Some(Some(Linha::Cat(_)))) { tr("Botão direito: só esta") } else { tr("Insert recolhe o menu") }, pequena, false);
        }
        // Se o jogo desenha o próprio cursor, ele fica embaixo do menu: aparece um aqui.
        let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() };
        if self.sobre && unsafe { GetCursorInfo(&mut c) }.is_ok() && c.flags.0 == 0 {
            let a = |x: f32, y: f32| [m[0] + x * e, m[1] + y * e];
            d.add_triangle(a(0., 0.), a(0., 19.), a(13.5, 13.5), FUNDO).filled(true).build();
            d.add_triangle(a(1.5, 3.5), a(1.5, 16.), a(10.5, 12.3), BRANCO).filled(true).build();
        }
    }
}
#[allow(non_snake_case)]
unsafe fn GetCursorPos(p: &mut POINT) -> bool { unsafe { hudhook::windows::Win32::UI::WindowsAndMessaging::GetCursorPos(p) }.is_ok() }
