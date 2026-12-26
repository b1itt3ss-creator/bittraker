//! Janela sem bordas do Dark Souls II: a opção fica no menu do jogo, posta pelo overlay, e aqui a moldura sai pelo Windows.
//! Nada disto entra no jogo, então a escolha vale também com ele aberto pela Steam.
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;
use std::{fs, ptr, thread};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const EXE: &str = "DarkSoulsII.exe";
/// Escrito pela opção do menu do jogo.
const ESCOLHA: &str = "dados/darksouls2-janela.txt";
const MOLDURA: u32 = WS_CAPTION | WS_THICKFRAME;
const BOTOES: u32 = WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX;
/// A linha fina que alguns jogos têm em volta, à parte da moldura.
const LINHA: u32 = WS_EX_CLIENTEDGE | WS_EX_WINDOWEDGE | WS_EX_STATICEDGE | WS_EX_DLGMODALFRAME;
/// A chave ao lado do Jogar.
static LIGADA: AtomicBool = AtomicBool::new(false);
pub fn liga(sim: bool) { LIGADA.store(sim, Relaxed); }

fn programa(h: HWND) -> Option<String> {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() { return None; }
        let (mut b, mut n) = ([0u16; 512], 512);
        let ok = QueryFullProcessImageNameW(p, 0, b.as_mut_ptr(), &mut n);
        CloseHandle(p);
        (ok != 0).then(|| String::from_utf16_lossy(&b[..n as usize]).to_lowercase())
    }
}
/// A janela do jogo, pelo nome do programa.
fn janela(exe: &str) -> Option<HWND> {
    struct Acha { exe: String, h: HWND }
    unsafe extern "system" fn cada(h: HWND, l: LPARAM) -> i32 {
        unsafe {
            let a = &mut *(l as *mut Acha);
            if IsWindowVisible(h) != 0 && GetWindow(h, GW_OWNER).is_null() && programa(h).is_some_and(|p| p.ends_with(&a.exe)) { a.h = h; return 0; }
        }
        1
    }
    let mut a = Acha { exe: format!("\\{}", exe.to_lowercase()), h: ptr::null_mut() };
    unsafe { EnumWindows(Some(cada), &mut a as *mut _ as LPARAM); }
    (!a.h.is_null()).then_some(a.h)
}
/// A janela que ficou sem moldura por aqui: como ela era.
struct Antes { h: HWND, estilo: u32, fora: u32, r: RECT, /** Vezes seguidas em que só o tamanho estava errado. */ vezes: u32, /** Conferidas seguidas em que estava tudo certo. */ certas: u32 }

fn poe(h: HWND, estilo: u32, fora: u32, r: &RECT) {
    unsafe {
        SetWindowLongW(h, GWL_STYLE, estilo as i32);
        SetWindowLongW(h, GWL_EXSTYLE, fora as i32);
        SetWindowPos(h, ptr::null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_FRAMECHANGED | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS);
    }
}
fn cuida(h: HWND, quer: bool, antes: &mut Option<Antes>) {
    unsafe {
        let (estilo, fora) = (GetWindowLongW(h, GWL_STYLE) as u32, GetWindowLongW(h, GWL_EXSTYLE) as u32);
        let (mut r, mut m): (RECT, MONITORINFO) = (std::mem::zeroed(), std::mem::zeroed());
        m.cbSize = size_of::<MONITORINFO>() as u32;
        if IsIconic(h) != 0 || GetWindowRect(h, &mut r) == 0 || GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m) == 0 { return; }
        if antes.as_ref().is_some_and(|a| a.h != h) { *antes = None; }
        let (com, t) = (estilo & MOLDURA != 0, m.rcMonitor);
        if quer && com {
            let vezes = antes.as_ref().map_or(0, |a| a.vezes);
            *antes = Some(Antes { h, estilo, fora, r, vezes, certas: 0 });
            poe(h, estilo & !(MOLDURA | BOTOES) | WS_POPUP, fora & !LINHA, &t);
        } else if com || estilo & WS_POPUP == 0 {
            // Com moldura e sem a opção, ou em tela cheia: é do jogo.
        } else if quer {
            // Um organizador de janelas pode encaixar o jogo ao abrir. Insistir para sempre viraria briga.
            let Some(a) = antes else { return };
            // Cada meio segundo no lugar certo perdoa um pouco: só desiste de quem reencaixa sem parar.
            if fora & LINHA == 0 && [r.left, r.top, r.right, r.bottom] == [t.left, t.top, t.right, t.bottom] { a.certas += 1; if a.certas >= 20 { (a.vezes, a.certas) = (0, 0); } return; }
            a.certas = 0;
            if a.vezes >= 10 { return; }
            a.vezes += 1;
            poe(h, estilo, fora & !LINHA, &t);
        } else if let Some(a) = antes.take() { poe(h, a.estilo, a.fora, &a.r); }
    }
}
/// Acompanha o jogo em segundo plano enquanto o Bittraker estiver aberto.
pub fn acompanha(base: PathBuf) {
    thread::spawn(move || {
        let mut antes = None;
        loop {
            match janela(EXE) {
                Some(h) => cuida(h, LIGADA.load(Relaxed) && fs::read_to_string(base.join(ESCOLHA)).is_ok_and(|t| t == "sem bordas"), &mut antes),
                None => antes = None,
            }
            thread::sleep(Duration::from_millis(500));
        }
    });
}
