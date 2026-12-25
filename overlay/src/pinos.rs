//! O mapa interativo desenhado em cima do mapa do próprio jogo: pinos, ficha do ponto sob a mira e painel de categorias.
//! Os pontos e a imagem dos pinos vêm prontos do tracker (`no-mapa.json` e `no-mapa.png`); o progresso vem das flags do jogo.
use idioma::{tf, tr};
use crate::controle;
use crate::eldenring::{jogador, Flags, FLAGS};
use crate::mapa::{self, Foto};
use crate::{cor, tema, Fontes, BRANCO, FUNDO};
use hudhook::imgui::{Condition, DrawListMut, StyleColor, StyleVar, TextureId, Ui, WindowFlags};
use hudhook::windows::Win32::Foundation::POINT;
use hudhook::windows::Win32::Graphics::Gdi::ScreenToClient;
use hudhook::windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use hudhook::windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetForegroundWindow, GetWindowThreadProcessId};
use hudhook::RenderContext;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use std::{fs, io};
use windows_sys::Win32::UI::Input::XboxController::{XInputGetState, XINPUT_STATE};

#[derive(Deserialize)]
struct Cat { id: String, n: String, off: bool, mede: bool }
#[derive(Deserialize)]
struct Marca { x: f32, y: f32, c: u8, h: Option<f32>, g: Vec<usize>, n: String, s: String, falta: String, feito: String, d: String, f: Vec<i64>, /** (flag, valor em que o ponto existe) */ so: Option<(u32, u8)>, id: String, i: Vec<(Option<usize>, String, i64, String)>, v: Vec<String>, p: Option<(String, u32, i64)> }
#[derive(Deserialize)]
struct Pontos { linhas: usize, #[serde(default)] lugares: HashMap<String, [f32; 4]>, grupos: Vec<(String, String, Vec<usize>)>, cats: Vec<Cat>, marcas: Vec<Marca> }
#[derive(Deserialize)]
struct Nota { id: String, n: String, #[serde(default)] d: String, p: [f32; 3] }
#[derive(Deserialize, serde::Serialize, Default)]
struct Escolha { ligadas: Vec<String>, fechados: Vec<String>, tudo: bool, #[serde(default)] nao_tenho: bool }

/// Pinos no mesmo lugar, na escala de agora: índices em `marcas`; o primeiro é o que aparece.
struct Monte { x: f32, y: f32, cat: usize, feito: bool, ms: Vec<usize> }
#[derive(Clone, Copy, PartialEq)]
enum Linha { Marcar, Faltam, NaoTenho, Mostrar, Esconder, Grupo(usize), Cat(usize) }

const TAB: i32 = 0x09;
const ENTER: i32 = 0x0d;
const ESC: i32 = 0x1b;
const V: i32 = 0x56;
const TECLAS: [i32; 13] = [TAB, ENTER, ESC, V, 0x20, 0x25, 0x26, 0x27, 0x28, 1, 2, 0x21, 0x22];

/// Um lugar do passo atual no mapa.
#[derive(Clone, PartialEq)]
pub struct Destino { pub p: [f32; 2], pub camada: u8, pub nome: String, pub graca: bool, /** Graça já encontrada. */ pub achada: bool }
/// O passo que o mapa está mostrando.
#[derive(Clone)]
pub struct Rota { pub titulo: String, pub nome: String, pub destinos: Vec<Destino>, pub em: usize }

pub struct Pinos {
    dir: PathBuf, notas: PathBuf, salvo: PathBuf, tempos: [Option<SystemTime>; 2], png: Vec<u8>, olhou: Option<Instant>,
    p: Option<Pontos>, fixas: usize, folha: Option<TextureId>,
    ligadas: Vec<bool>, fechados: HashSet<usize>, tudo: bool, nao_tenho: bool, mochila: HashSet<String>, antes: Option<Vec<bool>>,
    manual: HashSet<String>, montes: Vec<Monte>, chave: (u32, u32, i32, u8), mudou: u32, conta: Vec<[u32; 2]>, camada_eu: u8,
    painel: bool, soltando: bool, /** O mapa vai andar sozinho: o painel sai da frente. */ pub fecha: bool, controle: bool, mexeu: u64, foco: Linha, rolagem: f32, rolar: bool, mouse: [f32; 2],
    apertadas: [bool; 13], novas: [bool; 13], botoes: u16, novos: u16, repete: Instant, pacote: u32, visto: Option<Instant>, perto: Vec<(f32, usize)>, perto_em: Instant,
}

fn quando(f: &Path) -> Option<SystemTime> { fs::metadata(f).and_then(|m| m.modified()).ok() }
pub fn png(f: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    let mut l = png::Decoder::new(io::Cursor::new(f)).read_info().ok()?;
    let mut b = vec![0; l.output_buffer_size()?];
    let i = l.next_frame(&mut b).ok()?;
    (i.color_type == png::ColorType::Rgba && i.bit_depth == png::BitDepth::Eight).then_some((b, i.width, i.height))
}
fn com(c: [f32; 4], a: f32) -> [f32; 4] { [c[0], c[1], c[2], c[3] * a] }
pub fn metros(m: f32) -> String { if m < 1000. { format!("{m:.0} m") } else { let t = format!("{:.1} km", m / 1000.); if idioma::ingles() { t } else { t.replace('.', ",") } } }
pub fn rumo(x: f32, y: f32) -> &'static str {
    [tr("a leste"), tr("a sudeste"), tr("ao sul"), tr("a sudoeste"), tr("a oeste"), tr("a noroeste"), tr("ao norte"), tr("a nordeste")][((y.atan2(x) / std::f32::consts::FRAC_PI_4).round() as i32 + 8) as usize % 8]
}

impl Pinos {
    pub fn novo(dados: &Path, jogo: &str) -> Self {
        let h = Instant::now();
        Pinos { dir: dados.join(jogo), notas: dados.join(format!("{jogo}-notas.json")), salvo: dados.join(format!("{jogo}-no-mapa.json")), tempos: [None; 2], png: vec![], olhou: None, p: None, fixas: 0, folha: None,
            ligadas: vec![], fechados: HashSet::new(), tudo: false, nao_tenho: false, mochila: HashSet::new(), antes: None, manual: HashSet::new(), montes: vec![], chave: (0, 0, 0, 9), mudou: 1, conta: vec![], camada_eu: 0,
            painel: false, soltando: false, fecha: false, mexeu: 0, foco: Linha::Faltam, rolagem: 0., rolar: false, mouse: [0.; 2], controle: false, apertadas: [false; 13], novas: [false; 13], botoes: 0, novos: 0, repete: h, pacote: 0, visto: None, perto: vec![], perto_em: h }
    }
    /// O que foi marcado à mão e o que está na mochila, segundo o save.
    pub fn progresso(&mut self, m: &[String], i: &[String]) {
        let (m, i): (HashSet<String>, HashSet<String>) = (m.iter().cloned().collect(), i.iter().cloned().collect());
        if m != self.manual || i != self.mochila { (self.manual, self.mochila) = (m, i); self.mudou += 1; }
    }

    /// Abre o que o tracker preparou; confere de novo a cada poucos segundos, porque ele pode terminar depois de o jogo abrir.
    pub fn carrega(&mut self, r: &mut dyn RenderContext) {
        if self.olhou.is_some_and(|o| o.elapsed() < Duration::from_secs(3)) { return; }
        self.olhou = Some(Instant::now());
        let arq = self.dir.join("no-mapa.json");
        let t = [quando(&arq), quando(&self.notas)];
        if t[0].is_some() && t[0] != self.tempos[0] {
            let f = self.dir.join("no-mapa.png");
            let (Some(p), Ok(bruto)) = (fs::read(&arq).ok().and_then(|b| serde_json::from_slice::<Pontos>(&b).ok()), fs::read(&f)) else { return };
            // A lista muda durante o jogo; os pinos quase nunca. Só ocupa outra textura se a imagem for outra.
            let folha = match self.folha { Some(f) if bruto == self.png => f, _ => { let Some((b, l, a)) = png(&bruto) else { return }; let Ok(f) = r.load_texture(&b, l, a) else { return }; f } };
            self.png = bruto;
            let e: Escolha = fs::read(&self.salvo).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| Escolha { ligadas: p.cats.iter().filter(|c| !c.off).map(|c| c.id.clone()).collect(), fechados: vec![tr("Consumo").into()], ..Default::default() });
            self.ligadas = p.cats.iter().map(|c| e.ligadas.contains(&c.id)).collect();
            self.fechados = (0..p.grupos.len()).filter(|&g| e.fechados.contains(&p.grupos[g].0)).collect();
            (self.tudo, self.nao_tenho) = (e.tudo, e.nao_tenho);
            (self.folha, self.fixas, self.p) = (Some(folha), p.marcas.len(), Some(p));
            self.tempos = [t[0], None]; self.mudou += 1;
        }
        if t[1] != self.tempos[1] && let Some(p) = &mut self.p {
            p.marcas.truncate(self.fixas);
            let meu = p.cats.iter().position(|c| c.id == "meu").unwrap_or(0);
            let l: Vec<Nota> = fs::read(&self.notas).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
            p.marcas.extend(l.into_iter().map(|n| Marca { x: n.p[0], y: n.p[1], c: n.p[2] as u8, h: None, g: vec![meu], n: n.n, s: tr("Ponto seu").into(), falta: String::new(), feito: String::new(), d: n.d, f: vec![], so: None, id: n.id, i: vec![], v: vec![], p: None }));
            self.tempos[1] = t[1]; self.mudou += 1;
        }
    }
    fn grava(&mut self) {
        let Some(p) = &self.p else { return };
        self.mudou += 1;
        let e = Escolha { ligadas: p.cats.iter().zip(&self.ligadas).filter(|c| *c.1).map(|c| c.0.id.clone()).collect(), fechados: self.fechados.iter().map(|g| p.grupos[*g].0.clone()).collect(), tudo: self.tudo, nao_tenho: self.nao_tenho };
        let _ = fs::write(&self.salvo, serde_json::to_string(&e).unwrap_or_default());
    }

    // ---- o passo da rota
    /// A graça do guia, o lugar do objetivo e, se a graça ainda falta, a mais perto que já foi encontrada.
    pub fn destinos(&self, gracas: &[u32], ponto: Option<u32>) -> Vec<Destino> {
        let Some(p) = &self.p else { return vec![] };
        let g = FLAGS.read().ok(); let vazio = Flags::default(); let b = g.as_ref().and_then(|g| g.as_ref()).unwrap_or(&vazio);
        let vale = |m: &&Marca| m.so.is_none_or(|(f, on)| b.tem(f) == (on == 1));
        let eh_graca = |m: &Marca| m.g.first().is_some_and(|g| p.cats[*g].id == "graca");
        let faz = |m: &Marca, graca: bool| Destino { p: [m.x, m.y], camada: m.c, nome: m.n.clone(), graca, achada: graca && self.feita(b, m) };
        let mut gs: Vec<Destino> = gracas.iter().filter_map(|f| p.marcas.iter().find(|m| eh_graca(m) && m.f.contains(&(*f as i64)))).map(|m| faz(m, true)).collect();
        let k = gs.iter().position(|g| g.achada).unwrap_or(0);
        let graca = (!gs.is_empty()).then(|| gs.swap_remove(k));
        let alvo = ponto.and_then(|f| p.marcas.iter().filter(vale).find(|m| m.f.contains(&(f as i64)) || m.i.iter().any(|i| i.2 == f as i64))).map(|m| faz(m, false));
        let perto = alvo.as_ref().or(graca.as_ref()).filter(|_| graca.as_ref().is_some_and(|g| !g.achada)).and_then(|a| p.marcas.iter().filter(vale).filter(|m| m.c == a.camada && eh_graca(m) && self.feita(b, m))
            .min_by(|x, y| (x.x - a.p[0]).hypot(x.y - a.p[1]).total_cmp(&(y.x - a.p[0]).hypot(y.y - a.p[1])))).map(|m| faz(m, true));
        graca.into_iter().chain(alvo).chain(perto).collect()
    }
    /// Onde você está no mapa, mesmo com ele fechado: posição e camada.
    pub fn eu(&self) -> Option<([f32; 2], u8)> {
        let ([x, _, z, _], m, _) = jogador()?;
        let [_, gz, gx, area] = m.to_le_bytes();
        if matches!(area, 60 | 61) { return Some(([gx as f32 * 256. + x - 7040., 16512. - gz as f32 * 256. - z], if area == 61 { 2 } else { 0 })); }
        let l = &self.p.as_ref()?.lugares;
        let o = l.get(&format!("{area}_{gx}_{gz}")).or_else(|| l.get(&format!("{area}_{gx}_0")))?;
        Some(([o[0] + x, o[1] - z], o[2] as u8))
    }

    // ---- progresso
    fn flag(&self, b: &Flags, f: i64) -> bool { f > 0 && (b.tem(f as u32) || self.manual.contains(&f.to_string())) }
    fn feita(&self, b: &Flags, m: &Marca) -> bool {
        if !m.i.is_empty() { m.i.iter().all(|i| self.flag(b, i.2)) } else if !m.f.is_empty() { m.f.iter().all(|f| self.flag(b, *f)) } else { self.manual.contains(&m.id) }
    }
    /// Dá para marcar à mão: o jogo não registra (ou ainda não registrou) este ponto.
    fn marcavel(&self, b: &Flags, m: &Marca) -> bool { m.v.is_empty() && m.s != tr("Ponto seu") && (m.f.is_empty() || m.f.iter().any(|f| *f > 0 && !b.tem(*f as u32))) }
    fn marca(&mut self, k: usize) {
        let Some(p) = &self.p else { return };
        let g = FLAGS.read().ok(); let vazio = Flags::default(); let b = g.as_ref().and_then(|g| g.as_ref()).unwrap_or(&vazio);
        let m = &p.marcas[k];
        if !self.marcavel(b, m) { return; }
        let feito = !self.feita(b, m);
        let ids: Vec<String> = if m.f.is_empty() { vec![m.id.clone()] } else { m.f.iter().filter(|f| **f > 0 && !b.tem(**f as u32)).map(|f| f.to_string()).collect() };
        drop(g);
        let dados = self.dir.parent().unwrap_or(&self.dir).to_path_buf();
        let (jogo, ms) = (self.dir.file_name().unwrap_or_default().to_string_lossy().into_owned(), SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis()));
        for (n, id) in ids.into_iter().enumerate() {
            // Escreve com outro nome e só então renomeia: o tracker nunca lê pela metade.
            let (tmp, fim) = (dados.join(format!("{jogo}-{ms}-{n}.tmp")), dados.join(format!("{jogo}-{ms}-{n}.marca")));
            let _ = fs::write(&tmp, serde_json::json!({ "chave": format!("mapa:{id}"), "feito": feito }).to_string()).and_then(|_| fs::rename(&tmp, &fim));
            if feito { self.manual.insert(id); } else { self.manual.remove(&id); }
        }
        self.mudou += 1;
    }

    /// Refaz a lista de pinos e as contagens quando algo mudou: categorias, progresso, camada ou zoom.
    fn arruma(&mut self, f: &Foto) {
        let Some(p) = &self.p else { return };
        let g = FLAGS.read().ok(); let vazio = Flags::default(); let b = g.as_ref().and_then(|g| g.as_ref()).unwrap_or(&vazio);
        let passo = (f.escala.log2() * 2.).round() as i32;
        let chave = (self.mudou, b.vez, passo, f.camada);
        if chave == self.chave { return; }
        let mut conta = vec![[0u32; 2]; p.cats.len()];
        let mut l: Vec<Monte> = vec![];
        for (k, m) in p.marcas.iter().enumerate().filter(|(_, m)| m.c == f.camada && m.so.is_none_or(|(f, on)| b.tem(f) == (on == 1))) {
            let feito = self.feita(b, m);
            if m.i.is_empty() { if let Some(&g) = m.g.first() { conta[g][1] += 1; conta[g][0] += feito as u32; } }
            else {
                for i in &m.i { if let Some(g) = i.0 { conta[g][1] += 1; conta[g][0] += self.flag(b, i.2) as u32; } }
                // Escaravelhos são itens e também uma categoria de combate.
                for &g in m.g.iter().filter(|g| p.cats[**g].id == "escaravelho") { conta[g][1] += 1; conta[g][0] += feito as u32; }
            }
            if feito && !self.tudo || self.nao_tenho && !m.i.is_empty() && m.i.iter().all(|i| self.mochila.contains(&i.3)) { continue; }
            let on = |g: usize| self.ligadas[g];
            let Some(cat) = m.i.iter().find(|i| i.0.is_some_and(on) && !self.flag(b, i.2)).and_then(|i| i.0).or(m.g.iter().copied().find(|g| on(*g))) else { continue };
            l.push(Monte { x: m.x, y: m.y, cat, feito, ms: vec![k] });
        }
        // Pinos que ficariam um em cima do outro viram um só, com a quantidade. A grade é fixa no mapa: não muda ao arrastar.
        let s = 2f32.powf(passo as f32 / 2.);
        let lado = if s >= 1. { 7. } else if s > 0.5 { 14. } else { 30. } / s;
        let mut h: HashMap<(i32, i32), usize> = HashMap::new();
        let mut r: Vec<Monte> = vec![];
        for m in l {
            let c = ((m.x / lado).floor() as i32, (m.y / lado).floor() as i32);
            match h.get(&c) {
                Some(&k) => { let o = &mut r[k]; if o.feito && !m.feito { (o.x, o.y, o.cat, o.feito) = (m.x, m.y, m.cat, false); o.ms.insert(0, m.ms[0]); } else { o.ms.push(m.ms[0]); } }
                None => { h.insert(c, r.len()); r.push(m); }
            }
        }
        r.sort_by(|a, b| a.y.total_cmp(&b.y));
        (self.montes, self.conta, self.chave) = (r, conta, chave);
    }

    // ---- teclado, mouse e controle
    fn entrada(&mut self) {
        let mut pid = 0;
        let dono = unsafe { GetForegroundWindow() };
        unsafe { GetWindowThreadProcessId(dono, Some(&mut pid)); }
        let foco = pid == std::process::id() && unsafe { GetAsyncKeyState(0x12) } >= 0;
        for (i, t) in TECLAS.iter().enumerate() {
            let k = unsafe { GetAsyncKeyState(*t) } as u16;
            let agora = foco && k & 0x8000 != 0;
            self.novas[i] = foco && k & 0x8001 != 0 && !self.apertadas[i];
            self.apertadas[i] = agora;
            if self.novas[i] { self.controle = false; }
        }
        if controle::ultimo() > self.mexeu { self.mexeu = controle::ultimo(); self.controle = true; }
        let mut s: XINPUT_STATE = unsafe { std::mem::zeroed() };
        // Controle desligado: consultar todo quadro custa caro, então só de vez em quando.
        let b = if foco && (self.pacote != 0 || self.repete.elapsed() > Duration::from_secs(2)) && unsafe { XInputGetState(0, &mut s) } == 0 {
            if s.dwPacketNumber != self.pacote { self.pacote = s.dwPacketNumber.max(1); }
            let g = s.Gamepad;
            let mut b = g.wButtons;
            if g.sThumbLY > 16000 { b |= 1 } else if g.sThumbLY < -16000 { b |= 2 }
            if b != 0 || g.sThumbLX.unsigned_abs() > 12000 { self.controle = true; }
            b
        } else { if self.pacote == 0 && self.repete.elapsed() > Duration::from_secs(2) { self.repete = Instant::now(); } else if self.pacote != 0 && foco { self.pacote = 0; } 0 };
        self.novos = b & !self.botoes;
        self.botoes = b;
        let mut c = POINT::default();
        if unsafe { GetCursorPos(&mut c).is_ok() && ScreenToClient(dono, &mut c).as_bool() } { self.mouse = [c.x as f32, c.y as f32]; }
    }
    fn nova(&self, t: i32) -> bool { TECLAS.iter().position(|x| *x == t).is_some_and(|i| self.novas[i]) }
    fn botao(&self, b: u16) -> bool { self.novos & b != 0 }
    /// Seta ou direcional, repetindo enquanto está apertado.
    fn anda(&mut self) -> i32 {
        let segura = |t: i32| TECLAS.iter().position(|x| *x == t).is_some_and(|i| self.apertadas[i]);
        let d = (segura(0x28) || self.botoes & 2 != 0) as i32 - (segura(0x26) || self.botoes & 1 != 0) as i32;
        let nova = self.nova(0x28) || self.nova(0x26) || self.botao(3);
        if d == 0 { return 0; }
        if nova { self.repete = Instant::now() + Duration::from_millis(320); return d; }
        if Instant::now() >= self.repete { self.repete = Instant::now() + Duration::from_millis(55); return d; }
        0
    }

    fn linhas(&self) -> Vec<Linha> {
        let Some(p) = &self.p else { return vec![] };
        let mut l = vec![Linha::Marcar, Linha::Faltam, Linha::NaoTenho, Linha::Mostrar, Linha::Esconder];
        for (g, x) in p.grupos.iter().enumerate() {
            let cs: Vec<usize> = x.2.iter().copied().filter(|c| self.conta.get(*c).is_some_and(|n| n[1] > 0)).collect();
            if cs.is_empty() { continue; }
            l.push(Linha::Grupo(g));
            if !self.fechados.contains(&g) { l.extend(cs.into_iter().map(Linha::Cat)); }
        }
        l
    }
    /// `outra`: a segunda ação da linha (botão direito, seta para a direita, X no controle).
    fn aciona(&mut self, l: Linha, outra: bool, alvo: Option<usize>) {
        let Some(p) = &self.p else { return };
        match l {
            Linha::Marcar => if let Some(k) = alvo { self.marca(k) },
            Linha::Faltam => self.tudo = !self.tudo,
            Linha::NaoTenho => self.nao_tenho = !self.nao_tenho,
            Linha::Mostrar => { self.ligadas.fill(true); self.antes = None }
            Linha::Esconder => { self.ligadas.fill(false); self.antes = None }
            Linha::Grupo(g) if outra => {
                let cs = p.grupos[g].2.clone();
                let on = cs.iter().filter(|c| self.conta[**c][1] > 0).all(|c| self.ligadas[*c]);
                for c in cs { self.ligadas[c] = !on; }
                self.antes = None;
            }
            Linha::Grupo(g) => if !self.fechados.remove(&g) { self.fechados.insert(g); },
            Linha::Cat(c) if outra => {
                // Só esta; de novo, volta o que estava ligado antes.
                let so = self.ligadas[c] && self.ligadas.iter().filter(|l| **l).count() == 1;
                if so { if let Some(a) = self.antes.take() { self.ligadas = a; } } else { let a = std::mem::replace(&mut self.ligadas, vec![false; p.cats.len()]); self.antes.get_or_insert(a); self.ligadas[c] = true; }
            }
            Linha::Cat(c) => { self.ligadas[c] = !self.ligadas[c]; self.antes = None }
        }
        self.grava();
    }

    // ---- desenho
    /// Desenha por cima do mapa do jogo. Devolve `false` com o mapa fechado.
    pub fn desenha(&mut self, ui: &Ui, fontes: Option<Fontes>, destaque: [f32; 4], rota: Option<&Rota>) -> bool {
        let Some(f) = mapa::agora() else { mapa::SEGURA.store(false, Relaxed); self.painel = false; self.soltando = false; self.visto = None; return false };
        if self.visto.is_none() { self.camada_eu = f.camada; }
        self.visto = Some(Instant::now());
        self.entrada();
        if self.fecha { self.fecha = false; self.painel = false; self.soltando = false; }
        if f.menu || self.p.is_none() { if self.painel { self.painel = false; } mapa::SEGURA.store(false, Relaxed); return true; }
        self.arruma(&f);
        let [larg, alt] = ui.io().display_size;
        let e = (larg / 1920.).min(alt / 1080.);
        let origem = [(larg - 1920. * e) / 2., (alt - 1080. * e) / 2.];
        let tela = |x: f32, y: f32| { let q = f.tela([x, y]); [origem[0] + q[0] * e, origem[1] + q[1] * e] };
        let mira = { let q = f.tela(f.cursor); [origem[0] + q[0] * e, origem[1] + q[1] * e] };
        let k = (0.55 + f.escala * 0.5).clamp(0.55, 1.05) * e;

        // Pino sob a mira: vale a cabeça do pino ou o lugar exato.
        let mut alvo: Option<(f32, usize)> = None;
        let mut vis: Vec<(usize, [f32; 2])> = vec![];
        let (cima, baixo) = (origem[1] + 92. * e, origem[1] + 985. * e);
        for (n, m) in self.montes.iter().enumerate() {
            let q = tela(m.x, m.y);
            if q[0] < -20. * e || q[0] > larg + 20. * e || q[1] < cima || q[1] > baixo + 44. * e { continue; }
            // O relógio do jogo fica por cima do mapa.
            if (q[0] - origem[0] - 1846. * e).hypot(q[1] - origem[1] - 962. * e) < 236. * e { continue; }
            vis.push((n, q));
            let d = ((q[0] - mira[0]).hypot(q[1] - 22. * k - mira[1]) - 13. * k).min((q[0] - mira[0]).hypot(q[1] - mira[1]) - 9. * e).max(0.);
            if d < 5. * e && alvo.is_none_or(|a| d <= a.0) { alvo = Some((d, n)); }
        }
        let alvo = alvo.map(|a| a.1);
        let g = FLAGS.read().ok(); let vazio = Flags::default(); let b = g.as_ref().and_then(|g| g.as_ref()).unwrap_or(&vazio);
        let p = self.p.as_ref().unwrap();
        let marcavel = alvo.map(|n| &self.montes[n].ms).filter(|l| l.len() == 1).map(|l| l[0]).filter(|k| self.marcavel(b, &p.marcas[*k]));
        let folha = self.folha.unwrap();
        let altura = p.linhas as f32 * 160.;
        {
            let d = ui.get_background_draw_list();
            d.with_clip_rect([0., cima], [larg, baixo], || {
                // O caminho do passo: da graça até o objetivo, com um anel que pulsa no lugar mostrado.
                if let Some(r) = rota {
                    let aqui: Vec<(usize, [f32; 2])> = r.destinos.iter().enumerate().filter(|(_, x)| x.camada == f.camada).map(|(n, x)| (n, tela(x.p[0], x.p[1]))).collect();
                    let sai = r.destinos.iter().position(|x| x.graca && x.achada).unwrap_or(0);
                    if let (Some(a), Some(b)) = (aqui.iter().find(|x| x.0 == sai), aqui.iter().find(|x| !r.destinos[x.0].graca)) {
                        let (dx, dy) = (b.1[0] - a.1[0], b.1[1] - a.1[1]);
                        let l = dx.hypot(dy);
                        let mut s = 26. * e;
                        while s < l - 26. * e { let q = [a.1[0] + dx * s / l, a.1[1] + dy * s / l]; d.add_circle(q, 3.6 * e, com(FUNDO, 0.8)).filled(true).build(); d.add_circle(q, 2.4 * e, destaque).filled(true).build(); s += 13. * e; }
                    }
                    let t = (ui.time() as f32 * 3.).sin() * 0.5 + 0.5;
                    for (n, q) in aqui {
                        let raio = if n == r.em { (24. + 7. * t) * e } else { 20. * e };
                        d.add_circle(q, raio, com(FUNDO, 0.75)).thickness(6. * e).num_segments(48).build();
                        d.add_circle(q, raio, com(destaque, if n == r.em { 1. } else { 0.7 })).thickness(3. * e).num_segments(48).build();
                    }
                }
                for &(n, q) in &vis { self.pino(&d, folha, altura, &self.montes[n], q, if Some(n) == alvo { k * 1.25 } else { k }, destaque, Some(n) == alvo, fontes, ui); }
            });
        }
        if let Some(n) = alvo { self.ficha(ui, fontes, b, &f, &self.montes[n].ms, [larg - origem[0] - 40. * e, origem[1] + 186. * e], e, destaque); }
        drop(g);

        // O painel só larga o mapa quando os botões sobem, para o jogo não ver o mesmo toque.
        let muda = self.nova(TAB) || self.botao(0x40);
        if self.painel && (muda || self.nova(ESC) || self.botao(0x2000)) { self.painel = false; self.soltando = true; }
        else if !self.painel && muda { self.painel = true; self.soltando = false; self.rolar = true; }
        else if self.nova(V) && let Some(k) = marcavel { self.marca(k); }
        if self.soltando && !self.apertadas.iter().any(|a| *a) && self.botoes == 0 { self.soltando = false; }
        mapa::SEGURA.store(self.painel || self.soltando, Relaxed);
        if self.painel { self.desenha_painel(ui, fontes, [origem[0] + 40. * e, origem[1] + 118. * e], e, destaque, marcavel, &f, alvo.is_none(), larg - origem[0] - 40. * e); }
        else {
            self.dica(ui, fontes, [origem[0] + 40. * e, baixo - 46. * e], e, marcavel, rota);
            if let Some(r) = rota { self.passo(ui, fontes, [origem[0] + 40. * e, origem[1] + 118. * e], e, r, &f); }
        }
        true
    }

    #[allow(clippy::too_many_arguments)]
    fn pino(&self, d: &DrawListMut, folha: TextureId, altura: f32, m: &Monte, q: [f32; 2], k: f32, destaque: [f32; 4], alvo: bool, fontes: Option<Fontes>, ui: &Ui) {
        let (x, y) = ((m.cat % 16) as f32 * 64., (m.cat / 16) as f32 * 96.);
        let a = if m.feito && !alvo { 0.55 } else { 1. };
        d.add_image(folha, [q[0] - 16. * k, q[1] - 44. * k], [q[0] + 16. * k, q[1] + 4. * k]).uv_min([x / 1024., y / altura]).uv_max([(x + 64.) / 1024., (y + 96.) / altura]).col([1., 1., 1., a]).build();
        if alvo { d.add_circle([q[0], q[1] - 22. * k], 16.5 * k, BRANCO).thickness(2.).num_segments(32).build(); }
        let c = [q[0] + 11. * k, q[1] - 33. * k];
        if m.ms.len() > 1 {
            let t = m.ms.len().min(99).to_string();
            let _f = fontes.map(|f| ui.push_font(f.pequena));
            let l = ui.calc_text_size(&t);
            d.add_rect([c[0] - l[0] / 2. - 4., c[1] - l[1] / 2.], [c[0] + l[0] / 2. + 4., c[1] + l[1] / 2.], com(FUNDO, 0.88)).filled(true).rounding(l[1] / 2.).build();
            d.add_text([c[0] - l[0] / 2., c[1] - l[1] / 2.], BRANCO, t);
        } else if m.feito {
            d.add_circle(c, 6.5 * k, destaque).filled(true).build();
            d.add_polyline(vec![[c[0] - 3. * k, c[1]], [c[0] - 0.8 * k, c[1] + 2.4 * k], [c[0] + 3.2 * k, c[1] - 2.2 * k]], FUNDO).thickness(2. * k).build();
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn ficha(&self, ui: &Ui, fontes: Option<Fontes>, b: &Flags, f: &Foto, ms: &[usize], canto: [f32; 2], e: f32, destaque: [f32; 4]) {
        let (tm, p) = (tema::agora(), self.p.as_ref().unwrap());
        let (m, larg) = (&p.marcas[ms[0]], 370. * e);
        janela(ui, "##ponto", canto, e, || {
            ui.dummy([larg, 0.]);
            let _w = ui.push_text_wrap_pos_with_pos(larg + 16. * e);
            let cinza = |t: &str| { let _c = ui.push_style_color(StyleColor::Text, tm.cinza); ui.text_wrapped(t); };
            if ms.len() > 1 {
                { let _t = fontes.map(|f| ui.push_font(f.titulo)); ui.text_wrapped(tf!("{} pontos aqui", ms.len())); }
                for k in ms.iter().take(9) { let m = &p.marcas[*k]; ui.text_wrapped(&m.n); if !m.s.is_empty() { cinza(&m.s); } }
                if ms.len() > 9 { cinza(&tf!("e mais {}", ms.len() - 9)); }
                cinza(tr("Aproxime para separar."));
                return;
            }
            { let _t = fontes.map(|f| ui.push_font(f.titulo)); ui.text_wrapped(&m.n); }
            if !m.s.is_empty() { cinza(&m.s); }
            let feito = self.feita(b, m);
            let estado = if feito { &m.feito } else { &m.falta };
            if !estado.is_empty() || !m.d.is_empty() || !m.i.is_empty() { ui.dummy([0., 3. * e]); }
            if !estado.is_empty() { ui.text_wrapped(estado); }
            if !m.d.is_empty() { ui.text_wrapped(&m.d); }
            for i in &m.i {
                let so = m.i.len() == 1 && i.1 == m.n;
                if so { if !feito && self.mochila.contains(&i.3) { ui.text_wrapped(tr("Você já tem um.")); } else if feito { cinza(tr("Já pego neste ciclo.")); } continue; }
                if self.flag(b, i.2) { cinza(&tf!("{} (pego)", i.1)); } else if self.mochila.contains(&i.3) { ui.text_wrapped(tf!("{} (você já tem um)", i.1)); } else { let _c = ui.push_style_color(StyleColor::Text, tm.legivel(destaque)); ui.text_wrapped(&i.1); }
            }
            for v in m.v.iter().take(14) { cinza(v); }
            if m.v.len() > 14 { cinza(&tf!("e mais {} itens à venda", m.v.len() - 14)); }
            ui.dummy([0., 3. * e]);
            if f.camada == self.camada_eu {
                let (dx, dy) = (m.x - f.eu[0], m.y - f.eu[1]);
                let mut t = tf!("A {} de você, {}", metros(dx.hypot(dy)), rumo(dx, dy));
                // Só a céu aberto a altura do jogo é a mesma do mapa.
                if let (Some(h), Some((pos, mapa, _))) = (m.h, jogador()) && matches!(mapa >> 24, 60 | 61) && (h - pos[1]).abs() > 8. { t += &format!(", {:.0} m {}", (h - pos[1]).abs(), if h > pos[1] { tr("acima") } else { tr("abaixo") }); }
                cinza(&t);
            }
            if let Some((n, d, fl)) = &m.p { cinza(&tf!("Graça mais perto: {}, a {} m{}", n, d, if *fl > 0 && !self.flag(b, *fl) { tr(" (ainda não encontrada)") } else { "" })); }
            if m.v.is_empty() && self.manual.contains(&m.id) { cinza(tr("Marcado por você.")); }
        });
    }

    /// O passo da rota que o mapa está mostrando.
    #[allow(clippy::too_many_arguments)]
    fn passo(&self, ui: &Ui, fontes: Option<Fontes>, canto: [f32; 2], e: f32, r: &Rota, f: &Foto) {
        let Some(a) = r.destinos.get(r.em) else { return };
        let (tm, larg) = (tema::agora(), 330. * e);
        janela(ui, "##rota", [canto[0] + larg + 32. * e, canto[1]], e, || {
            ui.dummy([larg, 0.]);
            let _w = ui.push_text_wrap_pos_with_pos(larg + 16. * e);
            let cinza = |t: &str| { let _c = ui.push_style_color(StyleColor::Text, tm.cinza); ui.text_wrapped(t); };
            ui.text_colored(tm.tinta, &r.titulo);
            { let _t = fontes.map(|f| ui.push_font(f.titulo)); ui.text_wrapped(&r.nome); }
            ui.dummy([0., 3. * e]);
            if a.graca { ui.text_wrapped(tf!("Graça: {}", a.nome)); } else { ui.text_wrapped(if a.nome == r.nome { tr("O objetivo fica aqui.").into() } else { format!("{} {}", tr("Objetivo:"), a.nome) }); }
            if a.graca && !a.achada { cinza(tr("Você ainda não encontrou esta graça.")); }
            else if a.graca && r.destinos.iter().any(|x| x.graca && !x.achada) { cinza(tr("É a mais perto em linha reta entre as que você já tem.")); }
            if a.graca && let Some(o) = r.destinos.iter().find(|x| !x.graca && x.camada == a.camada) { let (dx, dy) = (o.p[0] - a.p[0], o.p[1] - a.p[1]); cinza(&tf!("Dela até o objetivo: {}, {}", metros(dx.hypot(dy)), rumo(dx, dy))); }
            if a.camada == f.camada && f.camada == self.camada_eu { let (dx, dy) = (a.p[0] - f.eu[0], a.p[1] - f.eu[1]); cinza(&tf!("A {} de você, {}", metros(dx.hypot(dy)), rumo(dx, dy))); }
        });
    }

    /// Lembrete discreto das teclas, no canto do mapa.
    fn dica(&self, ui: &Ui, fontes: Option<Fontes>, p: [f32; 2], e: f32, marcavel: Option<usize>, rota: Option<&Rota>) {
        let _f = fontes.map(|f| ui.push_font(f.normal));
        let tm = tema::agora();
        let mut l = vec![(if self.controle { "L3" } else { "Tab" }, tr("Categorias").to_string())];
        if let Some(k) = marcavel && !self.controle { l.push(("V", if self.manual.contains(&self.p.as_ref().unwrap().marcas[k].id) || self.montes.iter().any(|m| m.feito && m.ms[0] == k) { tr("Desmarcar") } else { tr("Marcar como feito") }.into())); }
        let (ver, trocar) = if self.controle { ("R3 + ↓", "R3 + ← →") } else { ("F7", "F9  F10") };
        match rota {
            Some(r) if r.destinos.len() > 1 => { let n = &r.destinos[(r.em + 1) % r.destinos.len()]; l.push((ver, if n.graca { tr("Ver a graça") } else { tr("Ver o objetivo") }.into())); l.push((trocar, tr("Outro passo").into())); }
            Some(_) => l.push((trocar, tr("Outro passo").into())),
            None => l.push((ver, tr("Passo da rota").into())),
        }
        let d = ui.get_background_draw_list();
        let (mut x, h) = (p[0], 36. * e);
        for (t, n) in l {
            let (a, b) = (ui.calc_text_size(t), ui.calc_text_size(&n));
            let w = a[0] + b[0] + 40. * e;
            d.add_rect([x, p[1]], [x + w, p[1] + h], com(tm.fundo, 0.9)).filled(true).rounding((h / 2.).min(tm.raio * e)).build();
            d.add_rect([x + 8. * e, p[1] + 6. * e], [x + 20. * e + a[0], p[1] + h - 6. * e], tm.veu(0.16)).filled(true).rounding((tm.raio * e).min(6. * e)).build();
            d.add_text([x + 14. * e, p[1] + (h - a[1]) / 2.], tm.texto, t);
            d.add_text([x + 28. * e + a[0], p[1] + (h - b[1]) / 2.], tm.texto, &n);
            x += w + 10. * e;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn desenha_painel(&mut self, ui: &Ui, fontes: Option<Fontes>, o: [f32; 2], e: f32, destaque: [f32; 4], alvo: Option<usize>, f: &Foto, mostra_perto: bool, direita: f32) {
        let (tm, linhas) = (tema::agora(), self.linhas());
        let (larg, alt, passo) = (372. * e, 812. * e, 34. * e);
        let mut em = linhas.iter().position(|l| *l == self.foco).unwrap_or(0);
        let ande = self.anda();
        if ande != 0 { em = (em as i32 + ande).rem_euclid(linhas.len() as i32) as usize; self.rolar = true; }
        // Mouse: passar por cima escolhe a linha, clicar aciona.
        let (topo, area) = (o[1] + 58. * e, alt - 58. * e - 74. * e);
        let max = (linhas.len() as f32 * passo - area).max(0.);
        let roda = ui.io().mouse_wheel;
        if roda != 0. { self.rolagem -= roda * passo * 3.; }
        if self.rolar { self.rolar = false; self.rolagem = self.rolagem.clamp((em as f32 + 2.) * passo - area, (em as f32 - 1.) * passo); }
        self.rolagem = self.rolagem.clamp(0., max);
        let m = self.mouse;
        let sobre = (!self.controle && m[0] >= o[0] && m[0] < o[0] + larg && m[1] >= topo && m[1] < topo + area).then(|| ((m[1] - topo + self.rolagem) / passo) as usize).filter(|n| *n < linhas.len());
        let clique = self.nova(1) || self.nova(2);
        if let Some(n) = sobre && (clique || roda != 0. || ui.io().mouse_delta != [0., 0.]) { em = n; }
        self.foco = linhas[em];
        let confirma = self.nova(ENTER) || self.nova(0x20) || self.botao(0x1000) || (sobre.is_some() && self.nova(1));
        let outra = self.nova(0x27) || self.botao(0x4000) || (sobre.is_some() && self.nova(2)) || (sobre.is_some() && self.nova(1) && matches!(self.foco, Linha::Grupo(_)) && m[0] > o[0] + larg - 92. * e);
        if confirma || outra { self.aciona(self.foco, outra, alvo); self.arruma(f); }
        if mostra_perto && self.perto_em.elapsed() > Duration::from_millis(500) || confirma || outra {
            self.perto_em = Instant::now();
            let mut l: Vec<(f32, usize)> = if f.camada == self.camada_eu { self.montes.iter().filter(|m| !m.feito).map(|m| ((m.x - f.eu[0]).hypot(m.y - f.eu[1]), m.ms[0])).collect() } else { vec![] };
            l.sort_by(|a, b| a.0.total_cmp(&b.0)); l.truncate(6); self.perto = l;
        }

        let p = self.p.as_ref().unwrap();
        let d = ui.get_foreground_draw_list();
        d.add_rect(o, [o[0] + larg, o[1] + alt], com(tm.fundo, 0.96)).filled(true).rounding(tm.raio.min(20.) * e).build();
        let texto = |x: f32, y: f32, c: [f32; 4], t: &str, f: Option<hudhook::imgui::FontId>, fim: bool| { let _f = f.map(|f| ui.push_font(f)); let s = ui.calc_text_size(t); d.add_text([if fim { x - s[0] } else { x }, y - s[1] / 2.], c, t); s[0] };
        let (titulo, normal, pequena) = (fontes.map(|f| f.titulo), fontes.map(|f| f.normal), fontes.map(|f| f.pequena));
        texto(o[0] + 20. * e, o[1] + 32. * e, tm.texto, tr("No mapa"), titulo, false);
        let (fe, to) = p.cats.iter().zip(&self.conta).filter(|c| c.0.mede).fold((0, 0), |a, c| (a.0 + c.1[0], a.1 + c.1[1]));
        texto(o[0] + larg - 20. * e, o[1] + 32. * e, tm.cinza, &tf!("{} de {} aqui", fe, to), normal, true);
        let altura = p.linhas as f32 * 160.;
        d.with_clip_rect([o[0], topo], [o[0] + larg, topo + area], || for (n, l) in linhas.iter().enumerate() {
            let y = topo + n as f32 * passo - self.rolagem;
            if y + passo < topo || y > topo + area { continue; }
            let meio = y + passo / 2.;
            if n == em { d.add_rect([o[0] + 8. * e, y + 1.], [o[0] + larg - 8. * e, y + passo - 1.], tm.veu(0.12)).filled(true).rounding(tm.raio.min(8.) * e).build(); }
            let chave = |on: bool| {
                let (x, h) = (o[0] + larg - 52. * e, 18. * e);
                d.add_rect([x, meio - h / 2.], [x + 32. * e, meio + h / 2.], if on { destaque } else { tm.veu(0.2) }).filled(true).rounding(h / 2.).build();
                d.add_circle([if on { x + 23. * e } else { x + 9. * e }, meio], 6.5 * e, if on { tm.sobre } else { [1.; 4] }).filled(true).build();
            };
            match *l {
                Linha::Marcar => { let Some(k) = alvo else { texto(o[0] + 20. * e, meio, com(tm.cinza, 0.75), tr("Mire num ponto para marcar como feito"), normal, false); continue }; let on = self.montes.iter().any(|m| m.ms[0] == k && m.feito) || self.manual.contains(&p.marcas[k].id); texto(o[0] + 20. * e, meio, tm.tinta, if on { tr("Desmarcar o ponto sob a mira") } else { tr("Marcar como feito o ponto sob a mira") }, normal, false); }
                Linha::Faltam => { texto(o[0] + 20. * e, meio, tm.texto, tr("Só o que falta"), normal, false); chave(!self.tudo); }
                Linha::NaoTenho => { texto(o[0] + 20. * e, meio, tm.texto, tr("Esconder o que já tenho"), normal, false); chave(self.nao_tenho); }
                Linha::Mostrar => { texto(o[0] + 20. * e, meio, tm.texto, tr("Mostrar tudo"), normal, false); }
                Linha::Esconder => { texto(o[0] + 20. * e, meio, tm.texto, tr("Esconder tudo"), normal, false); }
                Linha::Grupo(g) => {
                    let (nome, c, cs) = &p.grupos[g];
                    let c = tm.legivel(cor(&Some(c.clone())));
                    let (x, a) = (o[0] + 24. * e, 4. * e);
                    if self.fechados.contains(&g) { d.add_polyline(vec![[x - a / 2., meio - a], [x + a / 2., meio], [x - a / 2., meio + a]], c).thickness(2. * e).build(); } else { d.add_polyline(vec![[x - a, meio - a / 2.], [x, meio + a / 2.], [x + a, meio - a / 2.]], c).thickness(2. * e).build(); }
                    texto(o[0] + 40. * e, meio, c, nome, fontes.map(|f| f.forte), false);
                    let on = cs.iter().filter(|c| self.conta[**c][1] > 0).all(|c| self.ligadas[*c]);
                    texto(o[0] + larg - 20. * e, meio, tm.cinza, if on { tr("Nenhum") } else { tr("Todos") }, normal, true);
                }
                Linha::Cat(c) => {
                    let (on, [f, t]) = (self.ligadas[c], self.conta[c]);
                    let (x, y0, l) = ((c % 16) as f32 * 64., p.linhas as f32 * 96. + (c / 16) as f32 * 64., 26. * e);
                    // Os ícones são claros: no papel branco cada um ganha um fundo escuro.
                    if tm.claro { d.add_rect([o[0] + 21. * e, meio - 14. * e], [o[0] + 49. * e, meio + 14. * e], com(tm.texto, if on { 0.9 } else { 0.4 })).filled(true).rounding(tm.raio.min(9.) * e).build(); }
                    d.add_image(self.folha.unwrap(), [o[0] + 22. * e, meio - l / 2.], [o[0] + 22. * e + l, meio + l / 2.]).uv_min([x / 1024., y0 / altura]).uv_max([(x + 64.) / 1024., (y0 + 64.) / altura]).col([1., 1., 1., if on { 1. } else { 0.4 }]).build();
                    texto(o[0] + 58. * e, meio, if on { tm.texto } else { com(tm.cinza, 0.75) }, &p.cats[c].n, normal, false);
                    texto(o[0] + larg - 62. * e, meio, com(tm.cinza, if on { 1. } else { 0.75 }), &if p.cats[c].mede { format!("{f}/{t}") } else { t.to_string() }, normal, true);
                    chave(on);
                }
            }
        });
        if max > 0. { let h = area * area / (area + max); let y = topo + (area - h) * self.rolagem / max; d.add_rect([o[0] + larg - 6. * e, y], [o[0] + larg - 3. * e, y + h], tm.veu(0.3)).filled(true).rounding(2.).build(); }
        let y = o[1] + alt - 56. * e;
        d.add_line([o[0] + 20. * e, y - 10. * e], [o[0] + larg - 20. * e, y - 10. * e], tm.veu(0.12)).build();
        let seg = if matches!(self.foco, Linha::Grupo(_)) { tr("todos ou nenhum") } else { tr("só esta") };
        let (a, b) = if self.controle { (tr("A liga ou desliga   B volta ao mapa").to_string(), format!("X {seg}")) } else { (tr("Clique liga ou desliga   Tab volta ao mapa").to_string(), tf!("Botão direito: {}", seg)) };
        texto(o[0] + 20. * e, y + 8. * e, tm.cinza, &a, pequena, false);
        if matches!(self.foco, Linha::Grupo(_) | Linha::Cat(_)) { texto(o[0] + 20. * e, y + 30. * e, tm.cinza, &b, pequena, false); }
        if !self.controle {
            let a = |x: f32, y: f32| [m[0] + x * e, m[1] + y * e];
            d.add_triangle(a(0., 0.), a(0., 19.), a(13.5, 13.5), FUNDO).filled(true).build();
            d.add_triangle(a(1.5, 3.5), a(1.5, 16.), a(10.5, 12.3), BRANCO).filled(true).build();
        }
        drop(d);
        if mostra_perto && !self.perto.is_empty() {
            janela(ui, "##perto", [direita, o[1] + 68. * e], e, || {
                ui.dummy([370. * e, 0.]);
                { let _t = titulo.map(|f| ui.push_font(f)); ui.text(tr("Mais perto de você")); }
                let _w = ui.push_text_wrap_pos_with_pos(386. * e);
                for (d, k) in &self.perto {
                    let m = &p.marcas[*k];
                    ui.text_wrapped(&m.n);
                    let _c = ui.push_style_color(StyleColor::Text, tm.cinza);
                    ui.text(format!("{d:.0} m, {}", rumo(m.x - f.eu[0], m.y - f.eu[1])));
                }
            });
        }
    }
}

/// Cartão do canto direito.
fn janela(ui: &Ui, id: &str, canto: [f32; 2], e: f32, f: impl FnOnce()) {
    let _s = (ui.push_style_var(StyleVar::WindowPadding([16. * e, 14. * e])), ui.push_style_var(StyleVar::WindowRounding(tema::agora().raio.min(20.) * e)));
    ui.window(id).position(canto, Condition::Always).position_pivot([1., 0.]).bg_alpha(0.95)
        .flags(WindowFlags::NO_DECORATION | WindowFlags::NO_INPUTS | WindowFlags::NO_NAV | WindowFlags::NO_MOVE | WindowFlags::ALWAYS_AUTO_RESIZE | WindowFlags::NO_SAVED_SETTINGS | WindowFlags::NO_FOCUS_ON_APPEARING).build(f);
}

#[cfg(test)]
impl Pinos {
    /// O painel, a ficha de um ponto, o passo e as teclas, como aparecem no mapa do jogo.
    pub fn amostra(&mut self, ui: &Ui, fontes: Option<Fontes>) {
        let f = Foto::default();
        self.arruma(&f);
        let (e, tm) = (1., tema::agora());
        let _s = (ui.push_style_color(StyleColor::WindowBg, tm.fundo), ui.push_style_color(StyleColor::Text, tm.texto), ui.push_style_var(StyleVar::WindowBorderSize(0.)));
        self.foco = Linha::Faltam; self.controle = true;
        self.desenha_painel(ui, fontes, [40., 118.], e, tm.cor, None, &f, false, 1880.);
        let k = self.p.as_ref().unwrap().marcas.iter().position(|m| m.i.len() > 1 && !m.s.is_empty()).unwrap_or(0);
        self.ficha(ui, fontes, &Flags::default(), &f, &[k], [1880., 186.], e, tm.cor);
        let r = Rota { titulo: "Passo 1 de 28".into(), nome: "Ícone de Radagon".into(), em: 0, destinos: vec![Destino { p: [0., 0.], camada: 0, nome: "Sala de Aula".into(), graca: true, achada: false }] };
        self.passo(ui, fontes, [460., 118.], e, &r, &f);
        self.dica(ui, fontes, [460., 939.], e, None, Some(&r));
    }
}
