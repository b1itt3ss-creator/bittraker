//! Atualização do próprio programa: procura a última versão no GitHub, baixa em segundo plano e troca os arquivos na próxima abertura
//! (ou na hora, se a pessoa pedir). Os jogos têm versão própria e se atualizam à parte, em `modulos.rs`.
use idioma::{tf, tr};
use crate::modulos::{REPO, VERSAO};
use crate::sistema::{MARCA, NADA, PROGRAMA, PROGRAMAS, SUFIXO, ferramenta};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{fs, io};

pub fn numeros(v: &str) -> Option<[u32; 3]> { let mut p = v.trim().split('.').map(|n| n.parse().ok()); let n = [p.next()??, p.next()??, p.next()??]; p.next().is_none().then_some(n) }
fn mais_nova(v: &str) -> bool { numeros(v) > numeros(VERSAO) }
fn pasta(base: &Path) -> PathBuf { base.join("dados").join("atualizacao") }
fn versao_de(dir: &Path) -> Option<String> { fs::read_to_string(dir.join("versao.txt")).ok().map(|v| v.trim().to_string()) }
/// A versão que já foi baixada e espera a troca.
pub fn pronta(base: &Path) -> Option<String> { versao_de(&pasta(base).join("pronta")).filter(|v| mais_nova(v)) }

/// A última versão publicada, se for mais nova que esta. O endereço `releases/latest` redireciona para a etiqueta dela; se o repositório mudou de nome, há um redirecionamento a mais, por isso vale o endereço final.
/// No Linux as versões saem à parte e a `latest` é sempre a do Windows: quem diz a última é o `versao-linux.txt` do lançamento `jogos`.
pub fn procurar() -> Result<Option<String>, String> {
    if !SUFIXO.is_empty() {
        let s = ferramenta("curl").args(["-fsSL", "--connect-timeout", "15", "--max-time", "30"]).arg(format!("{REPO}/releases/download/jogos/versao{SUFIXO}.txt")).output().map_err(|e| e.to_string())?;
        if !s.status.success() { return Err(tr("Não consegui falar com o GitHub.").into()); }
        return Ok(Some(String::from_utf8_lossy(&s.stdout).trim().to_string()).filter(|v| mais_nova(v)));
    }
    let s = ferramenta("curl").args(["-fsSL", "--connect-timeout", "15", "--max-time", "30", "-o", NADA, "-w", "%{url_effective}"]).arg(format!("{REPO}/releases/latest")).output().map_err(|e| e.to_string())?;
    if !s.status.success() { return Err(tr("Não consegui falar com o GitHub.").into()); }
    Ok(String::from_utf8_lossy(&s.stdout).rsplit_once("/releases/tag/v").map(|(_, v)| v.trim().to_string()).filter(|v| mais_nova(v)))
}
/// Baixa e confere. Só fica em `pronta` o que veio inteiro e é da versão anunciada.
pub fn baixar(base: &Path, versao: &str) -> Result<(), String> {
    let d = pasta(base);
    let (zip, abrindo) = (d.join("Bittraker.zip"), d.join("abrindo"));
    let faz = || -> Result<(), String> {
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&abrindo).map_err(|e| e.to_string())?;
        let s = ferramenta("curl").args(["-fsSL", "--retry", "2", "--connect-timeout", "15", "--speed-limit", "1000", "--speed-time", "30", "-o"]).arg(&zip).arg(format!("{REPO}/releases/download/v{versao}{SUFIXO}/Bittraker{SUFIXO}.zip")).status().map_err(|e| e.to_string())?;
        if !s.success() { return Err(tr("Não consegui baixar a versão nova.").into()); }
        let s = ferramenta("tar").arg("-xf").arg(&zip).arg("-C").arg(&abrindo).status().map_err(|e| e.to_string())?;
        let novo = abrindo.join("Bittraker");
        let inteiro = |f: &str| fs::read(novo.join(f)).is_ok_and(|b| b.starts_with(if f.ends_with(".dll") || f.ends_with(".exe") { b"MZ" } else { MARCA }));
        if !s.success() || !PROGRAMAS.iter().all(|f| inteiro(f)) || versao_de(&novo).as_deref() != Some(versao) { return Err(tr("A versão nova veio com defeito.").into()); }
        fs::rename(novo, d.join("pronta")).map_err(|e| e.to_string())
    };
    let r = faz();
    let _ = fs::remove_file(&zip);
    let _ = fs::remove_dir_all(&abrindo);
    if r.is_err() { let _ = fs::remove_dir_all(&d); }
    r
}
/// Põe a versão baixada no lugar e abre o programa novo. Um arquivo em uso pode ser renomeado, então o antigo só sai da frente.
/// Se algo falhar no meio, tudo volta ao que era. `true`: este programa deve fechar.
pub fn trocar(base: &Path) -> Result<bool, String> {
    if pronta(base).is_none() { return Ok(false); }
    let (nova, eu) = (pasta(base).join("pronta"), std::env::current_exe().map_err(|e| e.to_string())?);
    let velho = |f: &Path| { let mut n = f.as_os_str().to_owned(); n.push(".velho"); PathBuf::from(n) };
    let mut feitos: Vec<(PathBuf, bool)> = vec![];
    let mut faz = || -> io::Result<()> {
        for a in fs::read_dir(&nova)? {
            let a = a?;
            let alvo = if a.file_name() == PROGRAMA { eu.clone() } else { base.join(a.file_name()) };
            let havia = alvo.exists();
            if havia { let _ = fs::remove_file(velho(&alvo)); fs::rename(&alvo, velho(&alvo))?; }
            feitos.push((alvo.clone(), havia));
            fs::copy(a.path(), &alvo)?;
        }
        Command::new(&eu).args(["--atualizado", "--espera", &std::process::id().to_string()]).current_dir(base).spawn().map(|_| ())
    };
    let r = faz();
    if let Err(e) = r {
        for (alvo, havia) in feitos { let _ = fs::remove_file(&alvo); if havia { let _ = fs::rename(velho(&alvo), &alvo); } }
        return Err(tf!("Não consegui atualizar: {}", e));
    }
    Ok(true)
}
/// Aberto pela troca: espera o programa antigo fechar.
pub fn esperar() {
    let a: Vec<String> = std::env::args().collect();
    if let Some(pid) = a.iter().position(|x| x == "--espera").and_then(|i| a.get(i + 1)?.parse().ok()) {
        crate::sistema::espera_fechar(pid);
    }
}
/// Apaga o que sobrou do programa antigo e de um download pela metade. Só com a certeza de que não há outro Bittraker aberto.
pub fn arrumar(base: &Path) {
    if pronta(base).is_none() { let _ = fs::remove_dir_all(pasta(base)); }
    for f in fs::read_dir(base).into_iter().flatten().flatten() { if f.path().extension().is_some_and(|e| e == "velho") && f.path().is_file() { let _ = fs::remove_file(f.path()); } }
}
pub fn acabou_de_atualizar() -> bool { std::env::args().any(|a| a == "--atualizado") }

#[cfg(test)]
mod testes {
    #[test]
    fn compara_versoes() {
        assert!(super::numeros("0.10.0") > super::numeros("0.9.9"));
        assert!(!super::mais_nova(super::VERSAO) && !super::mais_nova("") && !super::mais_nova("1.0") && !super::mais_nova("0.0.9") && !super::mais_nova("9.0.0-beta"));
        assert!(super::mais_nova("99.0.0"));
    }
}
