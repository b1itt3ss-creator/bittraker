//! `extrator-abf <pasta do jogo> <saída> dados|mapa|tudo <idioma>`: grava o que o Bittraker mostra do Abiotic Factor.
//! `dados` grava mundo.json e os ícones; `mapa`, os azulejos e a lista de andares.
mod cena;
mod dados;
mod desenho;
mod mapa;
use serde_json::json;
use std::path::Path;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 5 { eprintln!("uso: extrator-abf <pasta do jogo> <saída> dados|mapa|tudo <idioma>"); std::process::exit(2); }
    if let Err(e) = roda(Path::new(&a[1]), Path::new(&a[2]), &a[3], &a[4]) { eprintln!("{e}"); std::process::exit(1); }
}
fn roda(jogo: &Path, saida: &Path, parte: &str, idioma: &str) -> Result<(), String> {
    let t = std::time::Instant::now();
    std::fs::create_dir_all(saida).map_err(|e| e.to_string())?;
    idioma::usa(idioma == "en");
    let exe = jogo.join("Binaries/Win64/AbioticFactor-Win64-Shipping.exe");
    let j = unreal::pacote::Jogo::abrir(jogo, &exe)?;
    let mut f = mapa::gravar(jogo, &exe, &mapa::folhas(&j)?, saida, parte != "dados")?;
    if parte != "dados" {
        let v: Vec<_> = f.iter().map(|f| f.tem.iter().map(|(a, l)| (a.to_string(), json!(l))).collect::<serde_json::Map<_, _>>()).collect();
        std::fs::write(saida.join("andares.json"), json!(v).to_string()).map_err(|e| e.to_string())?;
        println!("{:.0?} mapa pronto", t.elapsed());
    }
    if parte != "mapa" {
        let (texto, i) = dados::montar(&j, jogo, &mut f, idioma)?;
        std::fs::write(saida.join("mundo.json"), texto).map_err(|e| e.to_string())?;
        println!("{:.0?} ícones {}, sem imagem {}", t.elapsed(), i.len(), dados::icones(&j, &i, saida)?);
    }
    Ok(())
}
