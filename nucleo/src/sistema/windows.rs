use super::Pasta;
use crate::abrir::wide;
use idioma::tr;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::ptr;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError};
use windows_sys::Win32::System::{JobObjects::*, Memory::*, Threading::*};
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

const SEM_JANELA: u32 = 0x0800_0000;
pub const PROGRAMA: &str = "Bittraker.exe";
pub const EXTRATOR: &str = "extrator.exe";
pub const NADA: &str = "NUL";
/// O que vai no nome dos arquivos do lançamento.
pub const SUFIXO: &str = "";
/// Como começa um programa deste sistema, e os que vêm no pacote do Bittraker.
pub const MARCA: &[u8] = b"MZ";
pub const PROGRAMAS: &[&str] = &[PROGRAMA, "overlay.dll"];

/// Um caminho escrito com `/`, no jeito do sistema.
pub fn caminho(c: &str) -> String { c.replace('/', "\\") }
/// O sistema está em português?
pub fn portugues() -> bool { const PORTUGUES: u16 = 0x16; unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() & 0x3ff == PORTUGUES } }
/// Mostra o erro que impede o programa de abrir.
pub fn avisa(e: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
    unsafe { MessageBoxW(ptr::null_mut(), wide(e).as_ptr(), wide("Bittraker").as_ptr(), MB_ICONERROR); }
}
/// Reserva o nome do programa. `false`: já há outro aberto.
pub fn primeiro() -> bool { unsafe { CreateMutexW(ptr::null(), 0, wide("Bittraker").as_ptr()); GetLastError() != ERROR_ALREADY_EXISTS } }
pub fn espera_fechar(pid: u32) { unsafe { let p = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid); if !p.is_null() { WaitForSingleObject(p, 20_000); CloseHandle(p); } } }

/// A pasta do usuário em que o jogo guarda o save. `_appid` só importa onde cada jogo tem um Windows próprio.
pub fn pasta(_appid: u32, qual: Pasta) -> Result<PathBuf, String> {
    let var = |n: &str| std::env::var(n).map(PathBuf::from).map_err(|e| e.to_string());
    match qual { Pasta::Local => var("LOCALAPPDATA"), Pasta::Roaming => var("APPDATA"), Pasta::Salvos => Ok(var("USERPROFILE")?.join("Saved Games")), Pasta::Documentos => documentos().ok_or_else(|| tr("Não achei a pasta Documentos.").into()) }
}
/// A pasta Documentos pode ter sido mudada de lugar, por isso quem responde é o Windows.
fn documentos() -> Option<PathBuf> {
    use windows_sys::Win32::UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath};
    unsafe {
        let mut p = ptr::null_mut();
        let r = SHGetKnownFolderPath(&FOLDERID_Documents, 0, ptr::null_mut(), &mut p);
        let t = (r == 0 && !p.is_null()).then(|| { let n = (0..).take_while(|i| *p.add(*i) != 0).count(); String::from_utf16_lossy(std::slice::from_raw_parts(p, n)).into() });
        windows_sys::Win32::System::Com::CoTaskMemFree(p.cast());
        t
    }
}
pub fn steam() -> Option<PathBuf> { RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam").and_then(|k| k.get_value::<String, _>("SteamPath")).map(|p| PathBuf::from(p.replace('/', "\\"))).ok() }
/// Conta logada agora na Steam (0 = ninguém).
pub fn conta_da_steam() -> u32 { RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam\\ActiveProcess").and_then(|k| k.get_value("ActiveUser")).unwrap_or(0) }

/// Aqui o que é solto já volta para o sistema.
pub fn enxuga() {}
/// Um programa que roda sem abrir janela.
pub fn oculto(mut c: Command) -> Command { use std::os::windows::process::CommandExt; c.creation_flags(SEM_JANELA); c }
/// `curl` e `tar` vêm com o Windows 10 e 11.
pub fn ferramenta(nome: &str) -> Command { oculto(Command::new(PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32").join(format!("{nome}.exe")))) }
/// Se o Bittraker fechar no meio, o programa que ele abriu fecha junto: sozinho, o extrator gravaria na pasta que a próxima abertura vai usar.
pub fn prende(f: &Child) {
    use std::os::windows::io::AsRawHandle;
    static GRUPO: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    unsafe {
        let g = *GRUPO.get_or_init(|| {
            let g = CreateJobObjectW(ptr::null(), ptr::null());
            let mut i: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            i.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(g, JobObjectExtendedLimitInformation, (&raw const i).cast(), size_of_val(&i) as u32);
            g as usize
        });
        AssignProcessToJobObject(g as _, f.as_raw_handle());
    }
}
/// A memória que o overlay publica com este nome.
pub fn mapeia(nome: &str) -> Option<*const u8> {
    unsafe {
        let h = OpenFileMappingW(FILE_MAP_READ, 0, wide(format!("Local\\{nome}")).as_ptr());
        if h.is_null() { return None; }
        let p = MapViewOfFile(h, FILE_MAP_READ, 0, 0, 0).Value;
        CloseHandle(h);
        (!p.is_null()).then_some(p.cast_const().cast())
    }
}
pub fn solta(p: *const u8) { unsafe { UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: p as _ }); } }
/// Minutos entre a hora daqui e a universal.
pub fn fuso() -> i64 {
    use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
    let mut z: TIME_ZONE_INFORMATION = unsafe { std::mem::zeroed() };
    // 2 é o horário de verão, que tem o próprio desconto.
    let verao = unsafe { GetTimeZoneInformation(&mut z) } == 2;
    -(z.Bias + if verao { z.DaylightBias } else { z.StandardBias }) as i64
}
