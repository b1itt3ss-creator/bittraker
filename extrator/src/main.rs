mod bruto;
/// A `eldenring` inteira só compila para o Windows; daqui vêm os mesmos parâmetros.
#[cfg(not(windows))]
extern crate eldenring_param as eldenring;
mod dados;
mod jogo;
mod mapa;
use jogo::*;
fn main() -> R<()> {
    let a: Vec<String> = std::env::args().collect();
    let (pasta, saida) = (a.get(1).ok_or("uso: extrator <pasta Game> <saída> [tudo|mapa|dados|bruto|arquivo] [idioma]")?, std::path::PathBuf::from(a.get(2).ok_or("falta a saída")?));
    let so = a.get(3).map(String::as_str);
    std::fs::create_dir_all(&saida)?;
    let t = std::time::Instant::now();
    let j = Jogo::abrir(pasta.as_ref(), &std::env::temp_dir().join(format!("tracker-extrator-{}", std::process::id())))?;
    if so == Some("bruto") { bruto::despejar(&j, &saida)?; println!("bruto {:?}", t.elapsed()); return Ok(()); }
    if so == Some("arquivo") { let n = a.get(4).ok_or("falta o caminho dentro do jogo")?; std::fs::write(saida.join(n.rsplit('/').next().unwrap_or(n)), j.ler(n)?)?; return Ok(()); }
    if so == Some("textos") { let i = a.get(4).map_or("porbr", |s| s); std::fs::write(saida.join(format!("{i}.json")), serde_json::json!(j.textos(i)?).to_string())?; return Ok(()); }
    if so != Some("mapa") { let ic = dados::gerar(&j, a.get(4).map_or("porbr", |s| s), &saida)?; println!("ícones {} de {}", mapa::icones(&j, &ic, &saida)?, ic.len()); println!("dados {:?}", t.elapsed()); }
    if so != Some("dados") { mapa::extrair(&j, &saida)?; println!("mapa {:?}", t.elapsed()); }
    Ok(())
}
