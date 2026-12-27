//! `extrator-cp <pasta do jogo> <saída> dados|mapa|tudo <idioma>`: grava o que o Bittraker mostra do Cyberpunk 2077.
//! `dados` grava mundo.json e as figuras; `mapa`, os azulejos.
mod cena;
mod dados;
mod desenho;
mod icones;
mod ordem;
mod iconicas;
mod saque;
mod textos;
use std::path::Path;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 5 { eprintln!("uso: extrator-cp <pasta do jogo> <saída> dados|mapa|tudo <idioma>"); std::process::exit(2); }
    if let Err(e) = roda(Path::new(&a[1]), Path::new(&a[2]), &a[3], &a[4]) { eprintln!("{e}"); std::process::exit(1); }
}
fn roda(jogo: &Path, saida: &Path, parte: &str, idioma: &str) -> Result<(), String> {
    let t = std::time::Instant::now();
    std::fs::create_dir_all(saida).map_err(|e| e.to_string())?;
    idioma::usa(idioma == "en");
    if parte == "textos" { let l = red::Loja::abrir(jogo, |n| !n.contains("voice"))?; return std::fs::write(saida.join("textos.json"), json(textos::Textos::ler(&l, idioma)?.tudo())).map_err(|e| e.to_string()); }
    let l = red::Loja::abrir(jogo, |n| !n.contains("voice") && !n.contains("video") && !n.starts_with("audio"))?;
    if parte != "dados" { desenho::gravar(&l, saida)?; println!("{:.1?} mapa pronto", t.elapsed()); }
    if parte != "mapa" { dados::montar(&l, jogo, idioma, saida)?; println!("{:.1?} dados prontos", t.elapsed()); }
    Ok(())
}
fn json(t: std::collections::HashMap<u64, String>) -> String { serde_json::to_string(&t).unwrap() }
