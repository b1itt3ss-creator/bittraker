//! Só na versão de teste (`--features controle-falso`): o teclado e o mouse vêm de um arquivo, e o jogo não prende nem move o cursor do Windows,
//! nem traz a janela para a frente. Assim dá para testar com alguém usando o computador. Nunca vai no programa.
use crate::darksouls3::{desvia, funcao};
use hudhook::mh::MH_ApplyQueued;
use hudhook::windows::Win32::Foundation::POINT;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::{fs, path::Path, thread, time::Duration};

static BAIXAS: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// x e y do cursor na tela; o bit 31 diz que há um.
static RATO: AtomicU32 = AtomicU32::new(0);

pub fn baixa(k: usize) -> bool { BAIXAS[k / 64 & 3].load(Relaxed) >> (k % 64) & 1 == 1 }
unsafe extern "system" fn tecla(k: i32) -> i16 { if baixa(k as usize & 255) { i16::MIN } else { 0 } }
unsafe extern "system" fn teclas(b: *mut u8) -> i32 { for k in 0..255 { unsafe { *b.add(k) = if baixa(k) { 0x80 } else { 0 }; } } 1 }
unsafe extern "system" fn onde(p: *mut POINT) -> i32 { let r = RATO.load(Relaxed); unsafe { *p = if r == 0 { POINT { x: 5, y: 5 } } else { POINT { x: (r & 0x7fff) as i32, y: (r >> 16 & 0x7fff) as i32 } }; } 1 }
static JANELA: AtomicUsize = AtomicUsize::new(0);
static FRENTE: AtomicUsize = AtomicUsize::new(0);
/// Com `.tec` terminado em 255, o jogo pensa que a janela dele é a da frente.
unsafe extern "system" fn frente() -> usize { let j = JANELA.load(Relaxed); if j != 0 && baixa(255) { return j; } unsafe { std::mem::transmute::<usize, unsafe extern "system" fn() -> usize>(FRENTE.load(Relaxed))() } }
/// O cursor de verdade está em outra janela: para o jogo, escondido, como ao jogar.
unsafe extern "system" fn cursor(c: *mut hudhook::windows::Win32::UI::WindowsAndMessaging::CURSORINFO) -> i32 { unsafe { (*c).flags = Default::default(); } 1 }
unsafe extern "system" fn nada_1(_: usize) -> i32 { 1 }
unsafe extern "system" fn nada_2(_: i32, _: i32) -> i32 { 1 }

/// O estado do teclado do DirectInput, montado do arquivo.
pub fn direto(b: &mut [u8]) {
    use hudhook::windows::Win32::UI::Input::KeyboardAndMouse::{MapVirtualKeyW, MAPVK_VK_TO_VSC_EX};
    b.fill(0);
    for k in (8..255).filter(|k| baixa(*k)) { let c = unsafe { MapVirtualKeyW(k as u32, MAPVK_VK_TO_VSC_EX) } as usize; b[c & 0x7f | if c > 0xff { 0x80 } else { 0 }] = 0x80; }
}
/// Arquivo `.tec` ao lado do controle: x e y (u16) e, depois, o número de cada tecla apertada.
pub fn iniciar(souls: bool) {
    let Some(c) = option_env!("CONTROLE_FALSO") else { return };
    let f = Path::new(c).with_extension("tec");
    thread::spawn(move || loop {
        if JANELA.load(Relaxed) == 0 { JANELA.store(crate::janela_do_jogo(), Relaxed); }
        if let Ok(b) = fs::read(&f) && b.len() >= 4 {
            let mut m = [0u64; 4];
            for k in &b[4..] { m[*k as usize / 64] |= 1 << (k % 64); }
            for i in 0..4 { BAIXAS[i].store(m[i], Relaxed); }
            RATO.store(u16::from_le_bytes([b[0], b[1]]) as u32 | (u16::from_le_bytes([b[2], b[3]]) as u32) << 16 | 1 << 31, Relaxed);
        }
        thread::sleep(Duration::from_millis(8));
    });
    let _ = unsafe { hudhook::mh::MH_Initialize() };
    for (n, f) in [(c"GetAsyncKeyState", tecla as *const () as usize), (c"GetKeyState", tecla as *const () as usize), (c"GetKeyboardState", teclas as *const () as usize), (c"GetCursorPos", onde as *const () as usize), (c"GetCursorInfo", cursor as *const () as usize), (c"ClipCursor", nada_1 as *const () as usize), (c"SetForegroundWindow", nada_1 as *const () as usize), (c"SetCursorPos", nada_2 as *const () as usize)] {
        // Nos Souls quem cuida do SetCursorPos é o próprio overlay.
        if souls && n == c"SetCursorPos" { continue; }
        if let Some(o) = funcao("user32.dll", n) { let _ = desvia(o, f, None); }
    }
    if let Some(o) = funcao("user32.dll", c"GetForegroundWindow") { let _ = desvia(o, frente as *const () as usize, Some(&FRENTE)); }
    let _ = unsafe { MH_ApplyQueued() };
}
