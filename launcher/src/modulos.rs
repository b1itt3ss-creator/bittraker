//! Os jogos com suporte. Cada um é um módulo em `jogos/<id>/` (`jogo.json`, `extrator.exe` e `versao.txt`) e se instala à parte:
//! quem baixa o tracker traz só os jogos que quer.
use idioma::{tf, tr};
use serde_json::Value;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{fs, io};

/// O módulo tem que ser da mesma versão do tracker.
pub const VERSAO: &str = env!("CARGO_PKG_VERSION");
/// O repositório no GitHub, de onde vêm os jogos e as versões novas. `BITTRAKER_ORIGEM`, na compilação, troca por outro.
pub const REPO: &str = match option_env!("BITTRAKER_ORIGEM") { Some(o) => o, None => env!("CARGO_PKG_REPOSITORY") };

/// Tudo que tem suporte, na ordem da biblioteca, instalado ou não.
pub fn catalogo() -> Vec<Value> { 
    let mut v: Vec<Value> = serde_json::from_str(include_str!("../../jogos/catalogo.json")).expect("jogos/catalogo.json");
    for m in &mut v { m["resumo"] = tr(m["resumo"].as_str().unwrap_or("")).into(); for t in m["traz"].as_array_mut().into_iter().flatten() { *t = tr(t.as_str().unwrap_or("")).into(); } }
    v
}
pub fn pasta(base: &Path, id: &str) -> PathBuf { base.join("jogos").join(id) }
pub fn instalado(base: &Path, id: &str) -> bool { pasta(base, id).join("jogo.json").exists() }
pub fn em_dia(dir: &Path) -> bool { fs::read_to_string(dir.join("versao.txt")).is_ok_and(|v| v.trim() == VERSAO) }
fn some(r: io::Result<()>) -> Result<(), String> { match r { Err(e) if e.kind() != io::ErrorKind::NotFound => Err(tf!("Não consegui apagar: {}", e)), _ => Ok(()) } }

/// `curl.exe` e `tar.exe` vêm com o Windows 10 e 11.
pub fn windows(programa: &str) -> Command {
    let mut c = Command::new(PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32").join(programa));
    c.creation_flags(0x0800_0000);
    c
}
fn baixar(id: &str, zip: &Path) -> Result<(), String> {
    fs::create_dir_all(zip.parent().unwrap()).map_err(|e| e.to_string())?;
    let s = windows("curl.exe").args(["-fsSL", "--retry", "2", "--connect-timeout", "15", "-o"]).arg(zip).arg(format!("{REPO}/releases/download/v{VERSAO}/{id}.zip")).status().map_err(|e| format!("Não consegui baixar: {e}"))?;
    match s.code() { Some(0) => Ok(()), Some(22) => Err(tr("Este jogo não está no GitHub para esta versão do Bittraker.").into()), _ => Err(tr("Não consegui baixar. Veja se há internet e tente de novo.").into()) }
}
/// Abre o módulo numa pasta nova e só troca a antiga se ele estiver inteiro e for desta versão.
fn abrir(zip: &Path, dir: &Path, appid: &Value) -> Result<(), String> {
    let (nova, velha) = (dir.with_extension("novo"), dir.with_extension("velho"));
    some(fs::remove_dir_all(&nova))?;
    fs::create_dir_all(&nova).map_err(|e| e.to_string())?;
    let certo = windows("tar.exe").arg("-xf").arg(zip).arg("-C").arg(&nova).status().is_ok_and(|s| s.success())
        && fs::read(nova.join("jogo.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).is_some_and(|j| j["appid"] == *appid);
    let r = if !certo { Err(tr("O arquivo do jogo veio com defeito.").into()) } else if !em_dia(&nova) { Err(tr("O arquivo do jogo é de outra versão do Bittraker.").into()) } else { Ok(()) };
    if r.is_err() { let _ = fs::remove_dir_all(&nova); return r; }
    some(fs::remove_dir_all(&velha))?;
    if dir.exists() { fs::rename(dir, &velha).map_err(|e| tf!("A pasta do jogo está em uso: {}", e))?; }
    if let Err(e) = fs::rename(&nova, dir) { let _ = fs::rename(&velha, dir); return Err(e.to_string()); }
    let _ = fs::remove_dir_all(&velha);
    Ok(())
}
/// Instala ou atualiza: primeiro o que veio na pasta `modulos/`, depois o GitHub.
pub fn instalar(base: &Path, id: &str, appid: &Value) -> Result<(), String> {
    let (aqui, dir) = (base.join("modulos").join(format!("{id}.zip")), pasta(base, id));
    if aqui.exists() { let r = abrir(&aqui, &dir, appid); if r.is_ok() { return r; } }
    let baixado = base.join("dados").join(format!("{id}.zip"));
    let r = baixar(id, &baixado).and_then(|_| abrir(&baixado, &dir, appid));
    let _ = fs::remove_file(&baixado);
    r
}
/// Apaga o módulo e o que foi tirado do jogo (mapa e ícones). Ficam as marcações, as anotações e as cópias do save.
pub fn remover(base: &Path, id: &str) -> Result<(), String> {
    some(fs::remove_dir_all(pasta(base, id)))?;
    let d = base.join("dados");
    some(fs::remove_dir_all(d.join(id)))?;
    for f in ["json", "ok"] { let _ = fs::remove_file(d.join(format!("overlay-{id}.{f}"))); }
    Ok(())
}
pub fn tamanho(dir: &Path) -> u64 { fs::read_dir(dir).into_iter().flatten().flatten().map(|f| match f.metadata() { Ok(m) if m.is_dir() => tamanho(&f.path()), Ok(m) => m.len(), _ => 0 }).sum() }
