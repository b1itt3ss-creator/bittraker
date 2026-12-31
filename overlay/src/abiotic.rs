//! Abiotic Factor: o jogo não tem mapa, então o mapa é daqui, desenhado a partir dos níveis do jogo. Com ele fechado, um losango
//! no mundo mostra onde está o passo, ou o portal que leva até lá.
//! Do jogo só se lê onde está a câmera e para onde ela olha. Nada dele é mudado.
use crate::alvo::{self, Alvo, Alvos, Icone, Toque, Virou};
use crate::categorias::{Cat, Grupo, Menu};
use crate::eldenring::ler;
use crate::{bussola::VERDE, pinos, tema, Fontes, BRANCO, FUNDO};
use hudhook::imgui::{FontId, TextureId, Ui};
use hudhook::windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use hudhook::windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetCursorInfo, GetWindowRect, CURSORINFO};
use hudhook::RenderContext;
use idioma::{tf, tr};
use serde::Deserialize;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};
use std::{fs, ptr};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;

// ---- o que o tracker manda. Posições em metros: leste, sul e altura.
#[derive(Deserialize, Clone)]
struct Lugar { c: usize, p: [f32; 3], n: String, /** Andar, quando a altura não basta. */ #[serde(default)] a: Option<i32> }
#[derive(Deserialize)]
struct Camada { n: String, /** Canto, em centímetros. */ x: f32, z: f32, /** Tamanho do desenho, em pontos. */ w: f32, h: f32, /** Centímetros por ponto. */ passo: f32, andares: Vec<(i32, f32)>, /** Faz parte da instalação: dá para ir a pé de uma a outra. */ junto: bool, /** Como o jogo chama este mapa. */ #[serde(default)] mapa: Option<u32> }
/// Leste, sul, altura, categorias, se já foi feito, nome, o que se sabe dele e o andar, quando a altura não basta.
#[derive(Deserialize)]
struct Ponto(f32, f32, f32, Vec<usize>, u8, String, String, #[serde(default)] Option<i32>);
#[derive(Deserialize)]
struct Via { c: usize, p: [f32; 3], vai: usize, n: String }
#[derive(Deserialize, Default)]
struct Mundo { /** De quem é este progresso, nos jogos em que dá para marcar um item. */ #[serde(default)] quem: String, passos: HashMap<String, Lugar>, cats: Vec<Cat>, grupos: Vec<Grupo>, #[serde(default)] linhas: u32, marcas: HashMap<usize, Vec<Ponto>>, camadas: Vec<Camada>, vias: Vec<Via>, /** Nomes escritos no mapa. */ rotulos: Vec<(String, f32, f32, usize)> }

// ---- onde a câmera está
#[derive(Clone, Copy)]
pub struct Olho { pub p: [f32; 3], /** O corpo de quem joga, na altura dos pontos. */ pub eu: [f32; 3], /** O mapa em uso, se o jogo disser. */ pub mapa: Option<u32>, /** Graus a partir do leste, para o sul. */ pub giro: f32, /** Graus para cima. */ pub sobe: f32, /** Abertura na horizontal, em graus. */ pub abre: f32 }
/// Posição de cada campo dentro dos objetos do jogo.
#[derive(Clone, Debug)]
struct Campos { instancia: Vec<usize>, jogadores: usize, controle: usize, camera: usize, dono: usize, vista: usize, /** Quem o controle comanda: vazio fora de uma partida. */ corpo: Option<usize> }
/// Endereço do mundo em uso, qual dos campos `instancia` vale e os campos.
static ACHADO: Mutex<Option<(usize, Campos)>> = Mutex::new(None);
static MUNDO: AtomicUsize = AtomicUsize::new(0);

pub fn aqui() -> bool { std::env::current_exe().ok().and_then(|e| Some(e.file_name()?.to_string_lossy().to_lowercase())).is_some_and(|e| e.starts_with("abioticfactor")) }

/// O jogo registra cada campo das classes com nome, tipo e posição. Ler dali vale para qualquer versão dele. `b` é a parte só de leitura, que começa em `base`.
fn campos(b: &[u8], base: usize) -> Option<Campos> {
    // Nome e tipo: 0x12 objeto, 0x16 lista, 0x19 estrutura; 0x40 a mais nos ponteiros novos.
    const NOMES: [(&str, u8); 7] = [("AcknowledgedPawn", 0x12), ("OwningGameInstance", 0x12), ("LocalPlayers", 0x16), ("PlayerController", 0x12), ("PlayerCameraManager", 0x12), ("PCOwner", 0x12), ("CameraCachePrivate", 0x19)];
    let mut onde: Vec<(usize, usize)> = vec![];
    for i in 0..b.len().saturating_sub(24) {
        if b[i] != 0 || !matches!(b[i + 1], b'A' | b'O' | b'L' | b'P' | b'C') { continue; }
        for (k, (n, _)) in NOMES.iter().enumerate() { let n = n.as_bytes(); if b[i + 1..].starts_with(n) && b[i + 1 + n.len()] == 0 { onde.push((base + i + 1, k)); } }
    }
    let mut v: [Vec<usize>; 7] = Default::default();
    for i in (0..b.len().saturating_sub(0x38)).step_by(8) {
        let p = usize::from_le_bytes(b[i..i + 8].try_into().unwrap());
        let Some((_, k)) = onde.iter().find(|x| x.0 == p) else { continue };
        let (tipo, n, em) = (b[i + 0x18] & 0x3f, u16::from_le_bytes([b[i + 0x30], b[i + 0x31]]), u16::from_le_bytes([b[i + 0x32], b[i + 0x33]]) as usize);
        // Os parâmetros de função têm os mesmos nomes, mas ficam no começo e sem o ponteiro novo.
        if tipo == NOMES[*k].1 && n == 1 && em >= 0x28 && (tipo != 0x12 || b[i + 0x18] & 0x40 != 0) && !v[*k].contains(&em) { v[*k].push(em); }
    }
    let um = |k: usize| v[k].first().copied();
    Some(Campos { instancia: v[1].clone(), jogadores: um(2)?, controle: um(3)?, camera: um(4)?, dono: um(5)?, vista: um(6)?, corpo: um(0) }).filter(|c| !c.instancia.is_empty())
}
/// Do mundo até a câmera de quem joga. Só vale se a câmera aponta de volta para o mesmo controle.
fn camera(mundo: usize, c: &Campos, instancia: usize) -> Option<usize> {
    let g: usize = ler(mundo + instancia)?;
    let [lista, n]: [usize; 2] = ler(g.checked_add(c.jogadores)?)?;
    if !(1..=8).contains(&(n as u32)) || (n >> 32) < (n as u32 as usize) { return None; }
    let controle: usize = ler(ler::<usize>(lista)?.checked_add(c.controle)?)?;
    let cam: usize = ler(controle.checked_add(c.camera)?)?;
    (ler::<usize>(cam.checked_add(c.dono)?)? == controle).then_some(cam)
}
/// As partes do executável na memória: começo, tamanho e nome.
pub fn partes() -> Vec<(String, usize, usize)> {
    let base = unsafe { GetModuleHandleW(ptr::null()) } as usize;
    let pe = base + ler::<u32>(base + 0x3c).unwrap_or(0) as usize;
    let (n, opt) = (ler::<u16>(pe + 6).unwrap_or(0) as usize, ler::<u16>(pe + 20).unwrap_or(0) as usize);
    (0..n).filter_map(|i| { let o = pe + 24 + opt + i * 40; let nome: [u8; 8] = ler(o)?; let [t, v]: [u32; 2] = ler(o + 8)?; Some((String::from_utf8_lossy(&nome).trim_end_matches('\0').into(), base + v as usize, t as usize)) }).collect()
}
pub fn copia(de: usize, n: usize) -> Vec<u8> { let mut b = vec![0u8; n]; if crate::eldenring::copia(de, b.as_mut_ptr(), n) { b } else { vec![] } }
/// Procura o mundo em uso entre os valores globais do jogo.
fn procura(c: &Campos) -> Option<(usize, usize)> {
    let p = partes();
    let (ini, fim) = (p.first()?.1, p.iter().map(|x| x.1 + x.2).max()?);
    let (_, d, n) = p.iter().find(|x| x.0 == ".data")?;
    let b = copia(*d, *n);
    let mut ja = HashSet::new();
    for (i, v) in b.chunks_exact(8).enumerate() {
        let v = usize::from_le_bytes(v.try_into().unwrap());
        if v % 8 != 0 || !(0x1_0000..0x7fff_ffff_0000).contains(&v) || (ini..fim).contains(&v) || !ja.insert(v) { continue; }
        if let Some(q) = c.instancia.iter().find(|q| camera(v, c, **q).is_some()) { return Some((d + i * 8, *q)); }
    }
    None
}
pub fn iniciar(dados: PathBuf) {
    if !aqui() { return; }
    std::thread::spawn(move || {
        let anota = |t: String| { let _ = fs::write(dados.join("abioticfactor-overlay.log"), t); };
        let Some(c) = partes().into_iter().find(|x| x.0 == ".rdata").and_then(|(_, o, n)| campos(&copia(o, n), o)) else { anota("não achei os campos do jogo\n".into()); return };
        for vez in 1.. {
            if let Some((m, q)) = procura(&c) {
                anota(format!("tentativa {vez}: mundo ligado, {c:x?}\n"));
                *ACHADO.lock().unwrap() = Some((q, c)); MUNDO.store(m, Relaxed);
                return progresso(&dados);
            }
            if vez < 40 { anota(format!("tentativa {vez}: ainda sem mundo, {c:x?}\n")); }
            std::thread::sleep(Duration::from_secs(2));
        }
    });
}
/// Duas vezes por segundo, fora do desenho: o que já foi feito nesta partida. Fora dela não há nada a dizer, e vale o save.
fn progresso(dados: &std::path::Path) {
    let anota = |t: &str| { let _ = fs::write(dados.join("abioticfactor-progresso.log"), t); };
    let Some(n) = partes().into_iter().find(|x| x.0 == ".data").and_then(|(_, o, n)| crate::abiotic_feito::Nomes::achar(&copia(o, n), o)) else { return anota("não achei os nomes do jogo\n") };
    let (Some(mut q), mut l) = (crate::feito::Quadro::novo(), crate::abiotic_feito::Leitura::nova(n)) else { return };
    let mut antes = None;
    loop {
        std::thread::sleep(Duration::from_millis(500));
        let t = std::time::Instant::now();
        let b = partida().and_then(|(m, corpo)| l.agora(m, corpo));
        let conta = b.as_ref().map(|b| b.split(|c| *c == b'\n').skip(1).fold(std::collections::BTreeMap::new(), |mut m, x| { *m.entry(x.first().map_or(' ', |c| *c as char)).or_insert(0) += 1; m }));
        if conta != antes { let nome = b.as_ref().and_then(|b| b.split(|c| *c == b'\n').next()).map(String::from_utf8_lossy); anota(&format!("mundo {nome:?}, sinais por letra: {conta:?}, em {} ms\n", t.elapsed().as_millis())); antes = conta; }
        q.manda(b.as_deref().unwrap_or(&[]));
    }
}
/// O mundo e o personagem, com uma partida aberta.
fn partida() -> Option<(usize, usize)> {
    let a = ACHADO.lock().ok()?;
    let (q, c) = a.as_ref()?;
    let m: usize = ler(MUNDO.load(Relaxed))?;
    let corpo: usize = ler(ler::<usize>(camera(m, c, *q)? + c.dono)?.checked_add(c.corpo?)?)?;
    (corpo != 0).then_some((m, corpo))
}
fn olho() -> Option<Olho> {
    #[cfg(test)]
    if let Some(v) = crate::foto::eu() { return Some(Olho { p: [v[0], v[1], v[2]], eu: [v[0], v[1], v[2] - 0.8], mapa: v.get(5).map(|m| *m as u32), giro: v[3], sobe: v.get(4).copied().unwrap_or(0.), abre: 90. }); }
    if crate::souls::aqui() { return crate::souls::olho(); }
    if crate::cyberpunk::aqui() { return crate::cyberpunk::olho(); }
    let m = MUNDO.load(Relaxed);
    if m == 0 { return None; }
    let a = ACHADO.lock().ok()?;
    let (q, c) = a.as_ref()?;
    let cam = camera(ler(m)?, c, *q)?;
    // No menu inicial há câmera, mas não personagem.
    if let Some(p) = c.corpo && ler::<usize>(ler::<usize>(cam + c.dono)?.checked_add(p)?)? == 0 { return None; }
    // Hora em que foi guardada e, 16 bytes adiante, posição, giro e abertura.
    let v: [f64; 6] = ler(cam + c.vista + 0x10)?;
    let abre: f32 = ler(cam + c.vista + 0x40)?;
    (v.iter().all(|x| x.is_finite()) && (5. ..170.).contains(&abre)).then(|| [0, 1, 2].map(|i| (v[i] / 100.) as f32)).map(|p| Olho { p, eu: [p[0], p[1], p[2] - 0.8], mapa: None, sobe: v[3] as f32, giro: v[4] as f32, abre })
}

// ---- os desenhos do mapa, cada um na sua textura
type Chave = (u16, i16, u8, u16, u16);
enum Estado { Pedido, Falta, Pronto(usize) }
struct Azulejos { pede: Sender<Chave>, chega: Receiver<(Chave, Option<Vec<u8>>)>, tem: HashMap<Chave, Estado>, vagas: Vec<(TextureId, Chave, u64)>, quadro: u64 }
/// Cabem a tela inteira e o que está em volta.
const VAGAS: usize = 240;
const LADO: f32 = 256.;
/// Os zooms do desenho comum. Um mais fino tem níveis a mais embaixo.
const NIVEIS: u8 = 6;
/// Quantas vezes mais fino que o comum é o desenho guardado.
fn nitidez(dir: &std::path::Path) -> u8 { fs::read_to_string(dir.join("mapa/nitidez.txt")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(1) }
fn abre(b: &[u8]) -> Option<Vec<u8>> { let i = image::load_from_memory_with_format(b, image::ImageFormat::Jpeg).ok()?.into_rgba8(); (i.dimensions() == (256, 256)).then(|| i.into_raw()) }
impl Azulejos {
    fn novo(dir: PathBuf) -> Self {
        let (pede, pedidos) = channel::<Chave>();
        let (envia, chega) = channel();
        std::thread::spawn(move || for k in pedidos {
            let a = if k.1 == 0 { String::new() } else { format!("a{}", k.1) };
            let f = dir.join(format!("mapa/{}{a}/{}/{}_{}.jpg", k.0, k.2, k.3, k.4));
            if envia.send((k, fs::read(f).ok().and_then(|b| abre(&b)))).is_err() { break; }
        });
        Azulejos { pede, chega, tem: HashMap::new(), vagas: vec![], quadro: 0 }
    }
    /// Poucos por quadro, para o jogo não engasgar.
    fn carrega(&mut self, r: &mut dyn RenderContext) {
        self.quadro += 1;
        for _ in 0..if cfg!(test) { 400 } else { 5 } {
            #[cfg(test)]
            let Ok((k, b)) = self.chega.recv_timeout(Duration::from_millis(60)) else { break };
            #[cfg(not(test))]
            let Ok((k, b)) = self.chega.try_recv() else { break };
            let Some(b) = b else { self.tem.insert(k, Estado::Falta); continue };
            let vaga = if self.vagas.len() < VAGAS { r.load_texture(&b, 256, 256).ok().map(|t| { self.vagas.push((t, k, self.quadro)); self.vagas.len() - 1 }) } else {
                // A que está há mais tempo sem aparecer dá lugar.
                let i = (0..self.vagas.len()).min_by_key(|i| self.vagas[*i].2).unwrap_or(0);
                self.tem.remove(&self.vagas[i].1);
                r.replace_texture(self.vagas[i].0, &b, 256, 256).ok().map(|_| { self.vagas[i] = (self.vagas[i].0, k, self.quadro); i })
            };
            match vaga { Some(i) => { self.tem.insert(k, Estado::Pronto(i)); } None => { self.tem.remove(&k); } }
        }
    }
    fn esvazia(&mut self) { self.tem.clear(); for v in &mut self.vagas { v.1 = (u16::MAX, 0, 0, 0, 0); v.2 = 0; } }
    fn pega(&mut self, k: Chave) -> Option<TextureId> {
        match self.tem.get(&k) {
            Some(Estado::Pronto(i)) => { self.vagas[*i].2 = self.quadro; Some(self.vagas[*i].0) }
            Some(_) => None,
            None => { let _ = self.pede.send(k); self.tem.insert(k, Estado::Pedido); None }
        }
    }
}

// ---- em que andar se está
/// Quadros de chão: `[quadro, andar, altura]` em fila, com `l` metros de lado e `w` por linha.
#[derive(Deserialize)]
struct Chao { l: f32, w: i32, v: Vec<i32>, #[serde(skip)] em: HashMap<i32, Vec<(i32, f32)>> }
impl Chao {
    /// Vem dos dados do jogo, uma vez só. Sem isso, o andar sai da altura.
    fn ler(f: PathBuf) -> Receiver<Vec<Chao>> {
        #[derive(Deserialize)] struct C { chao: Option<Chao> }
        #[derive(Deserialize)] struct M { camadas: Vec<C> }
        let (envia, chega) = channel();
        let faz = move || { if let Some(m) = fs::read(f).ok().and_then(|b| serde_json::from_slice::<M>(&b).ok()) && let Some(mut c) = m.camadas.into_iter().map(|c| c.chao).collect::<Option<Vec<_>>>() { for c in &mut c { for q in std::mem::take(&mut c.v).chunks_exact(3) { c.em.entry(q[0]).or_default().push((q[1], q[2] as f32)); } } let _ = envia.send(c); } };
        if cfg!(test) { faz(); } else { std::thread::spawn(faz); }
        chega
    }
    /// O chão mais perto, com a altura pesando o dobro.
    fn andar(&self, c: &Camada, p: [f32; 3]) -> Option<i32> {
        let (x, y) = ((p[0] - c.x / 100.) / self.l, (p[1] - c.z / 100.) / self.l);
        let (cx, cy) = (x.floor() as i32, y.floor() as i32);
        (-4..=4).flat_map(|b| (-4..=4).map(move |a| (cx + a, cy + b))).filter(|q| q.0 >= 0 && q.0 < self.w && q.1 >= 0)
            .flat_map(|(a, b)| self.em.get(&(b * self.w + a)).into_iter().flatten().map(move |h| (h.0, (a as f32 + 0.5 - x).hypot(b as f32 + 0.5 - y) * self.l + (h.1 - p[2]).abs() * 2.)))
            .min_by(|a, b| a.1.total_cmp(&b.1)).map(|h| h.0)
    }
}

// ---- o guia
/// Para onde ir agora: o lugar do passo, ou o portal no caminho dele.
struct Rumo { p: [f32; 3], c: usize, n: String, portal: bool }
pub struct Guia {
    dir: PathBuf, chega: Receiver<Mundo>, d: Mundo, folha: Option<TextureId>, olhou: Option<Instant>, azulejos: Azulejos, pub menu: Menu, /** A tecla que abre e fecha o mapa. */ pub tecla: String, contado: Option<usize>,
    /** O desenho ainda não foi compilado no tracker. */ sem_mapa: bool,
    /** O chão de cada mapa, nos jogos em que o andar não sai só da altura. */ chao: Vec<Chao>, chega_chao: Receiver<Vec<Chao>>,
    /** O mapa está na tela. */ pub aberto: bool, nitidez: u8, camada: usize, andar: i32, /** Ponto do desenho no meio da tela. */ meio: [f32; 2], /** Pontos da tela por ponto do desenho. */ zoom: f32,
    /** O mapa está sendo mexido pelo controle: a mira fica no meio da tela. */ pad: bool, conversa: Conversa, arrasta: Option<[f32; 2]>, moveu: f32, /** Onde o mouse estava quando o mapa abriu: até ele mexer, o cursor não cobre você. */ parado: Option<[f32; 2]>, cursor: bool,
    olho: Option<Olho>, /** A câmera do mapa do próprio jogo, com ele aberto. */ pub do_jogo: Option<Olho>, /** Fora de menus e carregamentos, nos jogos em que dá para saber. */ pub jogando: bool, /** Setor e andar em que você está. */ eu: Option<(usize, i32)>, achou: Option<Instant>, rumo: Option<(String, Rumo)>, /** O passo da última busca, tendo achado um lugar ou não. */ pedido: Option<String>, inicio: Instant,
    /** O item marcado no mapa do jogo, à parte do passo. */ alvos: Alvos, toque: Option<Toque>,
}
fn com(c: [f32; 4], a: f32) -> [f32; 4] { [c[0], c[1], c[2], c[3] * a] }
/// Se a pessoa está escrevendo no chat. O jogo não mostra o cursor nele, então vale o Enter que abre e o que envia.
/// Na dúvida, volta ao normal: Esc, um clique, andar ou um tempo sem teclas encerram.
#[derive(Default)]
struct Conversa { /** A última tecla. */ viva: Option<Instant>, anda: Option<Instant>, enter: bool }
impl Conversa {
    fn passo(&mut self, enter: bool, sai: bool, anda: bool, alguma: bool, agora: Instant) -> bool {
        let novo = enter && !self.enter;
        self.enter = enter;
        self.anda = if anda { self.anda.or(Some(agora)) } else { None };
        if novo { self.viva = if self.viva.is_some() { None } else { Some(agora) }; self.anda = None; }
        else if sai || self.anda.is_some_and(|a| agora - a > Duration::from_millis(600)) || self.viva.is_some_and(|v| agora - v > Duration::from_secs(20)) { self.viva = None; }
        else if alguma && self.viva.is_some() { self.viva = Some(agora); }
        self.viva.is_some()
    }
}
/// Há um cursor na tela? O jogo pode escondê-lo tirando a figura dele: no Proton ele segue contado como visível, mas sem figura.
pub fn cursor() -> bool { let mut c = CURSORINFO { cbSize: size_of::<CURSORINFO>() as u32, ..Default::default() }; unsafe { GetCursorInfo(&mut c) }.is_ok() && a_vista(&c) && (!crate::souls::aqui() || na_janela(c.ptScreenPos.x, c.ptScreenPos.y)) }
fn a_vista(c: &CURSORINFO) -> bool { c.flags.0 != 0 && !c.hCursor.0.is_null() }
/// Nos Dark Souls o cursor só é de um menu em cima do jogo: noutro monitor ele aparece sempre.
fn na_janela(x: i32, y: i32) -> bool { let mut r = Default::default(); unsafe { GetWindowRect(GetForegroundWindow(), &mut r) }.is_err() || (r.left..r.right).contains(&x) && (r.top..r.bottom).contains(&y) }
#[test]
fn cursor_sem_figura_nao_esta_na_tela() {
    let c = |f, h: usize| a_vista(&CURSORINFO { flags: hudhook::windows::Win32::UI::WindowsAndMessaging::CURSORINFO_FLAGS(f), hCursor: hudhook::windows::Win32::UI::WindowsAndMessaging::HCURSOR(h as _), ..Default::default() });
    assert!(c(1, 0x10003) && !c(1, 0) && !c(0, 0) && !c(0, 0x10003));
}

impl Guia {
    /// Se uma letra apertada agora é texto, e não um comando. Com o mapa aberto, sempre é comando.
    pub fn escreve(&mut self, foco: bool) -> bool {
        let k = |t: i32| unsafe { GetAsyncKeyState(t) } as u16;
        // Lê mesmo sem foco, para um toque dado em outra janela não valer ao voltar.
        let (enter, esc) = (k(0x0d) & 0x8001 != 0, k(0x1b) & 0x8001 != 0);
        if !foco { return true; }
        // Nos Dark Souls não se escreve jogando.
        if crate::souls::aqui() { return !self.aberto && cursor(); }
        // Daqui para baixo lê o botão do mouse, que com o mapa aberto é do mapa.
        if self.aberto { self.conversa = Conversa::default(); return false; }
        let (anda, alguma) = (b"WASD".iter().any(|t| k(*t as i32) & 0x8000 != 0), self.conversa.viva.is_some() && (0x20..=0x5a).any(|t| k(t) & 0x8000 != 0));
        let conversa = self.conversa.passo(enter, esc || k(1) & 0x8000 != 0 || k(2) & 0x8000 != 0, anda, alguma, Instant::now());
        conversa || cursor()
    }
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
        Guia { alvos, toque: None, sem_mapa: false, nitidez: nitidez(&dir), chao: vec![], chega_chao: Chao::ler(dir.join("mundo.json")), azulejos: Azulejos::novo(dir.clone()), dir, chega, d: Mundo::default(), folha: None, olhou: None, menu, tecla: String::new(), contado: None, aberto: false, camada: 0, andar: 0, meio: [0.; 2], zoom: 0.6, pad: false, conversa: Conversa::default(), arrasta: None, moveu: 0., parado: None, cursor: false, olho: None, do_jogo: None, jogando: true, eu: None, achou: None, rumo: None, pedido: None, inicio: Instant::now() }
    }
    pub fn carrega(&mut self, r: &mut dyn RenderContext) {
        self.azulejos.carrega(r);
        if self.folha.is_some() || self.olhou.is_some_and(|o| o.elapsed() < Duration::from_secs(3)) { return; }
        self.olhou = Some(Instant::now());
        if let Some((b, l, a)) = fs::read(self.dir.join("no-mapa.png")).ok().and_then(|b| pinos::png(&b)) { self.folha = r.load_texture(&b, l, a).ok(); }
    }
    fn reler(&mut self) {
        if let Ok(c) = self.chega_chao.try_recv() { self.chao = c; }
        while let Ok(mut d) = self.chega.try_recv() {
            self.menu.recebe(std::mem::take(&mut d.cats), std::mem::take(&mut d.grupos));
            (self.d, self.contado, self.achou, self.eu) = (d, None, None, None);
            self.camada = self.camada.min(self.d.camadas.len().saturating_sub(1));
            let d = &self.d;
            // Vários no mesmo lugar e com o mesmo nome: só está feito quando não resta nenhum.
            self.alvos.progresso(&d.quem, |a| d.marcas.get(&a.c)?.iter().filter(|m| a.e([m.0, m.1, m.2], &m.5)).map(|m| m.4 != 0).reduce(|a, b| a && b));
        }
    }
    fn andar_de(&self, c: usize, p: [f32; 3]) -> i32 { if let Some(a) = self.chao.get(c).and_then(|h| h.andar(&self.d.camadas[c], p)) { return a; } let (z, l) = (p[2], &self.d.camadas[c].andares); l.iter().take_while(|a| z * 100. >= a.1 - 60.).last().or(l.first()).map_or(0, |a| a.0) }
    /// Setores se sobrepõem: vale o que tem o ponto conhecido mais perto.
    fn onde(&self, p: [f32; 3], mapa: Option<u32>) -> Option<(usize, i32)> {
        if mapa.is_some() { return self.d.camadas.iter().position(|c| c.mapa == mapa).map(|i| (i, self.andar_de(i, p))); }
        self.d.camadas.iter().enumerate().filter(|(_, c)| { let (x, y) = ((p[0] * 100. - c.x) / c.passo, (p[1] * 100. - c.z) / c.passo); x >= 0. && y >= 0. && x <= c.w && y <= c.h })
            .filter_map(|(i, _)| Some((i, self.d.marcas.get(&i)?.iter().map(|m| (m.0 - p[0]).hypot(m.1 - p[1]) + (m.2 - p[2]).abs() * 2.).min_by(f32::total_cmp)?))).min_by(|a, b| a.1.total_cmp(&b.1)).filter(|x| x.1 < 400.).map(|x| (x.0, self.andar_de(x.0, p)))
    }
    /// Pela instalação se anda; para os outros mundos, só pelos portais. Devolve o primeiro do caminho mais curto.
    fn caminho(&self, de: usize, para: usize, eu: [f32; 3]) -> Option<&Via> {
        // A instalação inteira é um lugar só.
        let no = |c: usize| if self.d.camadas.get(c).is_some_and(|c| c.junto) { usize::MAX } else { c };
        // De trás para a frente: quantos portais faltam a partir de cada mundo.
        let mut falta = HashMap::from([(no(para), 0)]);
        let mut fila = VecDeque::from([no(para)]);
        while let Some(x) = fila.pop_front() { let n = falta[&x]; for v in self.d.vias.iter().filter(|v| no(v.vai) == x) { if !falta.contains_key(&no(v.c)) { falta.insert(no(v.c), n + 1); fila.push_back(no(v.c)); } } }
        let n = *falta.get(&no(de))?;
        self.d.vias.iter().filter(|v| no(v.c) == no(de) && no(v.vai) != no(de) && falta.get(&no(v.vai)).is_some_and(|f| f + 1 == n)).min_by(|a, b| longe(a.p, eu).total_cmp(&longe(b.p, eu)))
    }
    fn atualiza(&mut self, id: Option<&str>) {
        self.reler();
        crate::darksouls3::MAPA.store(self.aberto, Relaxed);
        self.olho = olho();
        let Some(o) = self.olho else { self.eu = None; self.rumo = None; return };
        let mudou = self.pedido.as_deref() != id;
        if !mudou && self.achou.is_some_and(|a| a.elapsed() < Duration::from_millis(400)) { return; }
        self.achou = Some(Instant::now());
        if mudou { self.pedido = id.map(String::from); }
        let p = o.eu;
        self.eu = self.onde(p, o.mapa);
        self.rumo = (|| {
            let (id, (c, _)) = (id?, self.eu?);
            let l = self.d.passos.get(id)?;
            let junto = |c: usize| self.d.camadas.get(c).is_some_and(|c| c.junto);
            if l.c == c || junto(l.c) && junto(c) { return Some((id.to_string(), Rumo { p: l.p, c: l.c, n: l.n.clone(), portal: false })); }
            let v = self.caminho(c, l.c, p)?;
            Some((id.to_string(), Rumo { p: v.p, c: v.c, n: v.n.clone(), portal: true }))
        })();
    }
    fn rumo(&self, id: &str) -> Option<&Rumo> { self.rumo.as_ref().filter(|r| r.0 == id).map(|r| &r.1) }
    /// Nome do lugar do passo e, se for preciso passar por um portal antes, qual.
    pub fn lugar(&self, id: &str) -> Option<(&str, Option<&str>)> { let l = self.d.passos.get(id)?; Some((l.n.as_str(), self.rumo(id).filter(|r| r.portal).map(|r| r.n.as_str()))) }
    /// Metros a leste e ao sul de você.
    pub fn perto(&self, id: &str) -> Option<(f32, f32)> { let (o, r) = (self.olho?, self.rumo(id)?); Some((r.p[0] - o.eu[0], r.p[1] - o.eu[1])) }
    /// Para onde a câmera olha, em graus a partir do norte.
    pub fn olhar(&self) -> Option<f32> { self.olho.map(|o| (o.giro + 90.).rem_euclid(360.)) }
    pub fn distancia(&self, id: &str) -> Option<String> {
        let (x, y) = self.perto(id)?;
        let r = self.rumo(id)?;
        let a = r.p[2] - self.olho?.eu[2];
        let mut t = format!("{}, {}", pinos::metros(x.hypot(y)), pinos::rumo(x, y));
        if a.abs() > 2.5 { t += ", "; t += &if a > 0. { tf!("{} acima", pinos::metros(a)) } else { tf!("{} abaixo", pinos::metros(-a)) }; }
        Some(if r.portal { format!("{}: {t}", r.n) } else { t })
    }

    // ---- o mapa
    /// No Cyberpunk 2077 os pontos vão no mapa do próprio jogo: não há outro para abrir.
    pub fn abre_mapa() -> bool { !crate::cyberpunk::aqui() }
    /// Abre onde você está, ou fecha.
    pub fn abre(&mut self, id: Option<&str>) {
        self.aberto = !self.aberto;
        crate::darksouls3::MAPA.store(self.aberto, Relaxed);
        hudhook::typing::cover(self.aberto);
        // O que já estava apertado: o jogo vê soltar.
        if self.aberto && !cfg!(test) { hudhook::typing::release(unsafe { GetForegroundWindow() }); }
        self.pad = false;
        let falta = !self.dir.join("mapa").is_dir();
        // Compilado com o jogo aberto: os quadros que faltavam são pedidos de novo.
        if self.sem_mapa && !falta { self.azulejos.tem.retain(|_, e| !matches!(e, Estado::Falta)); }
        // Recompilado noutra qualidade: os mesmos nomes agora são outros pedaços.
        let n = nitidez(&self.dir);
        if n != self.nitidez { self.nitidez = n; self.azulejos.esvazia(); }
        self.sem_mapa = falta;
        if !self.aberto { self.menu.fecha(); self.arrasta = None; return; }
        self.zoom = 0.;
        (self.parado, self.cursor) = (None, false);
        if !self.vai_eu() { self.vai_passo(id); }
    }
    /// O mapa só tem o que mostrar depois que o tracker mandou os pontos.
    pub fn pronto(&self) -> bool { !self.d.camadas.is_empty() }
    fn centra(&mut self, c: usize, p: [f32; 3], andar: i32) {
        let Some(k) = self.d.camadas.get(c) else { return };
        self.meio = [(p[0] * 100. - k.x) / k.passo, (p[1] * 100. - k.z) / k.passo];
        // De começo, uns 90 metros na altura da tela de 1080.
        if self.zoom <= 0. || self.camada != c { self.zoom = 12. * k.passo / 100.; }
        (self.camada, self.andar) = (c, andar);
    }
    fn vai_eu(&mut self) -> bool { let Some(((c, a), o)) = self.eu.zip(self.olho) else { return false }; self.centra(c, o.eu, a); true }
    /// O lugar do passo, mesmo em outro mundo.
    pub fn vai_passo(&mut self, id: Option<&str>) -> bool {
        let Some(l) = id.and_then(|i| self.d.passos.get(i)).cloned() else { return false };
        let a = l.a.unwrap_or_else(|| self.andar_de(l.c, l.p));
        self.centra(l.c, l.p, a); true
    }

    /// Todo quadro. `id` é o passo escolhido; `marca`: desenha o losango no mundo; `mapa`: o mapa interativo está ligado no tracker.
    pub fn desenha(&mut self, ui: &Ui, fontes: Option<Fontes>, id: Option<&str>, marca: bool, mapa: bool, e: f32) {
        if crate::cyberpunk::aqui() { self.jogando = crate::cyberpunk::jogando(); self.do_jogo = crate::cyberpunk::mapa().filter(|_| mapa && self.pronto()); if self.do_jogo.is_none() { self.menu.fecha(); self.toque = None; } }
        #[cfg(test)]
        { self.do_jogo = crate::foto::mapa(); }
        { let [l, a] = ui.io().display_size; if a > 0. { crate::souls::PROPORCAO.store((l / a).to_bits(), Relaxed); } }
        self.atualiza(id);
        if self.aberto { self.mapa(ui, fontes, id, e); }
        else if let Some(o) = self.do_jogo { self.no_jogo(ui, fontes, id.filter(|_| marca), &o, e); }
        // Com o cursor na tela, o jogo está num menu: nada por cima.
        else if self.jogando && (cfg!(test) || !cursor()) && let Some(o) = self.olho {
            if marca && let Some((_, r)) = &self.rumo { losango(ui, fontes, &o, r.p, r.portal.then_some(r.n.as_str()), self.inicio, e); }
            if mapa && let Some((p, i)) = self.rumo_do_alvo(o.eu).zip(self.icone_do_alvo()) {
                let (tela, verde, alto) = (ui.io().display_size, !crate::cyberpunk::aqui(), p[2] - o.eu[2]);
                let alto = (verde && alto.abs() > 2.5).then(|| if alto > 0. { tf!("{} acima", pinos::metros(alto)) } else { tf!("{} abaixo", pinos::metros(-alto)) });
                alvo::no_mundo(ui, fontes, alvo::lugar(projeta(&o, [p[0], p[1], p[2] + 0.3], tela[0] / tela[1]), tela, 110. * e), longe(p, o.eu), alto, i, verde, e);
            }
        }
    }
    fn icone(&self, cat: usize) -> Icone { Icone { folha: self.folha, cat, linhas: self.d.linhas as f32, cor: self.menu.cores.get(cat).copied().unwrap_or(BRANCO) } }
    fn do_alvo(&self) -> Option<&Ponto> { let a = self.alvos.atual.as_ref()?; self.d.marcas.get(&a.c)?.iter().find(|m| a.e([m.0, m.1, m.2], &m.5)) }
    /// Onde pôr a marca no mundo: no item ou, noutro mundo, no portal que leva a ele. Entre áreas com medidas próprias não há direção.
    fn rumo_do_alvo(&self, eu: [f32; 3]) -> Option<[f32; 3]> {
        let a = self.alvos.atual.as_ref()?;
        // O Cyberpunk tem uma folha só, e o primeiro Dark Souls inteiro usa as mesmas medidas.
        if crate::cyberpunk::aqui() || crate::souls::qual() == Some(crate::souls::Qual::Um) { return Some(a.p); }
        let (c, _) = self.eu?;
        let junto = |c: usize| self.d.camadas.get(c).is_some_and(|c| c.junto);
        if c == a.c || junto(c) && junto(a.c) { return Some(a.p); }
        self.caminho(c, a.c, eu).map(|v| v.p)
    }
    /// Num monte, o clique vale para o que falta mais perto de quem joga.
    fn escolhe<'a>(&self, monte: &[&'a Ponto], eu: [f32; 3]) -> Option<&'a Ponto> { monte.iter().min_by(|a, b| a.4.cmp(&b.4).then(longe([a.0, a.1, a.2], eu).total_cmp(&longe([b.0, b.1, b.2], eu)))).copied() }
    fn marca(&mut self, c: usize, p: [f32; 3], n: String) {
        let ja = self.d.marcas.get(&c).into_iter().flatten().filter(|m| [m.0, m.1, m.2] == p && m.5 == n).all(|m| m.4 != 0);
        self.alvos.clica(Alvo { c, p, n, ja });
    }
    /// O item marcado no mapa: um anel em volta e o pino por cima de todos.
    fn anel(&self, lista: &hudhook::imgui::DrawListMut, cat: usize, p: [f32; 2], feito: bool, cor: [f32; 4], e: f32) {
        let (t, onda) = (1.5 * e, self.inicio.elapsed().as_secs_f32() % 1.6 / 1.6);
        let c = [p[0], p[1] - 19. * t];
        lista.add_circle(c, (17. + 12. * onda) * t, com(cor, 1. - onda)).thickness(2.5 * e).num_segments(40).build();
        lista.add_circle(c, 17. * t, [0.02, 0.02, 0.024, 0.85]).filled(true).num_segments(40).build();
        lista.add_circle(c, 17. * t, cor).thickness(3. * e).num_segments(40).build();
        self.icone(cat).desenha(lista, p, t, if feito { 0.6 } else { 1. });
    }
    fn icone_do_alvo(&self) -> Option<Icone> { Some(self.icone(*self.do_alvo()?.3.first()?)) }

    /// Os pontos em cima do mapa do próprio jogo, vistos pela câmera dele, e o menu de categorias.
    fn no_jogo(&mut self, ui: &Ui, fontes: Option<Fontes>, id: Option<&str>, o: &Olho, e: f32) {
        self.camada = 0;
        if self.contado != Some(0) { self.contado = Some(0); self.menu.soma(self.d.marcas.get(&0).into_iter().flatten().map(|p| (&p.3[..], p.4 != 0, p.5.as_str()))); }
        let tela = ui.io().display_size;
        let lente = Lente::nova(o, tela[0] / tela[1]);
        let na = |p: [f32; 3]| { let ([x, y], f) = lente.ve(p); (f > 1.).then_some([tela[0] / 2. * (1. + x), tela[1] / 2. * (1. + y)]) };
        // Em cima e embaixo ficam as abas e as teclas do jogo.
        let (topo, fundo) = (84. * e, tela[1] - 64. * e);
        // O filtro do jogo, no canto, também fica livre.
        let dentro = |p: &[f32; 2]| p[0] > -20. && p[1] > topo && p[0] < tela[0] + 20. && p[1] < fundo + 30. * e && !(p[0] < 500. * e && p[1] < 200. * e);
        let mouse = self.menu.mouse;
        let livre = !self.menu.segura() && mouse[1] > topo && mouse[1] < fundo;
        // Quantos metros cabem num ponto da tela, no meio dela. Em degraus: os montes não mudam a cada passo da roda.
        let metro = o.p[2].max(1.) / (-o.sobe.to_radians().sin()).max(0.2) * (o.abre / 2.).to_radians().tan() * 2. / tela[0];
        let lado = 26. * e * 2f32.powf((metro.log2() * 2.).round() / 2.);
        let mut montes: HashMap<(i32, i32), (usize, [f32; 2], Vec<&Ponto>)> = HashMap::new();
        // O item marcado aparece sozinho, mesmo com a categoria dele desligada.
        let veio = self.toque.take();
        let marcado = self.do_alvo();
        for m in self.d.marcas.get(&0).into_iter().flatten() {
            if marcado.is_some_and(|a| ptr::eq(a, m)) { continue; }
            let Some(cat) = self.menu.mostra(&m.3, m.4 != 0) else { continue };
            let Some(p) = na([m.0, m.1, m.2]).filter(dentro) else { continue };
            montes.entry(((m.0 / lado).floor() as i32, (m.1 / lado).floor() as i32)).or_insert_with(|| (cat, p, vec![])).2.push(m);
        }
        let mut montes: Vec<_> = montes.into_values().collect();
        montes.sort_by(|a, b| a.1[1].total_cmp(&b.1[1]).then(a.1[0].total_cmp(&b.1[0])));
        let marcado = marcado.and_then(|m| Some((*m.3.first()?, na([m.0, m.1, m.2]).filter(dentro)?, vec![m])));
        let tem_marcado = marcado.is_some();
        montes.extend(marcado);
        let lista = ui.get_background_draw_list();
        // Com outros pinos por cima, o marcado tem a vez: clicar no mesmo lugar tira a marca.
        let aponta = |q: [f32; 2]| montes.len().checked_sub(1).filter(|i| tem_marcado && { let p = montes[*i].1; (q[0] - p[0]).hypot(q[1] - p[1] + 28. * e) < 26. * e }).or_else(|| self.mirado(&montes, q, e));
        let mira = if livre { aponta(mouse) } else { None };
        let escolhe = |i: usize| self.escolhe(&montes[i].2, self.olho.map_or(o.p, |o| o.eu));
        let mut clicado = None;
        let toque = veio.and_then(|mut t| {
            if t.ponto.is_none() { t.ponto = aponta(t.em).filter(|_| t.em[1] > topo && t.em[1] < fundo).and_then(escolhe).and_then(|m| { let p = [m.0, m.1, m.2]; Some((p, m.5.clone(), na(p)?)) }); }
            let v = t.passo(mouse, t.ponto.as_ref().and_then(|p| na(p.0)), self.menu.apertado(), Instant::now(), e);
            if v == Virou::Clique && let Some((p, n, _)) = &t.ponto { clicado = Some((*p, n.clone())); }
            (v == Virou::Espera).then_some(t)
        });
        lista.with_clip_rect([0., topo], [tela[0], fundo], || {
            self.pinos(ui, &lista, fontes, &montes, mira, e);
            if let Some((cat, p, ms)) = montes.last().filter(|_| tem_marcado) { self.anel(&lista, *cat, *p, ms[0].4 != 0, tema::agora().cor, e); }
            if let Some(q) = id.and_then(|i| self.d.passos.get(i)).and_then(|l| na(l.p)) { self.pulso(&lista, q, 1., e); }
        });
        if let Some(i) = mira {
            let dica = if tem_marcado && i + 1 == montes.len() { tr("Clique: tira a marca") } else if montes[i].2.len() > 1 { tr("Clique: marca no jogo o mais perto de você") } else { tr("Clique: marca no jogo") };
            crate::minimapa::ficha(ui, fontes, &montes[i].2.iter().map(|m| (m.5.as_str(), m.6.as_str())).collect::<Vec<_>>(), montes[i].1, tela, e * 1.12, Some(dica));
        }
        drop(montes);
        drop(lista);
        self.toque = toque;
        if let Some((p, n)) = clicado { self.marca(0, p, n); }
        let folha = self.folha.map(|f| (f, self.d.linhas as f32));
        // Embaixo do filtro do jogo.
        self.menu.desenha(ui, fontes, folha, [22. * e, 200. * e], tela[1] - 200. * e - 76. * e, e);
        if std::mem::take(&mut self.menu.fora) { self.toque = Some(Toque { em: self.menu.mouse, quando: Instant::now(), ponto: None }); }
    }
    /// O monte embaixo do mouse.
    fn mirado(&self, montes: &[(usize, [f32; 2], Vec<&Ponto>)], mouse: [f32; 2], e: f32) -> Option<usize> { montes.iter().enumerate().map(|(i, m)| (i, (mouse[0] - m.1[0]).hypot(mouse[1] - m.1[1] + 17. * e))).filter(|m| m.1 < 16. * e).min_by(|a, b| a.1.total_cmp(&b.1)).map(|m| m.0) }
    fn pinos(&self, ui: &Ui, lista: &hudhook::imgui::DrawListMut, fontes: Option<Fontes>, montes: &[(usize, [f32; 2], Vec<&Ponto>)], mira: Option<usize>, e: f32) {
        for i in (0..montes.len()).filter(|i| Some(*i) != mira).chain(mira) {
            let (cat, p, ms) = &montes[i];
            let (t, a) = (if Some(i) == mira { 1.4 } else { 1.12 } * e, if ms.iter().all(|m| m.4 != 0) { 0.45 } else { 1. });
            if let Some(f) = self.folha {
                let (u, w, h) = ((cat % 16) as f32 * 64., (cat / 16) as f32 * 96., self.d.linhas as f32 * 160.);
                lista.add_image(f, [p[0] - 12. * t, p[1] - 33. * t], [p[0] + 12. * t, p[1] + 3. * t]).uv_min([u / 1024., w / h]).uv_max([(u + 64.) / 1024., (w + 96.) / h]).col([1., 1., 1., a]).build();
            } else { lista.add_circle(*p, 6. * t, self.menu.cores[*cat]).filled(true).build(); }
            if ms.len() > 1 {
                let _f = fontes.map(|f| ui.push_font(f.pequena));
                let (n, q) = (ms.len().to_string(), [p[0] + 11. * t, p[1] - 29. * t]);
                let z = ui.calc_text_size(&n);
                lista.add_circle(q, (z[0] / 2. + 4. * e).max(8. * e), [0.02, 0.02, 0.024, 0.95]).filled(true).build();
                lista.add_text([q[0] - z[0] / 2., q[1] - z[1] / 2.], [1.; 4], &n);
            }
        }
    }
    /// O lugar do passo, com uma onda em volta.
    fn pulso(&self, lista: &hudhook::imgui::DrawListMut, q: [f32; 2], a: f32, e: f32) {
        let escuro = [0.02, 0.02, 0.024, 1.];
        let onda = self.inicio.elapsed().as_secs_f32() % 1.6 / 1.6;
        lista.add_circle(q, (10. + 20. * onda) * e, com(VERDE, (1. - onda) * a)).thickness(2.5 * e).build();
        lista.add_circle(q, 9.5 * e, com(escuro, a)).filled(true).build();
        lista.add_circle(q, 7.5 * e, com(VERDE, a)).filled(true).build();
        lista.add_circle(q, 2.8 * e, com(escuro, a)).filled(true).build();
    }

    fn mapa(&mut self, ui: &Ui, fontes: Option<Fontes>, id: Option<&str>, e: f32) {
        let tela = ui.io().display_size;
        if self.d.camadas.is_empty() { self.aberto = false; return; }
        if self.contado != Some(self.camada) { self.contado = Some(self.camada); self.menu.soma(self.d.marcas.get(&self.camada).into_iter().flatten().map(|p| (&p.3[..], p.4 != 0, p.5.as_str()))); }
        let lista = ui.get_background_draw_list();
        lista.add_rect([0.; 2], tela, [0.043, 0.047, 0.067, 1.]).filled(true).build();
        if self.sem_mapa { let _f = fontes.map(|f| ui.push_font(f.normal)); let t = tr("O mapa ainda não foi compilado. Clique em Compilar mapa no Bittraker."); let l = ui.calc_text_size(t)[0]; lista.add_text([(tela[0] - l) / 2., tela[1] * 0.42], BRANCO, t); }
        // O menu lê o mouse; o que ele não usa é do mapa.
        let mouse = self.menu.mouse;
        let livre = !self.menu.segura();
        let aperta = !cfg!(test) && crate::controle::na_frente() && unsafe { GetAsyncKeyState(1) } < 0;
        // O menu já leu o botão: só ele sabe de um clique mais curto que um quadro.
        let clique = std::mem::take(&mut self.menu.fora);
        let c = &self.d.camadas[self.camada];
        let (passo, larg, alto) = (c.passo, c.w, c.h);
        // Além disso o desenho só embaça.
        let fino = self.nitidez as f32;
        let max = if self.chao.is_empty() { 3.2 * passo / 6.25 } else { 4f32.max(fino * 2.) } * e;
        let min = ((tela[0] / larg).min(tela[1] / alto) * 0.8).min(max);
        let roda = ui.io().mouse_wheel;
        if livre && roda != 0. {
            let antes = self.zoom;
            self.zoom = (self.zoom * 1.22f32.powf(roda)).clamp(min, max);
            // O que está embaixo do mouse fica parado.
            for k in 0..2 { let d = mouse[k] - tela[k] / 2.; self.meio[k] += d / antes - d / self.zoom; }
        }
        self.zoom = self.zoom.clamp(min, max);
        let barra = barra_em(mouse, tela, e);
        if clique && !barra { self.arrasta = Some(mouse); self.moveu = 0.; }
        // Soltou sem arrastar, com o jogo na frente: é um clique no que estiver embaixo.
        let toque = !aperta && crate::controle::na_frente() && self.arrasta.is_some_and(|a| self.moveu + (mouse[0] - a[0]).hypot(mouse[1] - a[1]) <= 4.);
        if !aperta { self.arrasta = None; }
        if let Some(a) = self.arrasta { for k in 0..2 { self.meio[k] -= (mouse[k] - a[k]) / self.zoom; } self.moveu += (mouse[0] - a[0]).hypot(mouse[1] - a[1]); self.arrasta = Some(mouse); }
        // O controle: o jogo não o vê enquanto o mapa está aberto.
        let c = crate::controle::mapa();
        let (c_fecha, c_marca) = (c.fecha, c.marca);
        if c.anda != [0.; 2] || c.zoom != 0. || c.andar != 0 || c.marca { self.pad = true; } else if self.cursor && (clique || roda != 0. || ui.io().mouse_delta != [0.; 2]) { self.pad = false; }
        let dt = ui.io().delta_time.min(0.1);
        for k in 0..2 { self.meio[k] += c.anda[k] * 1100. * e * dt / self.zoom; }
        self.zoom = (self.zoom * 5f32.powf(c.zoom * dt)).clamp(min, max);
        if c.andar != 0 { let l = &self.d.camadas[self.camada].andares; let i = l.iter().position(|a| a.0 == self.andar).unwrap_or(0) as i32 + c.andar; if let Some(a) = l.get(i.max(0) as usize) { self.andar = a.0; } }
        self.meio = [self.meio[0].clamp(0., larg), self.meio[1].clamp(0., alto)];

        let (s, meio) = (self.zoom, self.meio);
        let na = move |x: f32, y: f32| [tela[0] / 2. + (x - meio[0]) * s, tela[1] / 2. + (y - meio[1]) * s];
        // O nível de desenho mais parecido com o tamanho na tela, em cima do mais grosso, que chega primeiro.
        let niveis = NIVEIS + self.nitidez.next_power_of_two().ilog2() as u8;
        let bom = (fino / s).log2().round().clamp(0., niveis as f32 - 1.) as u8;
        for z in [niveis - 1, bom].into_iter().skip((bom == niveis - 1) as usize) {
            let t = LADO * (1 << z) as f32 / fino;
            let (x0, y0) = (((meio[0] - tela[0] / 2. / s) / t).max(0.) as u16, ((meio[1] - tela[1] / 2. / s) / t).max(0.) as u16);
            let (x1, y1) = (((meio[0] + tela[0] / 2. / s).min(larg - 1.) / t).max(0.) as u16, ((meio[1] + tela[1] / 2. / s).min(alto - 1.) / t).max(0.) as u16);
            for x in x0..=x1 { for y in y0..=y1 {
                let k = (self.camada as u16, self.andar as i16, z, x, y);
                let i = self.azulejos.pega(k);
                // Bordas em pontos inteiros e meio ponto para dentro do desenho: sem isso aparecem emendas.
                let (a, b, u) = (na(x as f32 * t, y as f32 * t).map(f32::round), na((x + 1) as f32 * t, (y + 1) as f32 * t).map(f32::round), 0.5 / LADO);
                // Pedaço sem arquivo é vazio: sem isto, o borrão do nível grosso aparece no lugar dele.
                let Some(i) = i else { if !self.chao.is_empty() && matches!(self.azulejos.tem.get(&k), Some(Estado::Falta)) { lista.add_rect(a, b, [11. / 255., 12. / 255., 17. / 255., 1.]).filled(true).build(); } continue };
                lista.add_image(i, a, b).uv_min([u; 2]).uv_max([1. - u; 2]).build();
            } }
        }
        let c = &self.d.camadas[self.camada];
        let ponto = |x: f32, y: f32| na((x * 100. - c.x) / c.passo, (y * 100. - c.z) / c.passo);
        let dentro = |p: [f32; 2]| p[0] > -40. && p[1] > -20. && p[0] < tela[0] + 40. && p[1] < tela[1] + 60.;
        let sombra = |f: Option<FontId>, p: [f32; 2], cor: [f32; 4], t: &str, k: [f32; 2]| { let _f = f.map(|f| ui.push_font(f)); let m = ui.calc_text_size(t); let p = [p[0] - m[0] * k[0], p[1] - m[1] * k[1]]; for (a, b) in [(-1., 0.), (1., 0.), (0., -1.), (0., 1.), (1., 1.)] { lista.add_text([p[0] + a * e, p[1] + b * e], [0., 0., 0., 0.75 * cor[3]], t); } lista.add_text(p, cor, t); };
        for (n, x, y, _) in self.d.rotulos.iter().filter(|r| r.3 == self.camada) { let p = ponto(*x, *y); if dentro(p) { sombra(fontes.map(|f| f.forte), p, [0.93, 0.9, 0.8, 0.9], n, [0.5, 0.5]); } }

        // Pontos juntos viram um só, com a quantidade. A divisão é pelo mundo: não muda ao arrastar o mapa.
        let lado = 26. * e / (s * 100. / passo);
        let mut montes: HashMap<(i32, i32), (usize, [f32; 2], Vec<&Ponto>)> = HashMap::new();
        // O item marcado aparece sozinho, mesmo com a categoria dele desligada.
        let no_andar = |m: &Ponto| m.7.unwrap_or_else(|| self.andar_de(self.camada, [m.0, m.1, m.2])) == self.andar;
        let marcado = self.do_alvo().filter(|_| self.alvos.atual.as_ref().is_some_and(|a| a.c == self.camada));
        for m in self.d.marcas.get(&self.camada).into_iter().flatten() {
            if marcado.is_some_and(|a| ptr::eq(a, m)) { continue; }
            let Some(cat) = self.menu.mostra(&m.3, m.4 != 0) else { continue };
            if !no_andar(m) { continue; }
            let p = ponto(m.0, m.1);
            if dentro(p) { montes.entry(((m.0 / lado).floor() as i32, (m.1 / lado).floor() as i32)).or_insert_with(|| (cat, p, vec![])).2.push(m); }
        }
        let mut montes: Vec<_> = montes.into_values().collect();
        montes.sort_by(|a, b| a.1[1].total_cmp(&b.1[1]).then(a.1[0].total_cmp(&b.1[0])));
        let marcado = marcado.filter(|m| no_andar(m)).and_then(|m| Some((*m.3.first()?, Some(ponto(m.0, m.1)).filter(|p| dentro(*p))?, vec![m])));
        let tem_marcado = marcado.is_some();
        montes.extend(marcado);
        // Com outros pinos por cima, o marcado tem a vez: clicar no mesmo lugar tira a marca.
        let aponta = |q: [f32; 2]| montes.len().checked_sub(1).filter(|i| tem_marcado && { let p = montes[*i].1; (q[0] - p[0]).hypot(q[1] - p[1] + 28. * e) < 26. * e }).or_else(|| self.mirado(&montes, q, e));
        let mira = if self.pad { aponta(tela.map(|t| t / 2.)) } else if !livre || barra || self.arrasta.is_some() && self.moveu > 4. { None } else { aponta(mouse) };
        let clicado = mira.filter(|_| if self.pad { c_marca } else { toque }).and_then(|i| self.escolhe(&montes[i].2, self.olho.map_or([0.; 3], |o| o.eu))).map(|m| ([m.0, m.1, m.2], m.5.clone()));
        self.pinos(ui, &lista, fontes, &montes, mira, e);
        if let Some((cat, p, ms)) = montes.last().filter(|_| tem_marcado) { self.anel(&lista, *cat, *p, ms[0].4 != 0, VERDE, e); }

        // O passo e você, por cima dos pontos.
        let mut alvos: Vec<([f32; 3], usize, Option<i32>)> = id.and_then(|i| self.d.passos.get(i)).map(|l| (l.p, l.c, l.a)).into_iter().collect();
        if let Some((_, r)) = self.rumo.as_ref().filter(|r| r.1.portal) { alvos.push((r.p, r.c, None)); }
        for (p, k, a) in alvos.into_iter().filter(|a| a.1 == self.camada) {
            let q = ponto(p[0], p[1]);
            if !dentro(q) { continue; }
            let a = if a.unwrap_or_else(|| self.andar_de(k, p)) == self.andar { 1. } else { 0.5 };
            self.pulso(&lista, q, a, e);
        }
        if let Some((o, (k, a))) = self.olho.zip(self.eu) && k == self.camada {
            let (q, g, v) = (ponto(o.eu[0], o.eu[1]), o.giro.to_radians(), if a == self.andar { 1. } else { 0.5 });
            voce(&lista, q, g, v, e);
        }
        if let Some(i) = mira {
            let dica = match (tem_marcado && i + 1 == montes.len(), montes[i].2.len() > 1, self.pad) {
                (true, _, false) => tr("Clique: tira a marca"), (true, _, true) => tr("A: tira a marca"),
                (_, true, false) => tr("Clique: marca no jogo o mais perto de você"), (_, true, true) => tr("A: marca no jogo o mais perto de você"),
                (_, _, false) => tr("Clique: marca no jogo"), (_, _, true) => tr("A: marca no jogo"),
            };
            crate::minimapa::ficha(ui, fontes, &montes[i].2.iter().map(|m| (m.5.as_str(), m.6.as_str())).collect::<Vec<_>>(), montes[i].1, tela, e * 1.12, Some(dica));
        }
        drop(montes);
        if self.pad { for (r, cor) in [(8., [0., 0., 0., 0.6]), (7., BRANCO)] { lista.add_circle(tela.map(|t| t / 2.), r * e, cor).thickness(1.6 * e).build(); } }
        drop(lista);
        if let Some((p, n)) = clicado { self.marca(self.camada, p, n); }
        if c_fecha { self.abre(None); return; }

        self.cabeca(ui, fontes, id, clique && barra, e);
        {
            let (d, t, _f) = (ui.get_foreground_draw_list(), if self.pad { tr("Analógico move, gatilhos aproximam, LB e RB trocam de andar, B fecha").to_string() } else { tf!("Roda do mouse aproxima, arrastar move, {} fecha", self.tecla) }, fontes.map(|f| ui.push_font(f.pequena)));
            let (m, tm) = (ui.calc_text_size(&t), tema::agora());
            let p = [(tela[0] + 348. * e - m[0]) / 2., tela[1] - 22. * e - m[1]];
            d.add_rect([p[0] - 14. * e, p[1] - 6. * e], [p[0] + m[0] + 14. * e, p[1] + m[1] + 6. * e], com(tm.fundo, 0.9)).filled(true).rounding(tm.raio.min(14.) * e).build();
            d.add_text(p, tm.cinza, &t);
        }
        let folha = self.folha.map(|f| (f, self.d.linhas as f32));
        self.menu.desenha(ui, fontes, folha, [22. * e, 22. * e], tela[1] - 44. * e, e);
        // O jogo esconde o cursor: aqui ele volta. Em cima do menu, quem desenha é ele.
        let p = *self.parado.get_or_insert(mouse);
        self.cursor |= (mouse[0] - p[0]).hypot(mouse[1] - p[1]) > 3.;
        if self.cursor && !self.pad && livre && !cursor() && mouse[0] >= 0. {
            let (d, a) = (ui.get_foreground_draw_list(), |x: f32, y: f32| [mouse[0] + x * e, mouse[1] + y * e]);
            d.add_triangle(a(0., 0.), a(0., 19.), a(13.5, 13.5), FUNDO).filled(true).build();
            d.add_triangle(a(1.5, 3.5), a(1.5, 16.), a(10.5, 12.3), BRANCO).filled(true).build();
        }
    }

    /// A barra de cima: setor, andares e os atalhos para você e para o passo.
    fn cabeca(&mut self, ui: &Ui, fontes: Option<Fontes>, id: Option<&str>, clique: bool, e: f32) {
        let (tela, tm, m) = (ui.io().display_size, tema::agora(), self.menu.mouse);
        #[derive(Clone, Copy)]
        enum Faz { Antes, Depois, Andar(i32), Eu, Passo, Nada }
        let c = &self.d.camadas[self.camada];
        let mut l: Vec<(String, Faz, bool)> = vec![("<".into(), Faz::Antes, false), (c.n.clone(), Faz::Nada, false), (">".into(), Faz::Depois, false)];
        if c.andares.len() > 1 { l.extend(c.andares.iter().map(|a| (if a.0 == 0 { tr("Térreo").to_string() } else { format!("{:+}", a.0) }, Faz::Andar(a.0), a.0 == self.andar))); }
        if self.eu.is_some() { l.push((tr("Você").into(), Faz::Eu, false)); }
        if id.is_some_and(|i| self.d.passos.contains_key(i)) { l.push((tr("Passo").into(), Faz::Passo, false)); }
        let fonte = |f: &Faz| fontes.map(|x| if matches!(f, Faz::Nada) { x.forte } else { x.normal });
        let mede = |t: &str, f: &Faz| { let _f = fonte(f).map(|f| ui.push_font(f)); ui.calc_text_size(t) };
        let d = ui.get_foreground_draw_list();
        let larg: Vec<f32> = l.iter().map(|(t, f, _)| (mede(t, f)[0] + 22. * e).max(34. * e)).collect();
        let total = larg.iter().sum::<f32>() + 16. * e;
        let (x0, y0, h) = (((tela[0] + 348. * e - total) / 2.).max(370. * e), 22. * e, 44. * e);
        d.add_rect([x0, y0], [x0 + total, y0 + h], com(tm.fundo, 0.97)).filled(true).rounding(tm.raio.min(22.) * e).build();
        let mut x = x0 + 8. * e;
        let mut faz = Faz::Nada;
        for ((t, f, on), w) in l.iter().zip(&larg) {
            let em = m[0] >= x && m[0] < x + w && m[1] >= y0 && m[1] < y0 + h && !matches!(f, Faz::Nada);
            if *on || em { d.add_rect([x + 2. * e, y0 + 6. * e], [x + w - 2. * e, y0 + h - 6. * e], if *on { tm.cor } else { tm.veu(0.14) }).filled(true).rounding(tm.raio.min(16.) * e).build(); }
            let s = mede(t, f);
            { let _f = fonte(f).map(|f| ui.push_font(f)); d.add_text([x + (w - s[0]) / 2., y0 + (h - s[1]) / 2.], if *on { tm.sobre } else { tm.texto }, t); }
            if em && clique { faz = *f; }
            x += w;
        }
        drop(d);
        let n = self.d.camadas.len();
        match faz {
            Faz::Antes | Faz::Depois => { let c = (self.camada + if matches!(faz, Faz::Antes) { n - 1 } else { 1 }) % n; let k = &self.d.camadas[c]; (self.camada, self.andar, self.meio, self.zoom) = (c, 0, [k.w / 2., k.h / 2.], 0.01); }
            Faz::Andar(a) => self.andar = a,
            Faz::Eu => { self.vai_eu(); }
            Faz::Passo => { self.vai_passo(id); }
            Faz::Nada => {}
        }
    }
}
/// O mouse está na altura da barra de cima.
fn barra_em(m: [f32; 2], tela: [f32; 2], e: f32) -> bool { m[1] < 72. * e && m[0] > 360. * e && m[0] < tela[0] }
fn longe(a: [f32; 3], b: [f32; 3]) -> f32 { (a[0] - b[0]).hypot(a[1] - b[1]).hypot(a[2] - b[2]) }

/// Onde um lugar do mundo cai na tela, de -1 a 1 a partir do meio em cada eixo, e quanto está à frente (negativo: atrás).
fn projeta(o: &Olho, p: [f32; 3], aspecto: f32) -> ([f32; 2], f32) { Lente::nova(o, aspecto).ve(p) }
/// As contas da câmera feitas uma vez só, para muitos pontos.
struct Lente { p: [f32; 3], giro: (f32, f32), sobe: (f32, f32), t: f32, aspecto: f32 }
impl Lente {
    fn nova(o: &Olho, aspecto: f32) -> Lente { Lente { p: o.p, giro: o.giro.to_radians().sin_cos(), sobe: o.sobe.to_radians().sin_cos(), t: (o.abre / 2.).to_radians().tan(), aspecto } }
    fn ve(&self, p: [f32; 3]) -> ([f32; 2], f32) {
        let ((sg, cg), (ss, cs)) = (self.giro, self.sobe);
        let d = [p[0] - self.p[0], p[1] - self.p[1], p[2] - self.p[2]];
        let plano = d[0] * cg + d[1] * sg;
        let (frente, lado, cima) = (plano * cs + d[2] * ss, -d[0] * sg + d[1] * cg, -plano * ss + d[2] * cs);
        let t = self.t * frente.abs().max(0.01);
        ([lado / t, -cima / t * self.aspecto], frente)
    }
}
/// Você no mapa: uma gota virada para onde a câmera olha (`g`, em radianos) e o facho do que ela vê. A página desenha igual em `mundo.js`.
fn voce(lista: &hudhook::imgui::DrawListMut, q: [f32; 2], g: f32, v: f32, e: f32) {
    let em = |r: f32, a: f32, c: [f32; 2]| [c[0] + (g + a).cos() * r * e, c[1] + (g + a).sin() * r * e];
    // O facho some para longe e para os lados: camadas finas, uma dentro da outra.
    for i in 0..22 {
        let t = 1. - i as f32 / 22.;
        let (r, l) = (14. + 50. * t, 0.24 + 0.34 * t);
        let mut p = vec![q];
        p.extend((0..=16).map(|k| em(r, l * (k as f32 / 8. - 1.), q)));
        lista.add_polyline(p, [0.36, 0.68, 1., 0.03 * v]).filled(true).build();
    }
    // Um círculo grande e um pequeno na ponta, ligados pela tangente. `m` engorda a forma toda por igual.
    let gota = |m: f32, c: [f32; 2], cor: [f32; 4]| {
        const R: f32 = 8.; const P: f32 = 1.4; const D: f32 = 12.6;
        let b = ((R - P) / D).acos();
        let mut p: Vec<[f32; 2]> = (0..=40).map(|k| em(R + m, b + (std::f32::consts::TAU - 2. * b) * k as f32 / 40., c)).collect();
        p.extend((0..=10).map(|k| em(P + m, b * (k as f32 / 5. - 1.), em(D, 0., c))));
        lista.add_polyline(p, cor).filled(true).build();
    };
    for i in 0..6 { gota(7. - i as f32 * 0.8, [q[0], q[1] + 1.6 * e], [0., 0., 0., 0.09 * v]); }
    gota(2.6, q, [1., 1., 1., v]);
    gota(0., q, [0.1, 0.44, 0.96, v]);
    for i in 0..6 { lista.add_circle(q, (6.8 - i as f32 * 1.1) * e, [0.5, 0.78, 1., 0.1 * v]).filled(true).num_segments(32).build(); }
}

/// O losango verde no lugar do passo, com a distância. Fora da vista, uma seta na borda.
fn losango(ui: &Ui, fontes: Option<Fontes>, o: &Olho, p: [f32; 3], nome: Option<&str>, inicio: Instant, e: f32) {
    let [larg, alt] = ui.io().display_size;
    let m = longe(p, o.eu);
    if m < 1.5 { return; }
    let onde = alvo::lugar(projeta(o, [p[0], p[1], p[2] + 0.4], larg / alt), [larg, alt], 0.);
    let d = ui.get_background_draw_list();
    let preto = |a: f32| [0., 0., 0., a];
    let texto = |c: [f32; 2], t: &str, cor: [f32; 4]| { let _f = fontes.map(|f| ui.push_font(f.pequena)); let c = [c[0] - ui.calc_text_size(t)[0] / 2., c[1]]; for (a, b) in [(-1., 0.), (1., 0.), (0., -1.), (0., 1.), (1., 1.)] { d.add_text([c[0] + a * e, c[1] + b * e], preto(0.7), t); } d.add_text(c, cor, t); };
    match onde { alvo::Lugar::Vista(q) => {
        let onda = inicio.elapsed().as_secs_f32() % 2. / 2.;
        let l = |r: f32, c: [f32; 4]| { let r = r * e; d.add_triangle([q[0], q[1] - r], [q[0] + r * 0.8, q[1]], [q[0] - r * 0.8, q[1]], c).filled(true).build(); d.add_triangle([q[0], q[1] + r], [q[0] - r * 0.8, q[1]], [q[0] + r * 0.8, q[1]], c).filled(true).build(); };
        l(10. + 10. * onda, com(VERDE, 0.28 * (1. - onda)));
        l(11.5, preto(0.8)); l(9., VERDE); l(3.2, preto(0.75));
        texto([q[0], q[1] + 13. * e], &pinos::metros(m), [0.78, 1., 0.84, 1.]);
        if let Some(n) = nome { texto([q[0], q[1] - 32. * e], n, BRANCO); }
    } alvo::Lugar::Borda(c, [dx, dy]) => {
        let s = |a: f32, b: f32| [c[0] + (dx * a - dy * b) * e, c[1] + (dy * a + dx * b) * e];
        for (g, cor) in [(3., preto(0.75)), (0., VERDE)] { d.add_triangle(s(13. + g * 1.6, 0.), s(-6. - g, 10. + g), s(-6. - g, -10. - g), cor).filled(true).build(); }
        texto([c[0] - dx * 34. * e, c[1] - dy * 26. * e - 8. * e], &pinos::metros(m), [0.78, 1., 0.84, 1.]);
    } }
}

#[cfg(test)]
mod testes {
    use super::*;
    /// O que o programa entrega como feito some do mapa, conta na categoria e volta com "Só o que falta" desligado.
    #[test]
    fn feito_do_programa() {
        let d = std::env::temp_dir().join(format!("bittraker-feito-{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("passos.json"), r##"{"passos":{},"cats":[{"id":"a","n":"A","mede":true,"cor":"#ffffff"}],"grupos":[["G","#ffffff",[0]]],"marcas":{"0":[[1,2,3,[0],1,"x",""],[4,5,6,[0],0,"y",""]]},"camadas":[],"vias":[],"rotulos":[]}"##).unwrap();
        let mut g = Guia::novo(d.clone());
        g.reler();
        let m = &g.d.marcas[&0];
        g.menu.soma(m.iter().map(|p| (&p.3[..], p.4 != 0, p.5.as_str())));
        assert_eq!(g.menu.conta, [[1, 2]]);
        assert_eq!(m.iter().map(|p| g.menu.mostra(&p.3, p.4 != 0)).collect::<Vec<_>>(), [None, Some(0)]);
        g.menu.tudo = true;
        assert_eq!(g.menu.mostra(&m[0].3, true), Some(0));
        let _ = fs::remove_dir_all(d);
    }
    /// O item marcado fica com a categoria desligada, tem o ícone dela e some quando o programa diz que foi pego.
    #[test]
    fn marcado_ate_ser_pego() {
        let d = std::env::temp_dir().join(format!("bittraker-marcado-{}", std::process::id())).join("jogo");
        fs::create_dir_all(&d).unwrap();
        let poe = |a: u8, b: u8| fs::write(d.join("passos.json"), format!(r##"{{"quem":"v1","passos":{{}},"cats":[{{"id":"a","n":"A","cor":"#ffffff"}},{{"id":"c","n":"Cofres","off":true,"cor":"#ffffff"}}],"grupos":[["G","#ffffff",[0,1]]],"marcas":{{"0":[[1,2,3,[0],0,"Caixa",""],[4,5,6,[1],{a},"Cofre",""],[4,5,6,[1],{b},"Cofre",""]]}},"camadas":[],"vias":[],"rotulos":[]}}"##)).unwrap();
        let abre = || { let mut g = Guia::novo(d.clone()); g.reler(); g };
        poe(0, 0);
        let mut g = abre();
        assert!(g.icone_do_alvo().is_none());
        g.alvos.clica(Alvo { c: 0, p: [4., 5., 6.], n: "Cofre".into(), ja: false });
        assert_eq!((g.icone_do_alvo().unwrap().cat, g.menu.mostra(&[1], false)), (1, None));
        // Dois iguais no mesmo lugar: um pego ainda deixa o outro.
        poe(1, 0); assert!(abre().icone_do_alvo().is_some());
        poe(1, 1); assert!(abre().icone_do_alvo().is_none());
        poe(0, 0); assert!(abre().icone_do_alvo().is_none());
        let _ = fs::remove_dir_all(d.parent().unwrap());
    }
    /// Nos mapas com várias folhas, a marca é da folha dela, e só tem direção no mundo se der para comparar as medidas.
    #[test]
    fn marcado_noutra_folha() {
        let d = std::env::temp_dir().join(format!("bittraker-folha-{}", std::process::id())).join("jogo");
        fs::create_dir_all(&d).unwrap();
        let folha = |junto: bool| format!(r#"{{"n":"F","x":0,"z":0,"w":10,"h":10,"passo":100,"andares":[[0,0]],"junto":{junto}}}"#);
        let poe = |feito: u8, junto: bool| fs::write(d.join("passos.json"), format!(r##"{{"quem":"v1","passos":{{}},"cats":[{{"id":"a","n":"A","cor":"#ffffff"}}],"grupos":[["G","#ffffff",[0]]],"marcas":{{"0":[[4,5,6,[0],1,"Arma",""]],"1":[[4,5,6,[0],{feito},"Arma",""]]}},"camadas":[{0},{0}],"vias":[],"rotulos":[]}}"##, folha(junto))).unwrap();
        let abre = || { let mut g = Guia::novo(d.clone()); g.reler(); g.eu = Some((0, 0)); g };
        poe(0, false);
        let mut g = abre();
        g.marca(1, [4., 5., 6.], "Arma".into());
        // O igual da folha 0 já foi pego e não conta; de longe, sem medidas em comum, não há direção.
        assert!(abre().icone_do_alvo().is_some());
        assert_eq!(abre().rumo_do_alvo([0.; 3]), None);
        let mut g = abre(); g.eu = Some((1, 0)); assert_eq!(g.rumo_do_alvo([0.; 3]), Some([4., 5., 6.]));
        poe(0, true); assert_eq!(abre().rumo_do_alvo([0.; 3]), Some([4., 5., 6.]));
        poe(1, true); assert!(abre().icone_do_alvo().is_none());
        let _ = fs::remove_dir_all(d.parent().unwrap());
    }
    #[test]
    fn na_tela() {
        let o = Olho { p: [0.; 3], eu: [0.; 3], mapa: None, giro: 0., sobe: 0., abre: 90. };
        let perto = |a: ([f32; 2], f32), b: [f32; 2]| assert!((a.0[0] - b[0]).abs() < 1e-3 && (a.0[1] - b[1]).abs() < 1e-3, "{a:?} {b:?}");
        // Olhando para o leste: o sul fica à direita e o alto, em cima.
        perto(projeta(&o, [10., 0., 0.], 1.), [0., 0.]);
        perto(projeta(&o, [10., 10., 0.], 1.), [1., 0.]);
        perto(projeta(&o, [10., 0., 5.], 1.), [0., -0.5]);
        assert!(projeta(&o, [-10., 0., 0.], 1.).1 < 0.);
        // Olhando para o alto, o que está acima vem para o meio.
        perto(projeta(&Olho { sobe: 45., ..o }, [10., 0., 10.], 1.), [0., 0.]);
        perto(projeta(&Olho { giro: 90., ..o }, [0., 10., 0.], 1.), [0., 0.]);
    }
    #[test]
    fn chat_nao_abre_o_mapa() {
        let (mut c, t) = (Conversa::default(), Instant::now());
        let em = |ms: u64| t + Duration::from_millis(ms);
        assert!(!c.passo(false, false, false, false, em(0)));
        // Enter abre o chat e, segurado, não conta de novo; escrever e parar um pouco continua no chat; Enter envia.
        assert!(c.passo(true, false, false, false, em(10)) && c.passo(true, false, false, false, em(20)));
        assert!(c.passo(false, false, false, true, em(9000)) && c.passo(false, false, false, false, em(28000)));
        assert!(!c.passo(true, false, false, false, em(28100)) && !c.passo(false, false, false, false, em(28200)));
        // Um "a" no texto não é andar; segurar é.
        assert!(c.passo(true, false, false, false, em(30000)) && c.passo(false, false, true, true, em(30100)) && c.passo(false, false, false, false, em(30200)));
        assert!(c.passo(false, false, true, true, em(30300)) && !c.passo(false, false, true, true, em(31000)));
        // Esc desiste, e muito tempo parado também.
        assert!(c.passo(true, false, false, false, em(40000)) && !c.passo(false, true, false, false, em(40100)));
        assert!(c.passo(true, false, false, false, em(50000)) && !c.passo(false, false, false, false, em(71000)));
    }
    /// Os campos saem do executável do jogo instalado: `ABF_EXE=…\AbioticFactor-Win64-Shipping.exe`.
    #[test]
    fn campos_do_jogo() {
        let Some(b) = std::env::var_os("ABF_EXE").map(|f| fs::read(f).unwrap()) else { return };
        let u = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) as usize;
        let pe = u(0x3c);
        let s = pe + 24 + (u(pe + 20) & 0xffff) + 40;
        assert_eq!(&b[s..s + 6], b".rdata");
        let c = campos(&b[u(s + 20)..u(s + 20) + u(s + 16)], 0x1_4000_0000 + u(s + 12)).unwrap();
        println!("{c:x?}");
        assert!(c.instancia.contains(&0x1d8) && (c.jogadores, c.controle, c.camera, c.dono, c.vista) == (0x38, 0x30, 0x350, 0x298, 0x13a0));
    }
}
