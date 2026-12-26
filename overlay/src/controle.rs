//! R3 + direcional no controle. O jogo lê o controle por XInputGetState; troco o endereço dessa função na tabela de importação
//! dele, só na memória, para o tracker ver o comando e o jogo não trocar de item ao mesmo tempo. Também é por aqui que o mapa abre.
use crate::eldenring::ler;
use std::mem::transmute;
use std::ptr;
use std::sync::atomic::{AtomicU16, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Memory::{VirtualProtect, PAGE_READWRITE};
use windows_sys::Win32::UI::Input::XboxController::XINPUT_STATE;

pub const CIMA: u16 = 1;
pub const BAIXO: u16 = 2;
pub const ESQUERDA: u16 = 4;
pub const DIREITA: u16 = 8;
const SETAS: u16 = 0xf;
const R3: u16 = 0x80;
/// O botão que abre o mapa no jogo.
const VER: u16 = 0x20;
const A: u16 = 0x1000;

#[derive(Clone, Copy)]
struct Um { /** O A foi num ponto do mapa: o jogo não o vê até soltar. */ a: bool, antes: u16, saida: u16, trocas: u32, /** R3 desceu antes das setas. */ arma: bool, /** Comando dado: o jogo só volta a ver R3 e setas depois que tudo soltar. */ preso: bool, /** No mapa, R3 troca de camada: só passa ao soltar, se não virou comando. */ solta: u64, /** O R3 do comando já mexeu na trava de mira: um segundo toque a devolve. */ volta: u64 }
static CADA: Mutex<[Um; 4]> = Mutex::new([Um { a: false, antes: 0, saida: 0, trocas: 0, arma: false, preso: false, solta: 0, volta: 0 }; 4]);
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static COMANDOS: AtomicU16 = AtomicU16::new(0);
static ABRE: AtomicU64 = AtomicU64::new(0);
static USO: AtomicU64 = AtomicU64::new(0);

fn ms() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }

unsafe extern "system" fn estado(n: u32, s: *mut XINPUT_STATE) -> u32 {
    let r = unsafe { transmute::<usize, unsafe extern "system" fn(u32, *mut XINPUT_STATE) -> u32>(ORIGINAL.load(Relaxed))(n, s) };
    let (0, false, Ok(mut l)) = (r, s.is_null(), CADA.lock()) else { return r };
    let (Some(u), s) = (l.get_mut(n as usize), unsafe { &mut *s }) else { return r };
    let g = &mut s.Gamepad;
    let (b, novas) = (g.wButtons, g.wButtons & !u.antes);
    if b != 0 || g.sThumbLX.unsigned_abs().max(g.sThumbLY.unsigned_abs()) > 12000 { USO.store(ms(), Relaxed); }
    let no_mapa = crate::mapa::agora().is_some();
    if novas & R3 != 0 { u.arma = b & SETAS == 0; }
    if b & R3 != 0 && u.arma && novas & SETAS != 0 { if !u.preso && !no_mapa { u.volta = ms() + 60; } u.preso = true; COMANDOS.fetch_or(novas & SETAS, Relaxed); }
    if no_mapa && u.antes & R3 != 0 && b & R3 == 0 && !u.preso { u.solta = ms() + 60; }
    if b & (R3 | SETAS) == 0 { u.preso = false; }
    if b & A == 0 { u.a = false; } else if novas & A != 0 && no_mapa && crate::mapa::CLICA.load(Relaxed) { u.a = true; crate::mapa::CLICOU.store(true, Relaxed); }
    u.antes = b;
    if u.preso { g.wButtons &= !(R3 | SETAS); } else if no_mapa { g.wButtons &= !R3; if ms() < u.solta { g.wButtons |= R3; } }
    if u.a { g.wButtons &= !A; }
    let quando = ms();
    if (u.volta..u.volta + 60).contains(&quando) { g.wButtons |= R3; }
    let abre = ABRE.load(Relaxed);
    if (abre..abre + 120).contains(&quando) { g.wButtons |= VER; }
    // O número do pacote só anda quando algo muda; aqui a mudança pode ter sido minha.
    if g.wButtons != u.saida { u.saida = g.wButtons; u.trocas = u.trocas.wrapping_add(1); }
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

pub fn ligar() -> Result<(), &'static str> {
    if ORIGINAL.load(Relaxed) != 0 { return Ok(()); }
    let b = unsafe { GetModuleHandleW(ptr::null()) } as usize;
    let vaga = (|| {
        let pe = b + ler::<u32>(b + 0x3c)? as usize;
        let mut d = b + ler::<u32>(pe + 24 + 112 + 8)? as usize;
        loop {
            let [nomes, _, _, dll, tabela] = ler::<[u32; 5]>(d)?;
            if dll == 0 { return None; }
            if ler::<[u8; 6]>(b + dll as usize)?.eq_ignore_ascii_case(b"XINPUT") {
                // XInputGetState é a função número 2.
                for k in 0..64 { match ler::<u64>(b + nomes as usize + k * 8)? { 0 => return None, x if x == 1 << 63 | 2 => return Some(b + tabela as usize + k * 8), _ => {} } }
            }
            d += 20;
        }
    })().ok_or("não achei a leitura do controle")?;
    let mut antes = 0;
    unsafe {
        ORIGINAL.store(ler(vaga).filter(|p| *p != 0).ok_or("controle ainda não carregado")?, Relaxed);
        if VirtualProtect(vaga as _, 8, PAGE_READWRITE, &mut antes) == 0 { ORIGINAL.store(0, Relaxed); return Err("tabela do controle protegida"); }
        ptr::write_unaligned(vaga as *mut usize, estado as *const () as usize);
        VirtualProtect(vaga as _, 8, antes, &mut antes);
    }
    Ok(())
}
