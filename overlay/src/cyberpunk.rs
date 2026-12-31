//! Cyberpunk 2077: onde está a câmera do jogo e para onde ela olha. Só leitura: nada dele é mudado.
//! Do motor se chega à lista de sistemas do jogo, onde cada um tem o tipo ao lado. O nome do tipo diz qual é o da câmera, o do
//! jogador e o do relógio. O da câmera também guarda a do mapa do jogo, enquanto ele está aberto.
use crate::abiotic::{Olho, copia, partes};
use crate::eldenring::{Cab, Canal, ler};
use crate::feito::{self, Quadro, Sistemas};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Os sistemas da câmera, do jogador e do relógio, quando achados.
static CAMERA: AtomicUsize = AtomicUsize::new(0);
static JOGADOR: AtomicUsize = AtomicUsize::new(0);
static RELOGIO: AtomicUsize = AtomicUsize::new(0);
/// Os sistemas que guardam o progresso, para `feito.rs`.
static FEITO: Mutex<Sistemas> = Mutex::new([0; 5]);
/// O relógio andou desde que esta partida carregou: antes disso o progresso ainda está sendo montado.
static ANDOU: AtomicBool = AtomicBool::new(false);
/// A função que toca o motor a cada quadro: o começo dela carrega o endereço dele.
const QUADRO: &str = "40 53 48 83 ec 30 48 8b 0d ? ? ? ? 48 8d 05 ? ? ? ? 48 89 44 24 20 48 8b da c7 44 24 28 00 00 00 00 48 8d 54 24 20";
/// No sistema da câmera: posição (três inteiros), 16 bytes adiante a direção e, depois dela, a abertura.
const VISTA: usize = 0x500;
/// No sistema da câmera: a câmera do mapa do jogo. Vazio com o mapa fechado.
const DO_MAPA: usize = 0x5e0;
/// No sistema do jogador: o personagem, e a marca de que há uma partida carregada. O menu inicial tem personagem, mas não a marca.
const CORPO: usize = 0x140;
const PARTIDA: usize = 0xd1;
/// No sistema do relógio: o tempo de jogo. Para na pausa, nos menus e na tela de carregamento.
const TEMPO: usize = 0x78;

pub fn aqui() -> bool { std::env::current_exe().ok().and_then(|e| Some(e.file_name()?.to_string_lossy().to_lowercase())).is_some_and(|e| e == "cyberpunk2077.exe") }
/// O jogo guarda nomes como FNV-1a de 64 bits.
pub const fn nome(t: &str) -> u64 { let (b, mut h, mut i) = (t.as_bytes(), 0xcbf2_9ce4_8422_2325u64, 0); while i < b.len() { h = (h ^ b[i] as u64).wrapping_mul(0x100_0000_01b3); i += 1; } h }
fn onde(b: &[u8], padrao: &str) -> Option<usize> {
    let p: Vec<Option<u8>> = padrao.split(' ').map(|x| u8::from_str_radix(x, 16).ok()).collect();
    b.windows(p.len()).position(|w| p.iter().zip(w).all(|(p, b)| p.is_none_or(|p| p == *b)))
}
/// O lugar onde o endereço do motor fica guardado.
fn motor() -> Option<usize> {
    let (_, ini, n) = partes().into_iter().find(|p| p.0 == ".text")?;
    let b = copia(ini, n);
    let i = onde(&b, QUADRO)?;
    Some((ini + i + 13).wrapping_add_signed(i32::from_le_bytes(b[i + 9..i + 13].try_into().ok()?) as isize))
}
pub fn ponteiro(v: usize) -> bool { v % 8 == 0 && (0x1_0000..0x7fff_ffff_0000).contains(&v) }
fn lista<const N: usize>(de: usize) -> impl Iterator<Item = usize> { ler::<[usize; N]>(de).into_iter().flatten() }
fn vista(c: usize) -> Option<Olho> { let v = c.checked_add(VISTA)?; let [i, j, k, r, abre]: [f32; 5] = ler(v + 16)?; olha(ler(v)?, [i, j, k, r], abre) }
/// Posição em inteiros, direção e abertura de uma câmera do jogo.
fn olha(q: [i32; 3], [i, j, k, r]: [f32; 4], abre: f32) -> Option<Olho> {
    if !((i * i + j * j + k * k + r * r - 1.).abs() < 0.01 && (5. ..170.).contains(&abre)) || q == [0; 3] { return None; }
    let p = q.map(|v| (v as f64 / 131_072.) as f32);
    // A câmera olha para o próprio norte (y) girado pela direção.
    let f = [2. * (i * j - k * r), 1. - 2. * (i * i + k * k), 2. * (j * k + i * r)];
    // O jogo guarda a abertura de cima a baixo; aqui se usa a de lado a lado, numa tela 16:9.
    let largo = 2. * ((abre / 2.).to_radians().tan() * 16. / 9.).atan().to_degrees();
    Some(Olho { p: [p[0], -p[1], p[2]], eu: [p[0], -p[1], p[2] - 1.6], mapa: None, giro: (-f[1]).atan2(f[0]).to_degrees(), sobe: f[2].clamp(-1., 1.).asin().to_degrees(), abre: largo })
}
const JOGADOR_T: u64 = nome("cpPlayerSystem");
const RELOGIO_T: u64 = nome("gameTimeSystem");
/// O nome da classe de um objeto do jogo.
pub fn classe(o: usize) -> Option<u64> { let t: usize = ler(o.checked_add(0x30)?)?; if !ponteiro(t) { return None; } ler(t + 0x18) }
/// Procura do sistema da câmera: `exe` é onde o programa está na memória, e `ja` guarda os endereços vistos, com a resposta dos que são tipo.
struct Busca { exe: std::ops::Range<usize>, ja: HashMap<usize, bool> }
impl Busca {
    /// Todo objeto do jogo começa por um endereço de dentro do programa.
    fn objeto(&self, p: usize) -> bool { ponteiro(p) && ler::<usize>(p).is_some_and(|v| self.exe.contains(&v)) }
    /// O tipo tem o nome entre os primeiros campos.
    fn tipo(&mut self, t: usize) -> bool {
        const QUAIS: [u64; 2] = [nome("gameCameraSystem"), nome("gameICameraSystem")];
        if !ponteiro(t) { return false; }
        let exe = &self.exe;
        *self.ja.entry(t).or_insert_with(|| ler::<[usize; 8]>(t).is_some_and(|v| exe.contains(&v[0]) && v.iter().any(|v| QUAIS.contains(&(*v as u64)))))
    }
    /// Os sistemas do jogador e do relógio estão na mesma lista que o da câmera.
    fn outros(&self, v: &[usize]) {
        let (mut j, mut r, mut f) = (0, 0, [0; 5]);
        for &o in v { if self.exe.contains(&o) || !self.objeto(o) { continue; } match classe(o) { Some(JOGADOR_T) => j = o, Some(RELOGIO_T) => r = o, Some(c) => if let Some(i) = feito::NOMES.iter().position(|n| *n == c) { f[i] = o; }, _ => {} } }
        JOGADOR.store(j, Relaxed); RELOGIO.store(r, Relaxed);
        if let Ok(mut s) = FEITO.lock() && *s != f { ANDOU.store(false, Relaxed); *s = f; }
    }
    /// Dos sistemas do jogo, o da câmera: a lista guarda o tipo e, logo depois, o objeto.
    fn sistema(&mut self, jogo: usize) -> Option<usize> {
        for l in lista::<16>(jogo).filter(|p| ponteiro(*p)) {
            let Some(b) = [0x8000, 0x2000, 0x800].into_iter().map(|n| copia(l, n)).find(|b| !b.is_empty()) else { continue };
            let v: Vec<usize> = b.chunks_exact(8).map(|c| usize::from_le_bytes(c.try_into().unwrap())).collect();
            // Dentro do programa há tabelas parecidas, só de tipos: o sistema mesmo fica fora dele.
            for w in v.windows(2) { if self.tipo(w[0]) && !self.exe.contains(&w[1]) && self.objeto(w[1]) { self.outros(&v); return Some(w[1]); } }
        }
        None
    }
}
fn procura(motor: usize) -> Option<usize> {
    let m: usize = ler(motor)?;
    let p = partes();
    let mut b = Busca { exe: p.iter().map(|x| x.1).min()?..p.iter().map(|x| x.1 + x.2).max()?, ja: HashMap::new() };
    let mut vistos = HashSet::new();
    // O jogo em si está dois passos adiante do motor; a posição certa muda com a versão.
    for a in lista::<160>(m) { if !ponteiro(a) || !vistos.insert(a) { continue; } for j in lista::<8>(a) { if vistos.insert(j) && b.objeto(j) && let Some(c) = b.sistema(j) { return Some(c); } } }
    None
}
pub fn iniciar(dados: PathBuf) {
    if !aqui() { return; }
    std::thread::spawn(move || {
        let anota = |t: String| { let _ = std::fs::write(dados.join("cyberpunk2077-overlay.log"), t); };
        let Some(m) = motor() else { anota("não achei o motor do jogo\n".into()); return };
        let mut antes = 0;
        std::thread::spawn(progresso);
        std::thread::spawn(posicao);
        for vez in 1.. {
            // O jogo refaz os sistemas ao trocar de partida: confere de tempos em tempos.
            let c = CAMERA.load(Relaxed);
            if c == 0 || vista(c).is_none() {
                let t = std::time::Instant::now();
                let c = procura(m).unwrap_or(0);
                CAMERA.store(c, Relaxed);
                if vez < 20 || c != antes { anota(format!("tentativa {vez}: motor {:x?}, câmera {c:x}, {:?} em {:?}\n", ler::<usize>(m), vista(c).map(|o| (o.p, o.giro, o.sobe, o.abre)), t.elapsed())); }
                antes = c;
            }
            std::thread::sleep(Duration::from_secs(if CAMERA.load(Relaxed) == 0 { 5 } else { 2 }));
        }
    });
}
/// Quatro vezes por segundo: onde você está e para onde olha, para o mapa do tracker. Fora de uma partida não há lugar, e vale o do save.
fn posicao() {
    let Some(mut canal) = Canal::novo() else { return };
    loop {
        let (mapa, pos) = olho().map_or((0, [0.; 4]), |o| (1, lugar(&o)));
        canal.manda(Cab { magica: 0, vez: 0, blocos: 0, mapa, pos, nome: [0; 16] }, None, 1, &[]);
        std::thread::sleep(Duration::from_millis(250));
    }
}
/// Como o save diz: leste, norte e altura; e a direção em radianos, zero no sul.
fn lugar(o: &Olho) -> [f32; 4] { [o.eu[0], -o.eu[1], o.eu[2], (o.giro - 90.).to_radians()] }
/// Uma vez por segundo: o que já foi feito nesta partida. Fora dela não há nada a dizer, e vale o save.
fn progresso() {
    let Some(mut q) = Quadro::novo() else { return };
    loop {
        std::thread::sleep(Duration::from_secs(1));
        if !partida() { ANDOU.store(false, Relaxed); q.manda(&[]); continue; }
        if !ANDOU.load(Relaxed) { continue; }
        let Some(s) = FEITO.lock().ok().map(|s| *s) else { continue };
        let Some(corpo) = achado(&JOGADOR).and_then(|j| ler::<usize>(j + CORPO)) else { continue };
        // O jogo pode estar mexendo nas tabelas agora: só vale o que duas leituras seguidas dizem igual.
        let a = feito::agora(&s, corpo);
        if a == feito::agora(&s, corpo) { q.manda(a.as_deref().unwrap_or(&[])); }
    }
}
fn achado(s: &AtomicUsize) -> Option<usize> { Some(s.load(Relaxed)).filter(|c| *c != 0) }
/// Há uma partida carregada: fora dela, a câmera é a do cenário do menu.
fn partida() -> bool { (|| { let j = achado(&JOGADOR)?; Some(ler::<u8>(j + PARTIDA)? != 0 && ler::<usize>(j + CORPO)? != 0) })() == Some(true) }
pub fn olho() -> Option<Olho> { if !partida() { return None; } vista(achado(&CAMERA)?) }
/// Se o tempo de jogo corre: o último valor, quando mudou e desde quando não para.
#[derive(Default)]
struct Corre { valor: u64, mudou: Option<Instant>, desde: Option<Instant> }
impl Corre {
    /// Durante o carregamento o relógio dá uns saltos soltos: só vale correndo meio segundo sem parar.
    fn passo(&mut self, v: u64, agora: Instant) -> bool {
        if self.mudou.is_none_or(|m| agora - m > Duration::from_millis(250)) { self.desde = None; }
        if v != self.valor { self.valor = v; self.mudou = Some(agora); self.desde.get_or_insert(agora); }
        self.desde.is_some_and(|d| agora - d >= Duration::from_millis(500))
    }
}
/// Todo quadro: se a pessoa está jogando agora, e não num menu, na pausa ou numa tela de carregamento.
pub fn jogando() -> bool {
    static CORRE: Mutex<Corre> = Mutex::new(Corre { valor: 0, mudou: None, desde: None });
    let t = achado(&RELOGIO).and_then(|r| ler::<u64>(r + TEMPO)).unwrap_or(0);
    let sim = CORRE.lock().is_ok_and(|mut c| c.passo(t, Instant::now())) && partida();
    if sim { ANDOU.store(true, Relaxed); }
    sim
}
/// A câmera do mapa do próprio jogo, se ele está aberto.
pub fn mapa() -> Option<Olho> {
    if !partida() { return None; }
    let c = ler::<usize>(achado(&CAMERA)? + DO_MAPA)?;
    // Outros menus também podem pôr uma câmera ali: a do mapa pertence ao objeto do mapa.
    if !ponteiro(c) || classe(ler(c + 0x50)?)? != const { nome("gameuiWorldMapGameObject") } { return None; }
    olha(ler(c + 0xe0)?, ler(c + 0xf0)?, ler(c + 0x128)?)
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn padrao_e_nome() { assert_eq!(onde(&[1, 2, 9, 4], "02 ? 04"), Some(1)); assert_eq!(nome("a"), 0xaf63_dc4c_8601_ec8c); }
    #[test]
    fn relogio() {
        let (mut c, t) = (Corre::default(), Instant::now());
        let mut em = |ms: u64, v: u64| c.passo(v, t + Duration::from_millis(ms));
        // Parado, ou com um salto solto do carregamento: não.
        assert!(!em(0, 5) && !em(300, 5) && !em(600, 9) && !em(620, 11) && !em(1300, 11));
        // Correndo: só depois de meio segundo. Um engasgo curto não esconde; a pausa, sim.
        assert!(!em(1400, 20) && !em(1600, 30) && !em(1800, 40) && em(1950, 50) && em(2100, 50) && !em(2300, 50));
    }
    #[test]
    fn direcao() {
        // Parado olha para o norte, que no mapa é para cima; um quarto de volta à esquerda, para o oeste.
        #[repr(C, align(16))] struct C([u8; VISTA], [i32; 4], [f32; 5]);
        let olha = |q: [f32; 4]| vista(&raw const *Box::leak(Box::new(C([0; VISTA], [131_072 * 10, 131_072 * 20, 131_072 * 3, 0], [q[0], q[1], q[2], q[3], 51.]))) as usize).unwrap();
        let o = olha([0., 0., 0., 1.]);
        assert_eq!(o.p, [10., -20., 3.]); assert!((o.giro + 90.).abs() < 0.01 && o.sobe.abs() < 0.01 && (o.abre - 80.6).abs() < 0.5, "{} {} {}", o.giro, o.sobe, o.abre);
        // O mapa do tracker recebe a posição como no save, com o norte para cima.
        let l = lugar(&o); assert!(l[..2] == [10., 20.] && (l[2] - 1.4).abs() < 0.01 && (l[3] + std::f32::consts::PI).abs() < 0.01, "{l:?}");
        let m = std::f32::consts::FRAC_1_SQRT_2;
        assert!((olha([0., 0., m, m]).giro.abs() - 180.).abs() < 0.01);
        // Girar em torno do leste levanta o olhar.
        assert!((olha([(0.25f32).sin(), 0., 0., (0.25f32).cos()]).sobe - 0.5f32.to_degrees()).abs() < 0.01);
    }
}
