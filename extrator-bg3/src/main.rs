//! `extrator-bg3 <pasta do jogo> <saída> dados|mapa|tudo <idioma>`: grava o que o tracker mostra do Baldur's Gate 3.
//! `dados` grava mundo.json e os ícones; `mapa`, os azulejos e a lista de andares.
mod extras;
mod itens;
mod jogo;
mod mapa;
mod mundo;
mod niveis;
use serde_json::json;
use std::path::Path;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 5 { eprintln!("uso: extrator-bg3 <pasta do jogo> <saída> dados|mapa|tudo <idioma>"); std::process::exit(2); }
    if let Err(e) = roda(Path::new(&a[1]), Path::new(&a[2]), &a[3], &a[4]) { eprintln!("{e}"); std::process::exit(1); }
}
fn roda(jogo: &Path, saida: &Path, parte: &str, idioma: &str) -> Result<(), String> {
    let (t, data) = (std::time::Instant::now(), jogo.join("Data"));
    std::fs::create_dir_all(saida).map_err(|e| e.to_string())?;
    idioma::usa(idioma == "English");
    let j = jogo::Jogo::abrir(&data, idioma)?;
    // Para conferir traduções: todos os textos do jogo, pelo código de cada um.
    if parte == "textos" { return std::fs::write(saida.join(format!("{idioma}.json")), json!(j.textos).to_string()).map_err(|e| e.to_string()); }
    let (c, i, texto) = mundo::montar(&j)?;
    if parte != "mapa" {
        std::fs::write(saida.join("mundo.json"), texto).map_err(|e| e.to_string())?;
        println!("{:?} regiões {}, ícones {}, sem imagem {}", t.elapsed(), c.len(), i.len(), mapa::icones(&j, &i, saida)?);
    }
    if parte != "dados" {
        let a = mapa::gravar(&j, &data, &c, saida)?;
        let v: Vec<_> = a.iter().map(|m| m.iter().map(|(f, l)| (f.to_string(), json!(l))).collect::<serde_json::Map<_, _>>()).collect();
        std::fs::write(saida.join("andares.json"), json!(v).to_string()).map_err(|e| e.to_string())?;
        println!("{:?} mapa pronto", t.elapsed());
    }
    Ok(())
}
