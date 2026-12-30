//! O lado do Linux. A Steam e os saves já têm caminho; abrir o jogo com o overlay ainda não (ver `abrir/linux.rs`).
use super::Pasta;
use idioma::tr;
use std::path::PathBuf;
use std::process::{Child, Command};

pub const PROGRAMA: &str = "bittraker";
pub const EXTRATOR: &str = "extrator";
pub const NADA: &str = "/dev/null";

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
        match q[..] { [n] => if let Ok(n) = n.parse::<u64>() { id = n as u32 }, [k, "1"] if k.eq_ignore_ascii_case("MostRecent") => return id, _ => {} }
    }
    0
}
#[test]
fn acha_a_ultima_conta() {
    let v = "\"users\"\n{\n\t\"76561197960265729\"\n\t{\n\t\t\"MostRecent\"\t\t\"0\"\n\t}\n\t\"76561197960265735\"\n\t{\n\t\t\"MostRecent\"\t\t\"1\"\n\t}\n}";
    assert_eq!((ultima_conta(v), ultima_conta("")), (7, 0));
}
/// No Proton cada jogo tem um Windows só dele, em `compatdata/<appid>`, na mesma biblioteca do jogo.
pub fn pasta(appid: u32, qual: Pasta) -> Result<PathBuf, String> {
    let raiz = steam().ok_or(tr("Não achei a Steam neste computador."))?;
    let u = crate::steam::bibliotecas(&raiz).into_iter().map(|b| b.join(format!("steamapps/compatdata/{appid}/pfx/drive_c/users/steamuser"))).find(|d| d.is_dir()).ok_or(tr("Este jogo ainda não foi aberto pela Steam neste computador."))?;
    Ok(u.join(match qual { Pasta::Local => "AppData/Local", Pasta::Roaming => "AppData/Roaming", Pasta::Documentos => "Documents", Pasta::Salvos => "Saved Games" }))
}

pub fn oculto(c: Command) -> Command { c }
pub fn ferramenta(nome: &str) -> Command { Command::new(nome) }
/// Falta fazer o extrator fechar junto se o Bittraker cair.
pub fn prende(_: &Child) {}
/// O overlay ainda não publica nada no Linux.
pub fn mapeia(_: &str) -> Option<*const u8> { None }
pub fn solta(_: *const u8) {}
/// Minutos entre a hora daqui e a universal.
pub fn fuso() -> i64 {
    let t = Command::new("date").arg("+%z").output().ok().and_then(|o| String::from_utf8(o.stdout).ok()).and_then(|t| t.trim().parse::<i64>().ok()).unwrap_or(0);
    t / 100 * 60 + t % 100
}
