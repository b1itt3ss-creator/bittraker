//! O lado do Linux. Abrir o jogo com o overlay fica em `abrir/linux.rs`.
use super::Pasta;
use idioma::tr;
use std::path::PathBuf;
use std::process::{Child, Command};

pub const PROGRAMA: &str = "bittraker";
pub const EXTRATOR: &str = "extrator";
pub const NADA: &str = "/dev/null";
/// O que vai no nome dos arquivos do lançamento: os do Windows trazem `.exe` e não servem aqui.
pub const SUFIXO: &str = "-linux";
/// Como começa um programa deste sistema, e os que vêm no pacote do Bittraker.
pub const MARCA: &[u8] = b"\x7fELF";
pub const PROGRAMAS: &[&str] = &[PROGRAMA, "overlay.dll", "ajudante.exe"];

pub fn caminho(c: &str) -> String { c.into() }
pub fn portugues() -> bool { ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|v| std::env::var(v).ok().filter(|t| !t.is_empty())).is_some_and(|t| t.starts_with("pt")) }
pub fn avisa(e: &str) { eprintln!("Bittraker: {e}"); let _ = Command::new("notify-send").args(["-u", "critical", "Bittraker", e]).status(); }
/// Uma trava num arquivo da pasta de execução do usuário: some sozinha quando o programa fecha.
pub fn primeiro() -> bool {
    static TRAVA: std::sync::OnceLock<std::fs::File> = std::sync::OnceLock::new();
    let d = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, PathBuf::from);
    let Ok(f) = std::fs::File::create(d.join("bittraker.trava")) else { return true };
    let livre = f.try_lock().is_ok();
    let _ = TRAVA.set(f);
    livre
}
pub fn espera_fechar(pid: u32) { let p = PathBuf::from(format!("/proc/{pid}")); for _ in 0..200 { if !p.exists() { return; } std::thread::sleep(std::time::Duration::from_millis(100)); } }

pub fn steam() -> Option<PathBuf> {
    let casa = PathBuf::from(std::env::var_os("HOME")?);
    [".local/share/Steam", ".steam/steam", ".var/app/com.valvesoftware.Steam/.local/share/Steam"].iter().map(|c| casa.join(c)).find(|c| c.join("steamapps").is_dir())
}
/// A conta que entrou por último, em `loginusers.vdf`. O número da conta são os 32 bits de baixo do SteamID64.
pub fn conta_da_steam() -> u32 {
    let t = steam().and_then(|s| std::fs::read_to_string(s.join("config/loginusers.vdf")).ok()).unwrap_or_default();
    ultima_conta(&t)
}
fn ultima_conta(vdf: &str) -> u32 {
    let mut id = 0;
    for l in vdf.lines() {
        let q: Vec<&str> = l.split('"').skip(1).step_by(2).collect();
        match q[..] { [n] => if let Ok(n) = n.parse::<u64>() { id = n as u32 }, [k, "1"] if ["MostRecent", "AutoLogin"].iter().any(|q| k.eq_ignore_ascii_case(q)) => return id, _ => {} }
    }
    0
}
#[test]
fn acha_a_ultima_conta() {
    let v = "\"users\"\n{\n\t\"76561197960265729\"\n\t{\n\t\t\"MostRecent\"\t\t\"0\"\n\t}\n\t\"76561197960265735\"\n\t{\n\t\t\"MostRecent\"\t\t\"1\"\n\t}\n}";
    assert_eq!((ultima_conta(v), ultima_conta("")), (7, 0));
    // A Steam de dezembro de 2026 só escreve `AutoLogin`.
    assert_eq!(ultima_conta(&v.replace("MostRecent", "AutoLogin")), 7);
}
const BG3: u32 = 1086940;
/// No Proton cada jogo tem um Windows só dele, em `compatdata/<appid>`, na mesma biblioteca do jogo.
pub fn pasta(appid: u32, qual: Pasta) -> Result<PathBuf, String> {
    // O Baldur's Gate 3 tem versão de Linux, que guarda o que seria o AppData\Local na pasta do usuário.
    if let (BG3, Pasta::Local, Some(casa)) = (appid, qual, std::env::var_os("HOME")) {
        let d = PathBuf::from(casa).join(".local/share");
        if d.join("Larian Studios/Baldur's Gate 3/PlayerProfiles").is_dir() { return Ok(d); }
    }
    let raiz = steam().ok_or(tr("Não achei a Steam neste computador."))?;
    let u = crate::steam::bibliotecas(&raiz).into_iter().map(|b| b.join(format!("steamapps/compatdata/{appid}/pfx/drive_c/users/steamuser"))).find(|d| d.is_dir()).ok_or(tr("Este jogo ainda não foi aberto pela Steam neste computador."))?;
    Ok(do_usuario(&u, qual))
}
/// Os Protons antigos davam às pastas os nomes do Windows XP. Os de hoje deixam um atalho com o nome velho, e o que não foi aberto desde então só tem o velho.
fn do_usuario(u: &std::path::Path, qual: Pasta) -> PathBuf {
    let nomes: &[&str] = match qual { Pasta::Local => &["AppData/Local", "Local Settings/Application Data"], Pasta::Roaming => &["AppData/Roaming", "Application Data"], Pasta::Documentos => &["Documents", "My Documents"], Pasta::Salvos => &["Saved Games"] };
    u.join(nomes.iter().find(|n| u.join(n).is_dir()).unwrap_or(&nomes[0]))
}
#[test]
fn nomes_das_pastas_do_proton() {
    let d = std::env::temp_dir().join(format!("bittraker-proton-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("Application Data")).unwrap();
    assert_eq!(do_usuario(&d, Pasta::Roaming), d.join("Application Data"));
    assert_eq!(do_usuario(&d, Pasta::Documentos), d.join("Documents"));
    std::fs::create_dir_all(d.join("AppData/Roaming")).unwrap();
    assert_eq!(do_usuario(&d, Pasta::Roaming), d.join("AppData/Roaming"));
    std::fs::remove_dir_all(&d).unwrap();
}

unsafe extern "C" {
    fn prctl(o_que: i32, ...) -> i32;
    #[cfg(target_env = "gnu")]
    fn mallopt(o_que: i32, valor: i32) -> i32;
}
/// Um programa que fecha junto se o Bittraker cair: sozinho, o extrator gravaria na pasta que a próxima abertura vai usar.
/// Vale enquanto existir a linha que o abriu, e quem abre o extrator espera por ele.
pub fn oculto(mut c: Command) -> Command {
    use std::os::unix::process::CommandExt;
    const PR_SET_PDEATHSIG: i32 = 1;
    const SIGKILL: std::ffi::c_ulong = 9;
    // SAFETY: entre o fork e o exec só há esta chamada ao sistema.
    unsafe { c.pre_exec(|| if prctl(PR_SET_PDEATHSIG, SIGKILL) == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }); }
    c
}
/// A glibc guarda para si o que é solto. Com as imagens isso dava 480 MB em vez de 130: as grandes passam a voltar para o sistema na hora.
pub fn enxuga() {
    #[cfg(target_env = "gnu")]
    {
        const M_MMAP_THRESHOLD: i32 = -3;
        const M_ARENA_MAX: i32 = -8;
        // SAFETY: chamado no começo, antes de haver outra linha.
        unsafe { mallopt(M_MMAP_THRESHOLD, 256 << 10); mallopt(M_ARENA_MAX, 2); }
    }
}
/// O `tar` do GNU não abre zip; o `bsdtar`, da libarchive, abre.
pub fn ferramenta(nome: &str) -> Command { Command::new(if nome == "tar" { "bsdtar" } else { nome }) }
/// Já feito em `oculto`: aqui é o próprio programa aberto que pede para fechar junto.
pub fn prende(_: &Child) {}
/// O overlay ainda não publica nada no Linux.
pub fn mapeia(_: &str) -> Option<*const u8> { None }
pub fn solta(_: *const u8) {}
/// Minutos entre a hora daqui e a universal.
pub fn fuso() -> i64 {
    let t = Command::new("date").arg("+%z").output().ok().and_then(|o| String::from_utf8(o.stdout).ok()).and_then(|t| t.trim().parse::<i64>().ok()).unwrap_or(0);
    t / 100 * 60 + t % 100
}
