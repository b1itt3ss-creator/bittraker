//! Baldur's Gate 3: marca o passo e o que falta no minimapa e no mapa grande do próprio jogo.
//! As duas telas usam a mesma peça da interface (`ls.LSWorldMap`), que guarda pronta a conta de metros do mundo para
//! pontos da tela, com zoom e giro. Aqui só se lê essa conta; nada do jogo é mudado além do aviso de que a peça existe.
use idioma::{tf, tr};
use crate::eldenring::{copia, ler};
use crate::alvo::{self, Alvo, Alvos, Icone};
use crate::bussola::VERDE;
use crate::categorias::{Cat, Grupo, Menu};
use crate::entidades::Camera;
use crate::{mapa, pinos, tema, Fontes};
use hudhook::imgui::{Condition, StyleColor, StyleVar, TextureId, Ui, WindowFlags};
use hudhook::RenderContext;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant, SystemTime};
use std::{fs, ptr};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{VirtualProtect, PAGE_READWRITE};

#[derive(Deserialize, Clone)]
struct Lugar { /** Nível do jogo. */ nv: String, /** Leste, altura e norte, em metros. */ p: [f32; 3], n: String, /** Ponto de viagem mais perto. */ v: Option<String> }
#[derive(Deserialize, Default)]
struct Passos { /** A campanha: cada uma tem o seu item marcado. */ #[serde(default)] quem: String, /** Largura do mapa de cada nível: é como se sabe em qual o grupo está. */ lados: HashMap<String, f32>, passos: HashMap<String, Lugar>, #[serde(default)] cats: Vec<Cat>, #[serde(default)] grupos: Vec<Grupo>, /** Fileiras de pinos na imagem. */ #[serde(default)] linhas: u32, /** Todos os pontos de cada nível. */ marcas: HashMap<String, Vec<Ponto>> }
/// Leste, altura, norte, categorias, se já foi feito, nome e o que se sabe dele.
#[derive(Deserialize)]
struct Ponto(f32, f32, f32, Vec<usize>, u8, String, String);

/// Uma das telas de mapa abertas agora.
struct Vista { /** x' = x·m0 + z·m2 + m4; y' = x·m1 + z·m3 + m5, a partir do meio da peça. */ m: [f32; 6], /** Metade do tamanho. */ meia: [f32; 2], /** Meio da peça na tela de 3840 × 2160. */ centro: [f32; 2], redondo: bool, nivel: String, altura: f32 }

/// O desenho da interface do jogo é feito para 3840 × 2160 e encolhe junto com a tela.
const BASE: [f32; 2] = [3840., 2160.];
// Posições dentro da peça.
const SINAIS: usize = 0x118;
const TAMANHO: usize = 0x120;
const MATRIZ: usize = 0x2b8;
const LADO: usize = 0x344;
const ALTURA: usize = 0x354;
const VISIVEL: u32 = 0x0080_0000;

static TABELA: AtomicUsize = AtomicUsize::new(0);
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
/// As peças vistas até agora. O jogo cria duas ou três.
static PECAS: [AtomicUsize; 8] = [const { AtomicUsize::new(0) }; 8];

/// O jogo chama isto quando arruma o mapa na tela: serve para saber onde a peça mora.
unsafe extern "system" fn arruma(peca: usize, saida: usize, tam: usize, resto: usize) -> usize {
    if !PECAS.iter().any(|p| p.load(Relaxed) == peca) {
        let t = TABELA.load(Relaxed);
        if let Some(v) = PECAS.iter().find(|p| ler::<usize>(p.load(Relaxed)) != Some(t)) { v.store(peca, Relaxed); }
    }
    let f: unsafe extern "system" fn(usize, usize, usize, usize) -> usize = unsafe { std::mem::transmute(ORIGINAL.load(Relaxed)) };
    unsafe { f(peca, saida, tam, resto) }
}

pub fn aqui() -> bool { std::env::current_exe().ok().and_then(|e| Some(e.file_name()?.to_string_lossy().to_lowercase())).is_some_and(|e| e.starts_with("bg3")) }

/// Acha a peça do mapa pelo código que a cria, sem endereço fixo: vale para outras versões do jogo.
pub fn ligar() -> Result<(), &'static str> {
    // Zoom mínimo 4 e máximo 40, escritos lado a lado: só esta peça faz isso.
    let c = mapa::funcao(&[0xc7, 0x87, 0xb4, 3, 0, 0, 0, 0, 0x80, 0x40, 0xc7, 0x87, 0xb8, 3, 0, 0, 0, 0, 0x20, 0x42]).ok_or("não achei a peça do mapa")?;
    let mut b = [0u8; 0x300];
    if !copia(c - b.len(), b.as_mut_ptr(), b.len()) { return Err("código ilegível"); }
    // Perto do começo: lea rax, [tabela]; mov [rdi], rax.
    let i = (0..b.len() - 10).rev().find(|&i| b[i..i + 3] == [0x48, 0x8d, 5] && b[i + 7..i + 10] == [0x48, 0x89, 7]).ok_or("não achei a tabela do mapa")?;
    let t = (c - b.len() + i + 7).wrapping_add_signed(i32::from_le_bytes(b[i + 3..i + 7].try_into().unwrap()) as isize);
    let base = unsafe { GetModuleHandleW(ptr::null()) } as usize;
    if t < base { return Err("tabela fora do jogo"); }
    // A função que arruma confere os sinais em 3D8 logo no começo.
    let vaga = (100..160).map(|k| t + k * 8).find(|v| ler::<usize>(*v).is_some_and(|f| { let mut c = [0u8; 0x40]; copia(f, c.as_mut_ptr(), c.len()) && c.windows(7).any(|w| w == [0xf6, 0x83, 0xd8, 3, 0, 0, 8]) })).ok_or("não achei a função do mapa")?;
    TABELA.store(t, Relaxed);
    ORIGINAL.store(ler(vaga).ok_or("tabela ilegível")?, Relaxed);
    let mut antes = 0;
    unsafe {
        if VirtualProtect(vaga as _, 8, PAGE_READWRITE, &mut antes) == 0 { return Err("tabela protegida"); }
        ptr::write_volatile(vaga as *mut usize, arruma as *const () as usize);
        VirtualProtect(vaga as _, 8, antes, &mut antes);
    }
    Ok(())
}

pub fn iniciar(dados: PathBuf) {
    if !aqui() { return; }
    std::thread::spawn(move || for vez in 1..=10 {
        let r = ligar();
        let _ = fs::write(dados.join("baldursgate3-mapa.log"), format!("tentativa {vez}: {}\n", r.err().unwrap_or("mapa ligado")));
        if r.is_ok() { break; }
        std::thread::sleep(Duration::from_secs(1));
    });
}

/// O que o jogo mostra agora. Nas outras telas (diálogo, inventário, menu) o painel sai da frente.
#[derive(Clone, Copy, PartialEq)]
pub enum Tela { /** Ainda não entrou no jogo. */ Antes, Minimapa, Grande, Outra }

/// O que aparece: 0 tudo o que falta, 1 só o passo, 2 nada.
pub struct Minimapa { dir: PathBuf, /** O que o tracker grava, lido fora do quadro do jogo. */ chega: Receiver<Passos>, folha: Option<TextureId>, olhou: Option<Instant>, pub menu: Menu, contado: String, d: Passos, pub mostra: u8, pub tela: Tela, inicio: Instant, /** Onde o grupo está: leste, norte e nível. */ eu: Option<([f32; 2], String)>, /** O item marcado no mapa, à parte do passo. */ alvos: Alvos, /** O mouse está num pino, e o botão desceu nele. */ sobre: bool, meu: bool, #[cfg(test)] pub amostra: u8 }

impl Minimapa {
    /// `dir`: a pasta de dados do jogo.
    pub fn novo(dir: PathBuf) -> Self {
        let (envia, chega) = channel();
        let arquivo = dir.join("passos.json");
        let mut tempo: Option<SystemTime> = None;
        let mut le = move || {
            let t = fs::metadata(&arquivo).and_then(|m| m.modified()).ok();
            if t.is_some() && t != tempo && let Some(d) = fs::read(&arquivo).ok().and_then(|b| serde_json::from_slice(&b).ok()) { tempo = t; return envia.send(d).is_ok(); }
            true
        };
        if cfg!(test) { le(); } else { std::thread::spawn(move || while le() { std::thread::sleep(Duration::from_millis(250)); }); }
        let menu = Menu::novo(dir.with_file_name(format!("{}-no-mapa.json", dir.file_name().unwrap_or_default().to_string_lossy())));
        let alvos = Alvos::novo(dir.with_file_name(format!("{}-alvo.json", dir.file_name().unwrap_or_default().to_string_lossy())));
        Minimapa { alvos, sobre: false, meu: false, dir, chega, folha: None, olhou: None, menu, contado: String::new(), d: Passos::default(), mostra: 0, tela: Tela::Antes, inicio: Instant::now(), eu: None, #[cfg(test)] amostra: 0 }
    }
    /// A imagem dos pinos. O tracker pode terminar de fazer depois de o jogo abrir.
    pub fn carrega(&mut self, r: &mut dyn RenderContext) {
        if self.folha.is_some() || self.olhou.is_some_and(|o| o.elapsed() < Duration::from_secs(3)) { return; }
        self.olhou = Some(Instant::now());
        if let Some((b, l, a)) = fs::read(self.dir.join("no-mapa.png")).ok().and_then(|b| pinos::png(&b)) { self.folha = r.load_texture(&b, l, a).ok(); }
    }
    pub fn tem(&self, id: &str) -> bool { self.d.passos.contains_key(id) }
    fn reler(&mut self) {
        while let Ok(mut d) = self.chega.try_recv() {
            self.menu.recebe(std::mem::take(&mut d.cats), std::mem::take(&mut d.grupos));
            self.alvos.progresso(&d.quem, |a| d.marcas.values().flatten().filter(|m| a.e([m.0, m.1, m.2], &m.5)).map(|m| m.4 != 0).reduce(|a, b| a && b));
            (self.d, self.contado) = (d, String::new());
        }
    }
    /// O clique em cima de um pino do mapa grande é nosso. Um arrasto que começou no mapa continua sendo do jogo.
    pub fn segura_pino(&self) -> bool { self.tela == Tela::Grande && if self.menu.apertado() { self.meu } else { self.sobre } }
    fn icone(&self, cat: usize) -> Icone { Icone { folha: self.folha, cat, linhas: self.d.linhas as f32, cor: self.menu.cores.get(cat).copied().unwrap_or(VERDE) } }
    /// O item marcado, a categoria do pino e o nível em que ele está.
    fn alvo(&self) -> Option<(Alvo, usize, String)> {
        let a = self.alvos.atual.as_ref()?;
        self.d.marcas.iter().find_map(|(nv, l)| l.iter().find(|m| a.e([m.0, m.1, m.2], &m.5)).map(|m| (a.clone(), m.3.first().copied().unwrap_or(0), nv.clone())))
    }
    /// A câmera mais perto de quem joga. Ela se solta do personagem quando a pessoa olha em volta; longe demais, é de outra cena, e nada é desenhado no mundo.
    fn camera(&self) -> Option<Camera> {
        let (eu, _) = self.eu.as_ref()?;
        let c = crate::osiris::CAMERAS.lock().ok()?;
        c.iter().filter_map(|o| Camera::ler(*o)).map(|c| ((c.meio[0] - eu[0]).hypot(c.meio[2] - eu[1]), c)).filter(|c| c.0 < 80.).min_by(|a, b| a.0.total_cmp(&b.0)).map(|c| c.1)
    }
    /// Quanto há e quanto já foi feito de cada categoria no nível.
    fn conta(&mut self, nivel: &str) {
        if self.contado == nivel { return; }
        self.contado = nivel.into();
        self.menu.soma(self.d.marcas.get(nivel).into_iter().flatten().map(|p| (&p.3[..], p.4 != 0, p.5.as_str())));
    }
    /// As telas de mapa visíveis neste quadro.
    fn vistas(&self) -> Vec<Vista> {
        #[cfg(test)]
        match self.amostra {
            1 => return vec![Vista { m: [7.947, -9.459, -9.459, -7.947, 171.149, 171.447], meia: [312.; 2], centro: [3494., 344.], redondo: true, nivel: "BGO_Main_A".into(), altura: 40.6 }],
            2 => return vec![Vista { m: [11.41, 0., 0., -11.41, -67.29, 757.29], meia: [1008.5; 2], centro: [1920., 1151.5], redondo: false, nivel: "BGO_Main_A".into(), altura: 40.6 }],
            _ => {}
        }
        let tabela = TABELA.load(Relaxed);
        if tabela == 0 { return vec![]; }
        PECAS.iter().filter_map(|p| {
            let p = p.load(Relaxed);
            let mut b = [0u8; 0x360];
            if p == 0 || !copia(p, b.as_mut_ptr(), b.len()) || b[..8] != tabela.to_le_bytes() { return None; }
            let f = |o: usize| f32::from_le_bytes(b[o..o + 4].try_into().unwrap());
            if u32::from_le_bytes(b[SINAIS..SINAIS + 4].try_into().unwrap()) & VISIVEL == 0 { return None; }
            let (l, a) = (f(TAMANHO), f(TAMANHO + 4));
            let nivel = self.d.lados.iter().find(|x| (x.1 - f(LADO)).abs() < 1.)?.0.clone();
            let m: [f32; 6] = std::array::from_fn(|k| f(MATRIZ + k * 4));
            if !(m.iter().all(|x| x.is_finite()) && l > 50. && a > 50. && (m[0] * m[3] - m[1] * m[2]).abs() > 1e-6) { return None; }
            // Teclado e mouse: 624, encostado no canto pela moldura de 660. Controle: 480. O mapa grande ocupa a tela até embaixo.
            let centro = match l as u32 { 624 => [3494., 344.], 480 => [3544., 296.], _ => [BASE[0] / 2., BASE[1] - a / 2.] };
            Some(Vista { m, meia: [l / 2., a / 2.], centro, redondo: l < 700., nivel, altura: f(ALTURA) })
        }).collect()
    }
    /// Linha curta sobre o passo: a que distância e para que lado, ou como chegar.
    pub fn distancia(&self, id: &str) -> Option<String> {
        let (l, (eu, nv)) = (self.d.passos.get(id)?, self.eu.as_ref()?);
        if *nv != l.nv { return None; }
        let (x, z) = (l.p[0] - eu[0], l.p[2] - eu[1]);
        Some(format!("{}, {}", pinos::metros(x.hypot(z)), pinos::rumo(x, -z)))
    }
    pub fn lugar(&self, id: &str) -> Option<(&str, Option<&str>)> { self.d.passos.get(id).map(|l| (l.n.as_str(), l.v.as_deref())) }
    /// Desenha por cima do mapa do jogo. `id` é o passo escolhido.
    /// `mapa`: os pontos e o menu de categorias, além do passo.
    pub fn desenha(&mut self, ui: &Ui, fontes: Option<Fontes>, id: Option<&str>, mapa: bool) {
        self.reler();
        let vistas = self.vistas();
        // O meio do minimapa é o ponto que a câmera segue: a conta de volta dá a posição ao vivo.
        if let Some(v) = vistas.iter().find(|v| v.redondo) {
            let ([a, b, c, d, e, f], det) = (v.m, v.m[0] * v.m[3] - v.m[1] * v.m[2]);
            self.eu = Some(([(c * f - d * e) / det, (b * e - a * f) / det], v.nivel.clone()));
        }
        self.tela = if vistas.iter().any(|v| !v.redondo) { Tela::Grande } else if !vistas.is_empty() { Tela::Minimapa } else if self.tela == Tela::Antes { Tela::Antes } else { Tela::Outra };
        if let Some(v) = vistas.first() { self.conta(&v.nivel); }
        if self.tela != Tela::Grande || !mapa { self.menu.fecha(); }
        let tela = ui.io().display_size;
        let k = (tela[0] / BASE[0]).min(tela[1] / BASE[1]);
        let (tm, escuro) = (tema::agora(), [0.02, 0.02, 0.024, 1.]);
        let lista = ui.get_background_draw_list();
        let alvo = self.alvo().filter(|_| mapa);
        let (mut sobre, mut mirado) = (false, None);
        for v in &vistas {
            // O minimapa fica preso no canto direito de cima; o mapa grande, no meio.
            let o = [if v.redondo { tela[0] - (BASE[0] - v.centro[0]) * k } else { tela[0] / 2. }, if v.redondo { v.centro[1] * k } else { tela[1] - v.meia[1] * k }];
            let e = if v.redondo { k * 2. } else { k * 2.4 };
            let ponto = |x: f32, z: f32| [(x * v.m[0] + z * v.m[2] + v.m[4]) * k, (x * v.m[1] + z * v.m[3] + v.m[5]) * k];
            let raio = (v.meia[0] - 14.) * k;
            // Mapa grande: a área livre entre a legenda, as abas e a lista de pontos de rota.
            let (x0, y0, x1, y1) = (tela[0] / 2. - 1170. * k, 200. * k, tela[0] / 2. + 1190. * k, tela[1] - 20. * k);
            let dentro = |p: [f32; 2]| if v.redondo { p[0].hypot(p[1]) < raio } else { (x0..x1).contains(&(o[0] + p[0])) && (y0..y1).contains(&(o[1] + p[1])) };
            // Fora da vista: uma seta na borda aponta o caminho.
            let seta = |p: [f32; 2], cor: [f32; 4]| {
                let (o, raio) = if v.redondo { (o, raio) } else { ([(x0 + x1) / 2., (y0 + y1) / 2.], 0.) };
                let d = if v.redondo { p } else { [tela[0] / 2. + p[0] - o[0], tela[1] - v.meia[1] * k + p[1] - o[1]] };
                let n = d[0].hypot(d[1]).max(1.);
                let (dx, dy) = (d[0] / n, d[1] / n);
                let raio = if v.redondo { raio } else { ((x1 - x0) / 2. / dx.abs().max(1e-3)).min((y1 - y0) / 2. / dy.abs().max(1e-3)) - 12. * e };
                let seta = |r: f32, t: f32, l: f32| [o[0] + dx * (r + t) - dy * l, o[1] + dy * (r + t) + dx * l];
                for (g, c) in [(3.5 * e, escuro), (0., cor)] { lista.add_triangle(seta(raio, 4. * e + g * 1.6, 0.), seta(raio, -11. * e - g, 8.5 * e + g), seta(raio, -11. * e - g, -8.5 * e - g), c).filled(true).build(); }
            };
            let pontos = self.d.marcas.get(&v.nivel).into_iter().flatten().filter(|_| mapa && self.mostra == 0).filter(|m| !alvo.as_ref().is_some_and(|a| a.0.e([m.0, m.1, m.2], &m.5))).filter_map(|m| { let c = self.menu.mostra(&m.3, m.4 != 0)?; let p = ponto(m.0, m.2); dentro(p).then(|| (m, c, [o[0] + p[0], o[1] + p[1]])) });
            if v.redondo { for (m, c, p) in pontos {
                // Em outro andar ou já feito: apagado.
                let a = if (m.1 - v.altura).abs() > 6. || m.4 != 0 { 0.4 } else { 1. };
                let mut c = self.menu.cores[c];
                c[3] = a;
                lista.add_circle(p, 5. * e, [0.02, 0.02, 0.024, a]).filled(true).build();
                lista.add_circle(p, 3.6 * e, c).filled(true).build();
            } } else {
                // Pontos juntos viram um pino só, com a quantidade. A divisão é pelo mundo: não muda ao arrastar o mapa.
                let lado = 24. * e / ((v.m[0] * v.m[0] + v.m[1] * v.m[1]).sqrt() * k);
                let mut montes: HashMap<(i32, i32), (usize, [f32; 2], Vec<&Ponto>)> = HashMap::new();
                for (m, c, p) in pontos { montes.entry(((m.0 / lado).floor() as i32, (m.2 / lado).floor() as i32)).or_insert_with(|| (c, p, vec![])).2.push(m); }
                let mut montes: Vec<_> = montes.into_values().collect();
                montes.sort_by(|a, b| a.1[1].total_cmp(&b.1[1]).then(a.1[0].total_cmp(&b.1[0])));
                let mouse = self.menu.mouse;
                let perto = |p: &[f32; 2]| (mouse[0] - p[0]).hypot(mouse[1] - p[1] + 17. * e);
                let no_alvo = !self.menu.segura() && dentro([mouse[0] - o[0], mouse[1] - o[1]]) && alvo.as_ref().is_some_and(|a| a.2 == v.nivel && { let p = ponto(a.0.p[0], a.0.p[2]); perto(&[o[0] + p[0], o[1] + p[1]]) < 22. * e });
                let mira = if self.menu.segura() || no_alvo { None } else { montes.iter().enumerate().map(|(i, m)| (i, perto(&m.1))).filter(|m| m.1 < 15. * e).min_by(|a, b| a.1.total_cmp(&b.1)).map(|m| m.0) };
                let ordem = (0..montes.len()).filter(|i| Some(*i) != mira).chain(mira);
                for i in ordem {
                    let (c, p, ms) = &montes[i];
                    let (t, a) = (if Some(i) == mira { 1.25 } else { 1. } * e, if ms.iter().all(|m| m.4 != 0) { 0.45 } else { 1. });
                    if let Some(f) = self.folha {
                        let (u, w, h) = ((c % 16) as f32 * 64., (c / 16) as f32 * 96., self.d.linhas as f32 * 160.);
                        lista.add_image(f, [p[0] - 12. * t, p[1] - 33. * t], [p[0] + 12. * t, p[1] + 3. * t]).uv_min([u / 1024., w / h]).uv_max([(u + 64.) / 1024., (w + 96.) / h]).col([1., 1., 1., a]).build();
                    } else { lista.add_circle(*p, 6. * t, self.menu.cores[*c]).filled(true).build(); }
                    if ms.len() > 1 {
                        let _f = fontes.map(|f| ui.push_font(f.pequena));
                        let (n, q) = (ms.len().to_string(), [p[0] + 11. * t, p[1] - 29. * t]);
                        let s = ui.calc_text_size(&n);
                        lista.add_circle(q, (s[0] / 2. + 4. * e).max(8. * e), [0.02, 0.02, 0.024, 0.95]).filled(true).build();
                        lista.add_text([q[0] - s[0] / 2., q[1] - s[1] / 2.], [1.; 4], &n);
                    }
                }
                if let Some(i) = mira {
                    let ms = &montes[i].2;
                    ficha(ui, fontes, &ms.iter().map(|m| (m.5.as_str(), m.6.as_str())).collect::<Vec<_>>(), montes[i].1, tela, e, Some(if ms.len() > 1 { tr("Clique: marca no jogo o mais perto de você") } else { tr("Clique: marca no jogo") }));
                    // Num monte, vale o que falta mais perto de quem joga.
                    let eu = self.eu.as_ref().filter(|x| x.1 == v.nivel).map_or([0.; 2], |x| x.0);
                    mirado = ms.iter().min_by(|a, b| (a.4 != 0).cmp(&(b.4 != 0)).then((a.0 - eu[0]).hypot(a.2 - eu[1]).total_cmp(&(b.0 - eu[0]).hypot(b.2 - eu[1])))).map(|m| Alvo { c: 0, p: [m.0, m.1, m.2], n: m.5.clone(), ja: m.4 != 0 });
                }
                if no_alvo && let Some(a) = &alvo { let p = ponto(a.0.p[0], a.0.p[2]); ficha(ui, fontes, &[(a.0.n.as_str(), "")], [o[0] + p[0], o[1] + p[1]], tela, e, Some(tr("Clique: tira a marca"))); mirado = Some(a.0.clone()); }
                sobre = mirado.is_some();
            }
            if let Some((a, cat, _)) = alvo.as_ref().filter(|a| a.2 == v.nivel) {
                let p = ponto(a.p[0], a.p[2]);
                if dentro(p) {
                    let p = [o[0] + p[0], o[1] + p[1]];
                    let onda = self.inicio.elapsed().as_secs_f32() % 1.6 / 1.6;
                    lista.add_circle(p, (8. + 14. * onda) * e, [VERDE[0], VERDE[1], VERDE[2], 1. - onda]).thickness(2.5 * e).build();
                    for (r, c) in [(8., escuro), (6., VERDE)] { lista.add_circle(p, r * e, c).filled(true).build(); }
                    if !v.redondo { self.icone(*cat).desenha(&lista, [p[0], p[1] - 10. * e], 1.3 * e, 1.); }
                } else { seta(p, VERDE); }
            }
            let Some(l) = id.and_then(|i| self.d.passos.get(i)).filter(|l| l.nv == v.nivel && self.mostra < 2) else { continue };
            let p = ponto(l.p[0], l.p[2]);
            if dentro(p) {
                let p = [o[0] + p[0], o[1] + p[1]];
                let onda = self.inicio.elapsed().as_secs_f32() % 1.6 / 1.6;
                lista.add_circle(p, (9. + 16. * onda) * e, [tm.cor[0], tm.cor[1], tm.cor[2], 1. - onda]).thickness(2.5 * e).build();
                lista.add_circle(p, 9. * e, escuro).filled(true).build();
                lista.add_circle(p, 7. * e, tm.cor).filled(true).build();
                lista.add_circle(p, 2.5 * e, escuro).filled(true).build();
            } else { seta(p, tm.cor); }
        }
        // Só pode haver uma lista de desenho destas por vez, e o ponto no mundo pede a dele.
        drop(lista);
        // No mundo, por cima do jogo: só com o minimapa na tela, que é quando se anda.
        if self.tela == Tela::Minimapa && let Some((a, cat, nv)) = &alvo && let Some((eu, _)) = self.eu.as_ref().filter(|x| x.1 == *nv) && let Some(c) = self.camera() {
            let (m, alto) = ((a.p[0] - eu[0]).hypot(a.p[2] - eu[1]), a.p[1] - c.meio[1]);
            let alto = (alto.abs() > 4.).then(|| if alto > 0. { tf!("{} acima", pinos::metros(alto)) } else { tf!("{} abaixo", pinos::metros(-alto)) });
            alvo::no_mundo(ui, fontes, alvo::lugar(c.ve(a.p), tela, 0.), m, alto, self.icone(*cat), true, k * 2.);
        }
        self.sobre = sobre;
        if self.tela == Tela::Grande && mapa {
            let folha = self.folha.map(|f| (f, self.d.linhas as f32));
            self.menu.desenha(ui, fontes, folha, [tela[0] / 2. - 1846. * k, tela[1] - 1690. * k], 1660. * k, k * 2.);
            // O jogo não recebe este clique: vale já ao descer.
            if std::mem::take(&mut self.menu.fora) { self.meu = self.sobre; if let Some(a) = mirado { self.alvos.clica(a); } }
        }
    }
}

/// O que há no pino embaixo do mouse: nome e o que se sabe de cada um. `dica`: o que o clique faz.
pub fn ficha(ui: &Ui, fontes: Option<Fontes>, ms: &[(&str, &str)], p: [f32; 2], tela: [f32; 2], e: f32, dica: Option<&str>) {
    let tm = tema::agora();
    let _s = (ui.push_style_var(StyleVar::WindowPadding([14. * e, 11. * e])), ui.push_style_var(StyleVar::WindowRounding(tm.raio.min(14.) * e)));
    let (direita, baixo) = (p[0] > tela[0] * 0.6, p[1] > tela[1] * 0.6);
    ui.window("##ponto").position([p[0] + if direita { -20. } else { 20. } * e, p[1] - 16. * e], Condition::Always).position_pivot([if direita { 1. } else { 0. }, if baixo { 1. } else { 0. }]).bg_alpha(0.96)
        .flags(WindowFlags::NO_DECORATION | WindowFlags::NO_INPUTS | WindowFlags::NO_NAV | WindowFlags::NO_MOVE | WindowFlags::ALWAYS_AUTO_RESIZE | WindowFlags::NO_SAVED_SETTINGS | WindowFlags::NO_FOCUS_ON_APPEARING).build(|| {
            let _w = ui.push_text_wrap_pos_with_pos(340. * e);
            for m in ms.iter().take(6) {
                { let _f = fontes.map(|f| ui.push_font(f.forte)); ui.text_wrapped(m.0); }
                if !m.1.is_empty() { let _f = fontes.map(|f| ui.push_font(f.pequena)); let _c = ui.push_style_color(StyleColor::Text, tm.cinza); ui.text_wrapped(m.1); }
            }
            if ms.len() > 6 { let _c = ui.push_style_color(StyleColor::Text, tm.cinza); ui.text(tf!("e mais {}", ms.len() - 6)); }
            if let Some(t) = dica { let _f = fontes.map(|f| ui.push_font(f.pequena)); ui.text_colored(tm.tinta, t); }
        });
}

#[cfg(test)]
mod teste {
    use super::*;
    /// Uma câmera como o jogo guarda, a 13 m de `p`, olhando para ele de cima.
    fn camera(p: [f32; 3]) -> Vec<u8> {
        let olho = [p[0], p[1] + 10., p[2] - 8.];
        let d = 164f32.sqrt();
        let (r, u, f) = ([1f32, 0., 0.], [0f32, 8. / d, 10. / d], [0f32, -10. / d, 8. / d]);
        let mut b = vec![0u8; 0x1d0];
        let mut poe = |o: usize, x: f32| b[o..o + 4].copy_from_slice(&x.to_le_bytes());
        for i in 0..3 { poe(0x4c + i * 4, p[i]); poe(0x100 + i * 4, olho[i]); for (k, e) in [(0, r[i]), (1, u[i] * 1.78), (3, f[i])] { poe(0x190 + i * 16 + k * 4, e); } }
        for (k, e) in [(0, r), (1, u.map(|x| x * 1.78)), (3, f)] { poe(0x190 + 48 + k * 4, -(0..3).map(|i| e[i] * olho[i]).sum::<f32>()); }
        b
    }
    /// O jogo caiu aqui em 2026-12-31: o primeiro quadro com um item marcado e a câmera achada pedia uma lista de desenho que já estava em uso.
    #[test]
    fn ponto_no_mundo() {
        let dir = std::env::temp_dir().join(format!("bittraker-ponto-{}", std::process::id())).join("baldursgate3");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("passos.json"), r#"{"quem":"x","lados":{},"passos":{},"marcas":{"BGO_Main_A":[[3,40,22,[0],0,"Livro",""],[900,40,22,[0],0,"Longe",""]]}}"#).unwrap();
        let b = camera([1.7, 40.6, 19.5]);
        *crate::osiris::CAMERAS.lock().unwrap() = vec![b.as_ptr() as usize];
        let mut m = Minimapa::novo(dir.clone());
        let mut ctx = hudhook::imgui::Context::create();
        ctx.set_ini_filename(None);
        ctx.io_mut().display_size = [1920., 1080.];
        ctx.fonts().build_rgba32_texture();
        // Desenha dois quadros e conta o que há em volta do lugar do item no mundo.
        let mut quadro = |m: &mut Minimapa, amostra: u8, q: [f32; 2]| { let mut n = 0; for _ in 0..2 { m.amostra = amostra; ctx.io_mut().delta_time = 1. / 60.; m.desenha(ctx.new_frame(), None, None, true); n = ctx.render().draw_lists().flat_map(|l| l.vtx_buffer().iter().map(|v| v.pos).collect::<Vec<_>>()).filter(|p| (p[0] - q[0]).hypot(p[1] - q[1]) < 25.).count(); } n };
        let ([x, y], frente) = Camera::ler(b.as_ptr() as usize).unwrap().ve([3., 40., 22.]);
        let q = [960. * (1. + x), 540. * (1. + y)];
        assert!(frente > 1. && q[0] > 100. && q[0] < 1500. && q[1] > 100. && q[1] < 980., "{q:?}");
        assert_eq!(quadro(&mut m, 1, q), 0, "sem item marcado");
        m.alvos.clica(Alvo { c: 0, p: [3., 40., 22.], n: "Livro".into(), ja: false });
        assert!(quadro(&mut m, 1, q) > 0, "marcado: o ponto está no mundo");
        quadro(&mut m, 2, q);
        m.alvos.clica(Alvo { c: 0, p: [900., 40., 22.], n: "Longe".into(), ja: false });
        quadro(&mut m, 1, q); quadro(&mut m, 2, q);
        crate::osiris::CAMERAS.lock().unwrap().clear();
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
    }
    /// O meio do minimapa volta à posição do grupo, e o passo cai do lado certo.
    #[test]
    fn conta_de_volta() {
        let m = [7.947f32, -9.459, -9.459, -7.947, 171.149, 171.447];
        let (det, [a, b, c, d, e, f]) = (m[0] * m[3] - m[1] * m[2], m);
        let (x, z) = ((c * f - d * e) / det, (b * e - a * f) / det);
        assert!((x * a + z * c + e).abs() < 1e-2 && (x * b + z * d + f).abs() < 1e-2, "{x} {z}");
        assert!((x - 1.7).abs() < 0.3 && (z - 19.5).abs() < 0.5, "{x} {z}");
    }
}
