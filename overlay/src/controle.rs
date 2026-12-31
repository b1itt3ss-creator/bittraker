//! R3 + direcional no controle. O jogo lê o controle por XInputGetState; troco o endereço dessa função na tabela de importação
//! dele, só na memória, para o tracker ver o comando e o jogo não trocar de item ao mesmo tempo. Também é por aqui que o mapa abre.
use crate::eldenring::ler;
use std::mem::transmute;
use std::ptr;
use std::sync::atomic::{AtomicU16, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{VirtualProtect, PAGE_EXECUTE_READWRITE};
use windows_sys::Win32::UI::Input::XboxController::{XINPUT_GAMEPAD, XINPUT_STATE};

pub const CIMA: u16 = 1;
pub const BAIXO: u16 = 2;
pub const ESQUERDA: u16 = 4;
pub const DIREITA: u16 = 8;
const SETAS: u16 = 0xf;
const R3: u16 = 0x80;
/// O botão que abre o mapa no jogo.
const VER: u16 = 0x20;
const A: u16 = 0x1000;
const B: u16 = 0x2000;
const LB: u16 = 0x100;
const RB: u16 = 0x200;

/// O que o controle diz, sem o número do pacote.
type Pad = (u16, [u8; 2], [i16; 4]);
fn le(g: &XINPUT_GAMEPAD) -> Pad { (g.wButtons, [g.bLeftTrigger, g.bRightTrigger], [g.sThumbLX, g.sThumbLY, g.sThumbRX, g.sThumbRY]) }
fn poe(g: &mut XINPUT_GAMEPAD, p: Pad) { (g.wButtons, [g.bLeftTrigger, g.bRightTrigger], [g.sThumbLX, g.sThumbLY, g.sThumbRX, g.sThumbRY]) = p; }
/// Com o mapa do tracker na tela o jogo vê o controle parado. Ao fechar, um botão ou gatilho que ainda estava apertado só volta depois de soltar.
#[derive(Clone, Copy)]
struct Corte { botoes: u16, gatilhos: [bool; 2] }
impl Corte {
    fn passa(&mut self, p: Pad, mapa: bool) -> Pad {
        let fundo = p.1.map(|t| t > 30);
        if mapa { *self = Corte { botoes: p.0, gatilhos: fundo }; return (0, [0; 2], [0; 4]); }
        self.botoes &= p.0;
        for k in 0..2 { self.gatilhos[k] &= fundo[k]; }
        (p.0 & !self.botoes, [0, 1].map(|k| if self.gatilhos[k] { 0 } else { p.1[k] }), p.2)
    }
}
/// Para mexer no mapa do tracker com o controle.
#[derive(Default)]
pub struct Mapa { /** Analógico esquerdo, de -1 a 1; positivo é para a direita e para baixo. */ pub anda: [f32; 2], /** Gatilhos: positivo aproxima. */ pub zoom: f32, /** LB e RB. */ pub andar: i32, /** B. */ pub fecha: bool, /** A. */ pub marca: bool }
static NOVAS: AtomicU16 = AtomicU16::new(0);
pub fn mapa() -> Mapa {
    let n = NOVAS.swap(0, Relaxed);
    // Com outra janela na frente, o controle é dela.
    if !na_frente() { return Mapa::default(); }
    let ps = CADA.lock().map_or([(0, [0; 2], [0; 4]); 4], |l| l.map(|u| u.pad));
    // O maior de cada um: um segundo controle parado não atrapalha.
    let maior = |v: [f32; 4]| v.into_iter().fold(0f32, |a, b| if b.abs() > a.abs() { b } else { a });
    let eixo = |k: usize| maior(ps.map(|p| p.2[k] as f32 / 32767.));
    let (x, y) = (eixo(0), -eixo(1));
    // Folga no meio e, daí para fora, cada vez mais rápido.
    let f = ((x.hypot(y) - 0.24) / 0.76).clamp(0., 1.);
    let g = |k: usize| maior(ps.map(|p| (p.1[k] as f32 - 30.).max(0.) / 225.));
    Mapa { anda: [x, y].map(|v| if f > 0. { v / x.hypot(y) * f * f } else { 0. }), zoom: g(1) - g(0), andar: (n & RB != 0) as i32 - (n & LB != 0) as i32, fecha: n & B != 0, marca: n & A != 0 }
}

#[derive(Clone, Copy)]
struct Um { /** O A foi num ponto do mapa: o jogo não o vê até soltar. */ a: bool, antes: u16, saida: Pad, trocas: u32, pad: Pad, corte: Corte, /** R3 desceu antes das setas. */ arma: bool, /** Comando dado: o jogo só volta a ver R3 e setas depois que tudo soltar. */ preso: bool, /** No mapa, R3 troca de camada: só passa ao soltar, se não virou comando. */ solta: u64, /** O R3 do comando já mexeu na trava de mira: um segundo toque a devolve. */ volta: u64 }
static CADA: Mutex<[Um; 4]> = Mutex::new([Um { a: false, antes: 0, saida: (0, [0; 2], [0; 4]), trocas: 0, pad: (0, [0; 2], [0; 4]), corte: Corte { botoes: 0, gatilhos: [false; 2] }, arma: false, preso: false, solta: 0, volta: 0 }; 4]);
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static COMANDOS: AtomicU16 = AtomicU16::new(0);
static ABRE: AtomicU64 = AtomicU64::new(0);
static USO: AtomicU64 = AtomicU64::new(0);

/// A janela na frente é a deste jogo? Fora dela, mouse, teclado e controle são dos outros programas.
pub fn na_frente() -> bool {
    use hudhook::windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)); }
    pid == std::process::id()
}
fn ms() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }

unsafe extern "system" fn estado(n: u32, s: *mut XINPUT_STATE) -> u32 {
    let r = unsafe { transmute::<usize, unsafe extern "system" fn(u32, *mut XINPUT_STATE) -> u32>(ORIGINAL.load(Relaxed))(n, s) };
    #[cfg(feature = "controle-falso")]
    let r = falso(n, s).unwrap_or(r);
    if r != 0 && let (Ok(mut l), true) = (CADA.lock(), n < 4) { l[n as usize].pad = (0, [0; 2], [0; 4]); }
    let (0, false, Ok(mut l)) = (r, s.is_null(), CADA.lock()) else { return r };
    let (Some(u), s) = (l.get_mut(n as usize), unsafe { &mut *s }) else { return r };
    let g = &mut s.Gamepad;
    let (b, novas) = (g.wButtons, g.wButtons & !u.antes);
    if b != 0 || g.sThumbLX.unsigned_abs().max(g.sThumbLY.unsigned_abs()) > 12000 { USO.store(ms(), Relaxed); }
    let no_mapa = crate::mapa::agora().is_some();
    let nosso = crate::darksouls3::MAPA.load(Relaxed);
    u.pad = le(g);
    if nosso { NOVAS.fetch_or(novas & (LB | RB | B | A), Relaxed); } else { NOVAS.store(0, Relaxed); }
    if novas & R3 != 0 { u.arma = b & SETAS == 0; }
    if b & R3 != 0 && u.arma && novas & SETAS != 0 { if !u.preso && !no_mapa && !nosso { u.volta = ms() + 60; } u.preso = true; COMANDOS.fetch_or(novas & SETAS, Relaxed); }
    if no_mapa && u.antes & R3 != 0 && b & R3 == 0 && !u.preso { u.solta = ms() + 60; }
    if b & (R3 | SETAS) == 0 { u.preso = false; }
    if b & A == 0 { u.a = false; } else if novas & A != 0 && no_mapa && crate::mapa::CLICA.load(Relaxed) { u.a = true; crate::mapa::CLICOU.store(true, Relaxed); }
    u.antes = b;
    if u.preso { g.wButtons &= !(R3 | SETAS); } else if no_mapa { g.wButtons &= !R3; if ms() < u.solta { g.wButtons |= R3; } }
    if u.a { g.wButtons &= !A; }
    let p = u.corte.passa(le(g), nosso);
    poe(g, p);
    let quando = ms();
    if (u.volta..u.volta + 60).contains(&quando) { g.wButtons |= R3; }
    let abre = ABRE.load(Relaxed);
    if (abre..abre + 120).contains(&quando) { g.wButtons |= VER; }
    // O número do pacote só anda quando algo muda; aqui a mudança pode ter sido minha.
    if le(g) != u.saida { u.saida = le(g); u.trocas = u.trocas.wrapping_add(1); }
    s.dwPacketNumber = s.dwPacketNumber.wrapping_add(u.trocas);
    r
}

/// Setas apertadas com R3 desde a última vez.
pub fn comandos() -> u16 { COMANDOS.swap(0, Relaxed) }
/// Há um controle em uso (mexido há pouco)?
pub fn em_uso() -> bool { ms().saturating_sub(USO.load(Relaxed)) < 60_000 }
/// Quando o controle foi mexido pela última vez.
pub fn ultimo() -> u64 { USO.load(Relaxed) }
/// Aperta o botão do mapa por um instante, depois de a trava de mira voltar ao que era.
pub fn abre_mapa() { ABRE.store(ms() + 170, Relaxed); }

/// Onde o jogo guarda o endereço de uma função que ele importa, pelo nome ou pelo número.
fn vaga(de: &[u8], nome: &[u8], numero: u64) -> Option<usize> {
    let b = unsafe { GetModuleHandleW(ptr::null()) } as usize;
    let pe = b + ler::<u32>(b + 0x3c)? as usize;
    let mut d = b + ler::<u32>(pe + 24 + 112 + 8)? as usize;
    let igual = |o: usize, t: &[u8]| t.iter().enumerate().all(|(i, c)| ler::<u8>(o + i).is_some_and(|x| x.eq_ignore_ascii_case(c)));
    loop {
        let [nomes, _, _, dll, tabela] = ler::<[u32; 5]>(d)?;
        if dll == 0 { return None; }
        if igual(b + dll as usize, de) {
            for k in 0..512 { match ler::<u64>(b + nomes as usize + k * 8)? { 0 => break, x if if x >> 63 == 1 { numero != 0 && x & 0xffff == numero } else { numero == 0 && igual(b + x as usize + 2, nome) } => return Some(b + tabela as usize + k * 8), _ => {} } }
        }
        d += 20;
    }
}
/// Troca o endereço e guarda o de antes. No Dark Souls II há código do jogo na mesma página da tabela: ela nunca pode deixar de ser executável.
fn troca(vaga: usize, minha: usize, original: &AtomicUsize) -> Result<(), &'static str> {
    let mut antes = 0;
    unsafe {
        original.store(ler(vaga).filter(|p| *p != 0).ok_or("função ainda não carregada")?, Relaxed);
        if VirtualProtect(vaga as _, 8, PAGE_EXECUTE_READWRITE, &mut antes) == 0 { original.store(0, Relaxed); return Err("tabela do jogo protegida"); }
        ptr::write_unaligned(vaga as *mut usize, minha);
        VirtualProtect(vaga as _, 8, antes, &mut antes);
    }
    Ok(())
}
pub fn ligar() -> Result<(), &'static str> {
    if ORIGINAL.load(Relaxed) != 0 { return Ok(()); }
    // XInputGetState é a função número 2.
    let v = vaga(b"XINPUT", b"XInputGetState", 2).ok_or("não achei a leitura do controle")?;
    #[cfg(feature = "controle-falso")]
    if let Some(c) = vaga(b"XINPUT", b"XInputGetCapabilities", 4) { static C: AtomicUsize = AtomicUsize::new(0); troca(c, tem as *const () as usize, &C)?; }
    troca(v, estado as *const () as usize, &ORIGINAL)
}

// ---- o teclado que o jogo pergunta ao Windows, sem passar pelas mensagens nem pelo DirectInput
static TECLA: AtomicUsize = AtomicUsize::new(0);
static TECLA_JA: AtomicUsize = AtomicUsize::new(0);
static TECLAS: AtomicUsize = AtomicUsize::new(0);
type Le = unsafe extern "system" fn(i32) -> i16;
unsafe extern "system" fn tecla(k: i32) -> i16 { let r = unsafe { transmute::<usize, Le>(TECLA.load(Relaxed))(k) }; if hudhook::typing::polled(k as usize & 255, r < 0) { 0 } else { r } }
unsafe extern "system" fn tecla_ja(k: i32) -> i16 { let r = unsafe { transmute::<usize, Le>(TECLA_JA.load(Relaxed))(k) }; if hudhook::typing::polled(k as usize & 255, r < 0) { 0 } else { r } }
unsafe extern "system" fn teclas(b: *mut u8) -> i32 {
    let r = unsafe { transmute::<usize, unsafe extern "system" fn(*mut u8) -> i32>(TECLAS.load(Relaxed))(b) };
    if r != 0 && !b.is_null() { for (k, t) in unsafe { std::slice::from_raw_parts_mut(b, 256) }.iter_mut().enumerate() { if hudhook::typing::polled(k, *t & 0x80 != 0) { *t = 0; } } }
    r
}
/// Os outros lugares, nas partes só de leitura do jogo, com o mesmo endereço. No Dark Souls II a tabela que o cabeçalho
/// indica é uma cópia: as chamadas do jogo passam pela original.
fn copias(valor: usize) -> Vec<usize> {
    let b = unsafe { GetModuleHandleW(ptr::null()) } as usize;
    let Some(pe) = ler::<u32>(b + 0x3c).map(|x| b + x as usize) else { return vec![] };
    let (n, o) = (ler::<u16>(pe + 6).unwrap_or(0) as usize, ler::<u16>(pe + 20).unwrap_or(0) as usize);
    (0..n).filter_map(|i| ler::<[u32; 10]>(pe + 24 + o + i * 40)).filter(|s| s[9] & 0xe000_0000 == 0x4000_0000)
        .flat_map(|s| (0..s[2] as usize / 8).map(move |k| b + s[3] as usize + k * 8)).filter(|v| ler::<usize>(*v) == Some(valor)).collect()
}
/// Só nas chamadas do próprio jogo: as do tracker continuam vendo as teclas. Diz quais ele usa.
pub fn ligar_teclado() -> Vec<&'static str> {
    [("GetKeyState", tecla as *const () as usize, &TECLA), ("GetAsyncKeyState", tecla_ja as *const () as usize, &TECLA_JA), ("GetKeyboardState", teclas as *const () as usize, &TECLAS)].into_iter()
        .filter(|(n, minha, o)| {
            if o.load(Relaxed) != 0 { return false; }
            let Some(v) = vaga(b"USER32", n.as_bytes(), 0) else { return false };
            let outras = ler(v).filter(|p| *p != 0).map(copias).unwrap_or_default();
            troca(v, *minha, o).is_ok() && outras.into_iter().filter(|x| *x != v).all(|x| troca(x, *minha, o).is_ok())
        }).map(|x| x.0).collect()
}

/// O jogo pergunta primeiro se há um controle: há, comum, no lugar 0.
#[cfg(feature = "controle-falso")]
unsafe extern "system" fn tem(n: u32, _: u32, c: *mut windows_sys::Win32::UI::Input::XboxController::XINPUT_CAPABILITIES) -> u32 {
    if n != 0 || c.is_null() { return 1167; }
    unsafe { ptr::write_bytes(c, 0, 1); (*c).Type = 1; (*c).SubType = 1; poe(&mut (*c).Gamepad, (0xf3ff, [255; 2], [-1; 4])); }
    0
}
/// Só na versão de teste: um controle escrito num arquivo de 12 bytes, no lugar do de verdade.
#[cfg(feature = "controle-falso")]
fn falso(n: u32, s: *mut XINPUT_STATE) -> Option<u32> {
    let b = std::fs::read(option_env!("CONTROLE_FALSO")?).ok().filter(|b| n == 0 && b.len() == 12 && !s.is_null())?;
    static VEZ: AtomicUsize = AtomicUsize::new(1);
    let i = |k: usize| i16::from_le_bytes([b[k], b[k + 1]]);
    unsafe { (*s).dwPacketNumber = VEZ.fetch_add(1, Relaxed) as u32; poe(&mut (*s).Gamepad, (i(0) as u16, [b[2], b[3]], [i(4), i(6), i(8), i(10)])); }
    Some(0)
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn com_o_mapa_aberto_o_jogo_ve_tudo_solto() {
        let nada: Pad = (0, [0; 2], [0; 4]);
        let mut c = Corte { botoes: 0, gatilhos: [false; 2] };
        // Andando e com o ataque apertado quando o mapa abre.
        let anda: Pad = (A, [0, 255], [0, 32767, 9000, 0]);
        assert_eq!(c.passa(anda, false), anda);
        assert_eq!(c.passa(anda, true), nada);
        // Fecha com o B: ele e o gatilho só voltam depois de soltar; o analógico, na hora.
        assert_eq!(c.passa((B, [0, 255], [0, 32767, 0, 0]), true), nada);
        assert_eq!(c.passa((B, [0, 255], [0, 32767, 0, 0]), false), (0, [0; 2], [0, 32767, 0, 0]));
        assert_eq!(c.passa((B | A, [90, 255], [0; 4]), false), (A, [90, 0], [0; 4]));
        assert_eq!(c.passa(nada, false), nada);
        assert_eq!(c.passa((B, [0, 255], [0; 4]), false), (B, [0, 255], [0; 4]));
    }
}
