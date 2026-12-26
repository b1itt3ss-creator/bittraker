//! O que é igual para qualquer jogo da Steam: pastas, conta, conquistas em cache e jogos instalados.
use idioma::tr;
use serde_json::{Map, Value};
use std::fs;
use std::path::{Path, PathBuf};
use winreg::{enums::HKEY_CURRENT_USER, RegKey};

pub type R<T> = Result<T, String>;
pub struct Achievement { pub id: String, pub nome: String, pub desc: String, pub icone: String, pub done: bool, pub when: Option<u64> }
pub struct Installed { pub appid: u32, pub nome: String, pub dir: PathBuf }

pub fn root() -> R<PathBuf> {
    RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam").and_then(|k| k.get_value::<String, _>("SteamPath"))
        .map(|p| PathBuf::from(p.replace('/', "\\"))).map_err(|_| tr("Não achei a Steam neste computador.").into())
}
/// Conta logada agora (0 = ninguém).
pub fn active_user() -> u32 {
    RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam\\ActiveProcess").and_then(|k| k.get_value("ActiveUser")).unwrap_or(0)
}

fn quoted(line: &str) -> Vec<String> { line.split('"').skip(1).step_by(2).map(|s| s.replace("\\\\", "\\")).collect() }

pub fn installed(root: &Path) -> Vec<Installed> {
    let mut libs = vec![root.to_path_buf()];
    for l in fs::read_to_string(root.join("steamapps/libraryfolders.vdf")).unwrap_or_default().lines() {
        let q = quoted(l);
        if q.len() == 2 && q[0] == "path" && !libs.iter().any(|x| x.as_os_str().eq_ignore_ascii_case(&q[1])) { libs.push(q[1].clone().into()); }
    }
    let mut out = vec![];
    for lib in libs {
        for f in fs::read_dir(lib.join("steamapps")).into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            if !(name.starts_with("appmanifest_") && name.ends_with(".acf")) { continue; }
            let text = fs::read_to_string(f.path()).unwrap_or_default();
            let get = |k: &str| text.lines().map(quoted).find(|q| q.len() == 2 && q[0] == k).map(|q| q[1].clone());
            if let (Some(id), Some(nome), Some(dir)) = (get("appid").and_then(|i| i.parse().ok()), get("name"), get("installdir")) {
                out.push(Installed { appid: id, nome, dir: lib.join("steamapps/common").join(dir) });
            }
        }
    }
    out.sort_by_key(|a| a.nome.to_lowercase());
    out
}

pub fn schema_file(root: &Path, appid: u32) -> PathBuf { root.join(format!("appcache/stats/UserGameStatsSchema_{appid}.bin")) }
pub fn stats_file(root: &Path, account: u32, appid: u32) -> PathBuf { root.join(format!("appcache/stats/UserGameStats_{account}_{appid}.bin")) }
pub const CAPA: &[&str] = &["header.jpg", "library_header.jpg", "header_brazilian.jpg", "library_header_brazilian.jpg"];
pub const RETRATO: &[&str] = &["library_600x900.jpg", "library_capsule.jpg"];
pub const FUNDO: &[&str] = &["library_hero.jpg"];
pub const LOGO: &[&str] = &["logo.png", "logo_brazilian.png"];
/// Arte que a própria Steam já baixou, pelo primeiro nome que existir.
pub fn art(root: &Path, appid: u32, names: &[&str]) -> Option<PathBuf> {
    fn find(dir: &Path, names: &[&str], depth: u8) -> Option<PathBuf> {
        if let Some(f) = names.iter().map(|n| dir.join(n)).find(|f| f.exists()) { return Some(f); }
        if depth == 0 { return None; }
        fs::read_dir(dir).ok()?.flatten().filter(|d| d.path().is_dir()).find_map(|d| find(&d.path(), names, depth - 1))
    }
    find(&root.join(format!("appcache/librarycache/{appid}")), names, 1)
}

fn kv(b: &[u8], p: &mut usize) -> R<Value> {
    const E: &str = "cache da Steam em formato desconhecido";
    fn text(b: &[u8], p: &mut usize) -> R<String> {
        let e = b.get(*p..).and_then(|s| s.iter().position(|&c| c == 0)).ok_or(E)? + *p;
        let s = String::from_utf8_lossy(&b[*p..e]).into_owned(); *p = e + 1; Ok(s)
    }
    let num = |b: &[u8], p: &mut usize, n: usize| -> R<u64> {
        let mut a = [0; 8]; a[..n].copy_from_slice(b.get(*p..*p + n).ok_or(E)?); *p += n; Ok(u64::from_le_bytes(a))
    };
    let mut o = Map::new();
    while *p < b.len() {
        let t = b[*p]; *p += 1;
        if t == 8 { break; }
        let k = text(b, p)?;
        let v = match t { 0 => kv(b, p)?, 1 => text(b, p)?.into(), 2 | 3 | 4 | 6 => num(b, p, 4)?.into(), 7 | 10 => num(b, p, 8)?.into(), _ => return Err(E.into()) };
        o.insert(k, v);
    }
    Ok(Value::Object(o))
}

pub fn achievements(root: &Path, stats: &Path, appid: u32) -> R<Vec<Achievement>> {
    let schema = fs::read(schema_file(root, appid)).map_err(|_| tr("A Steam ainda não guardou as conquistas. Abra a página do jogo na biblioteca dela.").to_string())?;
    let schema = kv(&schema, &mut 0)?;
    // Sem arquivo de progresso = nenhuma conquista ainda.
    let cache = fs::read(stats).ok().map(|b| kv(&b, &mut 0)).transpose()?.unwrap_or(Value::Null);
    let mut out = vec![];
    for (g, v) in schema[appid.to_string()]["stats"].as_object().ok_or(tr("conquistas não encontradas no cache da Steam"))? {
        let Some(bits) = v["bits"].as_object() else { continue };
        let c = &cache["cache"][g];
        let data = c["data"].as_u64().unwrap_or(0);
        for (i, a) in bits {
            let done = data >> i.parse::<u32>().unwrap_or(63).min(63) & 1 == 1;
            let t = |k: &str| { let v = &a["display"][k]; (if idioma::ingles() { ["english", "brazilian", "portuguese"] } else { ["brazilian", "portuguese", "english"] }).iter().find_map(|l| v[*l].as_str()).or(v.as_str()).unwrap_or("").trim().to_string() };
            out.push(Achievement { id: a["name"].as_str().unwrap_or("").into(), nome: t("name"), desc: t("desc"), icone: a["display"]["icon"].as_str().unwrap_or("").into(), done,
                when: c["AchievementTimes"][i].as_u64().filter(|_| done).map(|t| t * 1000) });
        }
    }
    Ok(out)
}
