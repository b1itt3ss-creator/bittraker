//! Os jogos com suporte. Cada um é um módulo em `jogos/<id>/` (`jogo.json`, `extrator.exe` e `modulo.json`) e se instala à parte:
//! quem baixa o tracker traz só os jogos que quer. A versão de cada um é própria, e um jogo pode se atualizar sem o programa mudar.
use crate::atualizador::numeros;
use idioma::{tf, tr};
use serde_json::Value;
use std::collections::BTreeMap;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{fs, io};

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
/// O `modulo.json`: a versão do jogo, a do Bittraker de que ele precisa e o número dos dados, que muda quando o extrator passa a gravar algo diferente.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Modulo { pub versao: [u32; 3], programa: [u32; 3], pub dados: u64 }
fn texto(v: [u32; 3]) -> String { v.map(|n| n.to_string()).join(".") }
impl Modulo {
    fn de(v: &Value) -> Option<Self> { let n = |k: &str| numeros(v[k].as_str()?); Some(Modulo { versao: n("versao")?, programa: n("programa")?, dados: v["dados"].as_u64()? }) }
    /// O que está instalado. Os módulos até a 0.1.1 não têm o arquivo: contam como antigos.
    pub fn aqui(base: &Path, id: &str) -> Option<Self> { Self::em(&pasta(base, id)) }
    fn em(dir: &Path) -> Option<Self> { Self::de(&serde_json::from_slice(&fs::read(dir.join("modulo.json")).ok()?).ok()?) }
    /// O que saiu junto com este programa: o mínimo que ele aceita.
    pub fn daqui(id: &str) -> Option<Self> { Self::de(catalogo().iter().find(|m| m["id"] == id)?) }
    pub fn numero(&self) -> String { texto(self.versao) }
    /// Se este programa é novo o bastante para ele.
    pub fn serve(&self) -> bool { Some(self.programa) <= numeros(VERSAO) }
}
/// A última versão de cada jogo no GitHub. Ficam todas num lançamento só, com a etiqueta `jogos`.
pub fn indice() -> Option<BTreeMap<String, Modulo>> {
    let s = windows("curl.exe").args(["-fsSL", "--connect-timeout", "15", "--max-time", "30"]).arg(format!("{REPO}/releases/download/jogos/jogos.json")).output().ok().filter(|s| s.status.success())?;
    Some(serde_json::from_slice::<Value>(&s.stdout).ok()?.as_object()?.iter().filter_map(|(k, v)| Some((k.clone(), Modulo::de(v)?))).collect())
}
fn some(r: io::Result<()>) -> Result<(), String> { match r { Err(e) if e.kind() != io::ErrorKind::NotFound => Err(tf!("Não consegui apagar: {}", e)), _ => Ok(()) } }

/// `curl.exe` e `tar.exe` vêm com o Windows 10 e 11.
pub fn windows(programa: &str) -> Command {
    let mut c = Command::new(PathBuf::from(std::env::var_os("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32").join(programa));
    c.creation_flags(0x0800_0000);
    c
}
fn baixar(id: &str, versao: &str, zip: &Path) -> Result<(), String> {
    fs::create_dir_all(zip.parent().unwrap()).map_err(|e| e.to_string())?;
    let s = windows("curl.exe").args(["-fsSL", "--retry", "2", "--connect-timeout", "15", "--speed-limit", "1000", "--speed-time", "30", "-o"]).arg(zip).arg(format!("{REPO}/releases/download/jogos/{id}-{versao}.zip")).status().map_err(|e| tf!("Não consegui baixar: {}", e))?;
    match s.code() { Some(0) => Ok(()), Some(22) => Err(tr("Este jogo não está no GitHub para esta versão do Bittraker.").into()), _ => Err(tr("Não consegui baixar. Veja se há internet e tente de novo.").into()) }
}
/// Abre o módulo numa pasta nova e só troca a antiga se ele estiver inteiro, servir neste programa e for da versão pedida ou mais nova.
fn abrir(zip: &Path, dir: &Path, appid: &Value, quer: [u32; 3]) -> Result<(), String> {
    let (nova, velha) = (dir.with_extension("novo"), dir.with_extension("velho"));
    some(fs::remove_dir_all(&nova))?;
    fs::create_dir_all(&nova).map_err(|e| e.to_string())?;
    let certo = windows("tar.exe").arg("-xf").arg(zip).arg("-C").arg(&nova).status().is_ok_and(|s| s.success())
        && fs::read(nova.join("jogo.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()).is_some_and(|j| j["appid"] == *appid);
    let r = if !certo { Err(tr("O arquivo do jogo veio com defeito.").into()) } else if !Modulo::em(&nova).is_some_and(|m| m.serve() && m.versao >= quer) { Err(tr("O arquivo do jogo é de outra versão do Bittraker.").into()) } else { Ok(()) };
    if r.is_err() { let _ = fs::remove_dir_all(&nova); return r; }
    some(fs::remove_dir_all(&velha))?;
    if dir.exists() { fs::rename(dir, &velha).map_err(|e| tf!("A pasta do jogo está em uso: {}", e))?; }
    if let Err(e) = fs::rename(&nova, dir) { let _ = fs::rename(&velha, dir); return Err(e.to_string()); }
    let _ = fs::remove_dir_all(&velha);
    Ok(())
}
/// Instala ou atualiza para a versão pedida ou uma mais nova: primeiro o que veio na pasta `modulos/`, depois o GitHub.
pub fn instalar(base: &Path, id: &str, appid: &Value, quer: [u32; 3]) -> Result<(), String> {
    let (aqui, dir) = (base.join("modulos").join(format!("{id}.zip")), pasta(base, id));
    if aqui.exists() { let r = abrir(&aqui, &dir, appid, quer); if r.is_ok() { return r; } }
    let m = *indice().ok_or(tr("Não consegui baixar. Veja se há internet e tente de novo."))?.get(id).filter(|m| m.versao >= quer).ok_or(tr("Este jogo não está no GitHub para esta versão do Bittraker."))?;
    if !m.serve() { return Err(tf!("A versão nova deste jogo pede o Bittraker {}. Atualize o programa primeiro.", texto(m.programa))); }
    let baixado = base.join("dados").join(format!("{id}.zip"));
    let r = baixar(id, &m.numero(), &baixado).and_then(|_| abrir(&baixado, &dir, appid, m.versao));
    let _ = fs::remove_file(&baixado);
    r
}
/// Apaga o módulo e o que foi tirado do jogo (mapa e ícones). Ficam as marcações e as anotações.
pub fn remover(base: &Path, id: &str) -> Result<(), String> {
    some(fs::remove_dir_all(pasta(base, id)))?;
    let d = base.join("dados");
    some(fs::remove_dir_all(d.join(id)))?;
    let _ = fs::remove_dir_all(d.join(id).with_extension("mapa"));
    for f in ["json", "ok", "rede"] { let _ = fs::remove_file(d.join(format!("overlay-{id}.{f}"))); }
    Ok(())
}
/// O espaço que a pasta ocupa no disco: cada arquivo gasta blocos inteiros de 4 KB, e o mapa são milhares de arquivos pequenos.
pub fn tamanho(dir: &Path) -> u64 { fs::read_dir(dir).into_iter().flatten().flatten().map(|f| match f.metadata() { Ok(m) if m.is_dir() => tamanho(&f.path()), Ok(m) => m.len().next_multiple_of(4096), _ => 0 }).sum() }

#[cfg(test)]
mod testes {
    use super::*;
    use serde_json::json;
    #[test]
    fn versao_de_cada_jogo() {
        let m = |v: &str, p: &str| Modulo::de(&json!({ "versao": v, "programa": p, "dados": 1 }));
        assert!(m("1.10.0", "0.1.2").unwrap().versao > m("1.9.3", "0.1.2").unwrap().versao);
        assert!(m("1.0.0", VERSAO).unwrap().serve() && !m("1.0.0", "99.0.0").unwrap().serve());
        assert!(m("1.0", "0.1.2").is_none() && Modulo::de(&json!({ "versao": "1.0.0" })).is_none());
        // O catálogo que vai no programa tem que servir nele mesmo.
        for j in catalogo() { assert!(Modulo::daqui(j["id"].as_str().unwrap()).unwrap().serve(), "{}", j["id"]); }
    }
    #[test]
    fn so_troca_pelo_que_serve() {
        let d = std::env::temp_dir().join(format!("bittraker-modulo-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        let (de, dir) = (d.join("de"), d.join("jogos").join("x"));
        fs::create_dir_all(&de).unwrap(); fs::create_dir_all(d.join("jogos")).unwrap();
        let zip = |versao: &str, programa: &str| {
            fs::write(de.join("jogo.json"), r#"{"appid":7}"#).unwrap();
            fs::write(de.join("modulo.json"), json!({ "versao": versao, "programa": programa, "dados": 1 }).to_string()).unwrap();
            let z = d.join("x.zip"); let _ = fs::remove_file(&z);
            assert!(windows("tar.exe").arg("-a").arg("-cf").arg(&z).arg("-C").arg(&de).args(["jogo.json", "modulo.json"]).status().unwrap().success());
            z
        };
        let tem = || Modulo::em(&dir).map(|m| m.numero());
        assert!(abrir(&zip("1.0.0", VERSAO), &dir, &json!(7), [1, 0, 0]).is_ok() && tem().as_deref() == Some("1.0.0"));
        // Outro jogo, versão velha e programa novo demais: fica o que estava.
        assert!(abrir(&zip("1.0.1", VERSAO), &dir, &json!(8), [1, 0, 1]).is_err());
        assert!(abrir(&zip("1.0.0", VERSAO), &dir, &json!(7), [1, 0, 1]).is_err());
        assert!(abrir(&zip("1.0.1", "99.0.0"), &dir, &json!(7), [1, 0, 1]).is_err() && tem().as_deref() == Some("1.0.0"));
        assert!(abrir(&zip("1.0.1", VERSAO), &dir, &json!(7), [1, 0, 1]).is_ok() && tem().as_deref() == Some("1.0.1"));
        fs::remove_dir_all(&d).unwrap();
    }
}
