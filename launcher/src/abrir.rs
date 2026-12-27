//! Abre o jogo e, só no processo que este launcher criou, injeta o overlay.
use idioma::{tf, tr};
use crate::steam;
use serde::Serialize;
use std::os::windows::{ffi::OsStrExt, io::AsRawHandle, process::CommandExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};
use std::{fs, iter, mem, ptr, thread};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, INVALID_HANDLE_VALUE, LPARAM};
use windows_sys::Win32::System::Diagnostics::{Debug::WriteProcessMemory, ToolHelp::*};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::*};

pub struct Pedido {
    pub id: String, pub appid: u32, pub exe: PathBuf, pub bloqueia: Vec<String>, pub overlay: Option<PathBuf>, /** "dx11" ou "dx12". */ pub api: String,
    /** O que dizer com o jogo aberto e quando o overlay aparecer. */ pub aberto: String, pub dica: String,
    pub dados_overlay: PathBuf, pub root: PathBuf, /** Sem anti-cheat para desligar: o jogo só roda depois de a rede dele ser fechada. */ pub offline: bool,
}
#[derive(Clone, Serialize)]
pub struct Status { pub jogo: String, pub estado: &'static str, pub texto: String }

pub fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> { s.as_ref().encode_wide().chain(iter::once(0)).collect() }
pub fn shell(target: &str) { unsafe { ShellExecuteW(ptr::null_mut(), wide("open").as_ptr(), wide(target).as_ptr(), ptr::null(), ptr::null(), SW_SHOWNORMAL); } }

fn processes() -> Vec<String> { todos().into_iter().map(|p| p.1).collect() }
fn todos() -> Vec<(u32, String)> {
    let mut out = vec![];
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE { return out; }
        let mut e: PROCESSENTRY32W = mem::zeroed();
        e.dwSize = mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut ok = Process32FirstW(snap, &mut e);
        while ok != 0 {
            let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            out.push((e.th32ProcessID, String::from_utf16_lossy(&e.szExeFile[..n]).to_lowercase()));
            ok = Process32NextW(snap, &mut e);
        }
        CloseHandle(snap);
    }
    out
}

fn has_window(pid: u32) -> bool {
    struct Find { pid: u32, found: bool }
    unsafe extern "system" fn each(h: HWND, l: LPARAM) -> i32 {
        unsafe {
            let f = &mut *(l as *mut Find);
            let mut pid = 0;
            GetWindowThreadProcessId(h, &mut pid);
            if pid == f.pid && IsWindowVisible(h) != 0 { f.found = true; return 0; }
        }
        1
    }
    let mut f = Find { pid, found: false };
    unsafe { EnumWindows(Some(each), &mut f as *mut _ as LPARAM); }
    f.found
}

fn inject(child: &Child, dll: &Path) -> Result<(), String> {
    let path = wide(dll);
    let size = path.len() * 2;
    unsafe {
        let p = child.as_raw_handle();
        let load = GetProcAddress(GetModuleHandleW(wide("kernel32.dll").as_ptr()), c"LoadLibraryW".as_ptr().cast()).ok_or(tr("LoadLibraryW não encontrada"))?;
        let mem = VirtualAllocEx(p, ptr::null(), size, MEM_COMMIT | MEM_RESERVE, PAGE_READWRITE);
        if mem.is_null() { return Err(tr("sem acesso ao processo do jogo").into()); }
        if WriteProcessMemory(p, mem, path.as_ptr().cast(), size, ptr::null_mut()) == 0 { VirtualFreeEx(p, mem, 0, MEM_RELEASE); return Err(tr("não consegui escrever no processo do jogo").into()); }
        let start: LPTHREAD_START_ROUTINE = Some(mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn(*mut core::ffi::c_void) -> u32>(load));
        let th = CreateRemoteThread(p, ptr::null(), 0, start, mem, 0, ptr::null_mut());
        if th.is_null() { VirtualFreeEx(p, mem, 0, MEM_RELEASE); return Err(tr("não consegui iniciar o overlay").into()); }
        // Só libera a memória se a thread terminou de ler o caminho.
        let ended = WaitForSingleObject(th, 15000) == 0;
        let mut code = 0;
        GetExitCodeThread(th, &mut code);
        CloseHandle(th);
        if !ended { return Err(tr("o overlay não respondeu").into()); }
        VirtualFreeEx(p, mem, 0, MEM_RELEASE);
        if code == 0 { return Err(tr("o Windows recusou a DLL do overlay").into()); }
    }
    Ok(())
}

/// Com o jogo ainda parado, põe a DLL que fecha a rede dele. Só se ela confirmar o jogo começa a rodar.
fn fecha_rede(child: &Child, dll: &Path, aviso: &Path) -> Result<(), String> {
    inject(child, dll)?;
    let t = Instant::now();
    while !aviso.exists() { if t.elapsed() > Duration::from_secs(10) { return Err(tr("o bloqueio da rede não respondeu").into()); } thread::sleep(Duration::from_millis(50)); }
    unsafe {
        let f = GetProcAddress(GetModuleHandleW(wide("ntdll.dll").as_ptr()), c"NtResumeProcess".as_ptr().cast()).ok_or(tr("o jogo ficou parado"))?;
        let segue: unsafe extern "system" fn(*mut core::ffi::c_void) -> i32 = mem::transmute(f);
        if segue(child.as_raw_handle()) < 0 { return Err(tr("o jogo ficou parado").into()); }
    }
    Ok(())
}

/// Programas, DLLs e configurações na pasta do jogo que não vieram com ele.
pub fn estranhos(dir: &Path, originais: &[serde_json::Value]) -> Vec<String> {
    let mut v: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.file_name().to_string_lossy().into_owned())
        .filter(|n| [".dll", ".exe", ".asi", ".ini", ".toml", ".txt", ".json"].iter().any(|e| n.to_lowercase().ends_with(e)))
        .filter(|n| !originais.iter().any(|o| o.as_str().is_some_and(|o| o.eq_ignore_ascii_case(n)))).collect();
    v.sort();
    v
}

fn mesmo(a: &Path, b: &Path) -> bool { let f = |p: &Path| p.to_string_lossy().replace('/', "\\").to_lowercase(); f(a) == f(b) }
fn com_modulo(pid: u32, dll: &Path) -> bool {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPMODULE, pid);
        if snap == INVALID_HANDLE_VALUE { return false; }
        let mut e: MODULEENTRY32W = mem::zeroed();
        e.dwSize = mem::size_of::<MODULEENTRY32W>() as u32;
        let (mut ok, mut achou) = (Module32FirstW(snap, &mut e), false);
        while ok != 0 && !achou {
            let n = e.szExePath.iter().position(|&c| c == 0).unwrap_or(e.szExePath.len());
            achou = mesmo(Path::new(&String::from_utf16_lossy(&e.szExePath[..n])), dll);
            ok = Module32NextW(snap, &mut e);
        }
        CloseHandle(snap);
        achou
    }
}
/// O jogo que o Bittraker abriu e que continuou rodando depois que o programa fechou: só vale se o overlay daqui está dentro dele.
pub fn ja_aberto(p: &Pedido) -> Option<u32> {
    let (exe, dll) = (p.exe.file_name()?.to_string_lossy().to_lowercase(), p.overlay.as_ref()?);
    todos().into_iter().filter(|x| x.1 == exe).map(|x| x.0).find(|&pid| com_modulo(pid, dll))
}
/// Volta a acompanhar esse jogo até ele fechar. Nada é escrito nele.
pub fn retomar(p: Pedido, pid: u32, diz: impl Fn(Status)) {
    let st = |estado, texto: &str| diz(Status { jogo: p.id.clone(), estado, texto: texto.into() });
    let h = unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, 0, pid) };
    if h.is_null() { st("parado", ""); return; }
    let fim = loop {
        if unsafe { WaitForSingleObject(h, 500) } == 0 { break None; }
        if !p.bloqueia.is_empty() && processes().iter().any(|n| p.bloqueia.iter().any(|b| b.eq_ignore_ascii_case(n))) {
            unsafe { TerminateProcess(h, 1); }
            break Some(tr("O anti-cheat (modo online) apareceu, então fechei o jogo."));
        }
    };
    unsafe { CloseHandle(h); }
    match fim { None => st("parado", ""), Some(e) => st("erro", e) }
}

pub fn jogar(p: Pedido, diz: impl Fn(Status)) {
    let st = |estado, texto: &str| diz(Status { jogo: p.id.clone(), estado, texto: texto.into() });
    if let Err(e) = tentar(&p, &st) { st("erro", &e); }
}

fn tentar(p: &Pedido, st: &dyn Fn(&'static str, &str)) -> Result<(), String> {
    let exe = p.exe.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
    if !p.exe.exists() { return Err(tr("Não achei o jogo instalado.").into()); }
    let bad = |l: &[String]| l.iter().any(|n| p.bloqueia.iter().any(|b| b.eq_ignore_ascii_case(n)));
    let now = processes();
    if p.offline && p.overlay.is_none() { return Err(tr("Falta o overlay.dll, que mantém o jogo fora da rede. Baixe o Bittraker de novo.").into()); }
    if p.offline && now.iter().any(|n| n.starts_with("easyanticheat")) { return Err(tr("Há um anti-cheat de outro jogo rodando. Feche o outro jogo e tente de novo.").into()); }
    if now.contains(&exe) || bad(&now) { return Err(tr("O jogo já está aberto fora do Bittraker. Feche ele e clique em Jogar de novo.").into()); }

    st("abrindo", tr("Esperando a Steam"));
    if !now.iter().any(|n| n == "steam.exe") { Command::new(p.root.join("steam.exe")).arg("-silent").spawn().map_err(|e| e.to_string())?; }
    let t = Instant::now();
    while steam::active_user() == 0 || !processes().iter().any(|n| n == "steam.exe") {
        if t.elapsed() > Duration::from_secs(90) { return Err(tr("A Steam não ficou pronta. Entre na sua conta e tente de novo.").into()); }
        thread::sleep(Duration::from_secs(1));
    }

    // Com o appid no ambiente a Steam não reabre o jogo pelo executável que liga o anti-cheat.
    // Nada é gravado na pasta do jogo: aberto pela Steam, ele é o original.
    let dir = p.exe.parent().unwrap();
    let id = p.appid.to_string();
    let ready = p.dados_overlay.with_extension("ok");
    let rede = p.dados_overlay.with_extension("rede");
    for f in [&ready, &rede] { let _ = fs::remove_file(f); }
    let mut cmd = Command::new(&p.exe);
    cmd.current_dir(dir).env("SteamAppId", &id).env("SteamGameId", &id);
    if p.overlay.is_some() { cmd.env("TRACKER_OVERLAY", &p.dados_overlay).env("TRACKER_API", &p.api); }
    if p.offline { cmd.creation_flags(CREATE_SUSPENDED); }
    st("abrindo", tr("Abrindo o jogo"));
    let mut child = cmd.spawn().map_err(|e| tf!("O jogo não abriu: {}", e))?;

    if let (true, Some(dll)) = (p.offline, &p.overlay) && let Err(e) = fecha_rede(&child, dll, &rede) {
        let _ = child.kill();
        return Err(tf!("Fechei o jogo antes de ele começar: não consegui deixar ele offline ({}).", e));
    }
    let (mut window, mut injected, mut shown) = (None::<Instant>, p.offline, false);
    loop {
        thread::sleep(Duration::from_millis(500));
        if child.try_wait().map_err(|e| e.to_string())?.is_some() { st("parado", ""); return Ok(()); }
        let now = processes();
        if bad(&now) { let _ = child.kill(); return Err(tr("O anti-cheat (modo online) apareceu, então fechei o jogo.").into()); }
        if window.is_none() && has_window(child.id()) { window = Some(Instant::now()); st("aberto", &p.aberto); }
        let Some(w) = window else { continue };
        if let (false, Some(dll), true) = (injected, &p.overlay, w.elapsed() > Duration::from_secs(4)) {
            injected = true;
            if now.iter().any(|n| n.starts_with("easyanticheat")) { st("aberto", &tf!("{}, sem overlay: há um anti-cheat de outro jogo rodando", p.aberto)); }
            else if let Err(e) = inject(&child, dll) { st("aberto", &tf!("{}, sem overlay: {}", p.aberto, e)); }
        }
        if !shown && ready.exists() { shown = true; if !p.dica.is_empty() { st("aberto", &format!("{}. {}", p.aberto, p.dica)); } }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn so_retoma_com_o_overlay_dentro() {
        let eu = std::env::current_exe().unwrap();
        let p = |overlay: &str| Pedido { id: "x".into(), appid: 0, exe: eu.clone(), bloqueia: vec![], overlay: Some(overlay.into()), api: String::new(), aberto: String::new(), dica: String::new(), dados_overlay: PathBuf::new(), root: PathBuf::new(), offline: false };
        let dll = PathBuf::from(std::env::var("SystemRoot").unwrap()).join("System32/KERNEL32.dll");
        assert_eq!(ja_aberto(&p(&dll.to_string_lossy())), Some(std::process::id()), "aberto e com a DLL dentro");
        assert_eq!(ja_aberto(&p("C:/nenhuma/overlay.dll")), None, "aberto por fora: não é nosso");
    }
}
