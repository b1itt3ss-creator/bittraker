//! Os arquivos da janela em HTML.
use std::fs;
use std::path::Path;

/// Arquivos pedidos pela janela em http://tracker.localhost/: só a página e o que está em `dados/<jogo>/`.
pub fn servir(dados: &Path, caminho: &str) -> Option<(&'static str, Vec<u8>)> {
    let c = caminho.trim_start_matches('/');
    match c {
        "" => return Some(("text/html; charset=utf-8", idioma::pagina(include_str!("ui.html")).into_bytes())),
        "mundo.js" => return Some(("text/javascript; charset=utf-8", idioma::pagina(include_str!("mundo.js")).into_bytes())),
        "bg3.js" => return Some(("text/javascript; charset=utf-8", idioma::pagina(include_str!("bg3.js")).into_bytes())),
        "abf.js" => return Some(("text/javascript; charset=utf-8", idioma::pagina(include_str!("abf.js")).into_bytes())),
        "cp.js" => return Some(("text/javascript; charset=utf-8", idioma::pagina(include_str!("cp.js")).into_bytes())),
        "souls.js" => return Some(("text/javascript; charset=utf-8", idioma::pagina(include_str!("souls.js")).into_bytes())),
        "visual.js" => return Some(("text/javascript; charset=utf-8", idioma::pagina(include_str!("visual.js")).into_bytes())),
        "relato.js" => return Some(("text/javascript; charset=utf-8", idioma::pagina(include_str!("relato.js")).into_bytes())),
        "biblioteca.js" => return Some(("text/javascript; charset=utf-8", idioma::pagina(include_str!("biblioteca.js")).into_bytes())),
        "cores.js" => return Some(("text/javascript; charset=utf-8", idioma::pagina(include_str!("cores.js")).into_bytes())),
        "visual.css" => return Some(("text/css; charset=utf-8", include_bytes!("visual.css").to_vec())),
        "mundo.css" => return Some(("text/css; charset=utf-8", include_bytes!("mundo.css").to_vec())),
        _ => {}
    }
    if !c.chars().all(|x| x.is_ascii_alphanumeric() || "/_-.".contains(x)) || c.contains("..") { return None; }
    let tipo = match c.rsplit('.').next()? { "jpg" => "image/jpeg", "png" => "image/png", "json" => "application/json", _ => return None };
    // Só pastas de jogo: `dados/webview` e os arquivos soltos ficam de fora.
    let (jogo, resto) = c.split_once('/')?;
    if !dados.join(jogo).join("versao.txt").exists() { return None; }
    Some((tipo, fs::read(dados.join(jogo).join(resto)).ok()?))
}

/// Todo arquivo que a página pede tem que sair daqui: sem um deles, o jogo dele fica sem mapa.
#[test]
fn entrega_o_que_a_pagina_pede() {
    let p = String::from_utf8(servir(Path::new("nada"), "/").unwrap().1).unwrap();
    let pedidos: Vec<&str> = ["src=\"", "href=\""].iter().flat_map(|m| p.split(m).skip(1).filter_map(|x| x.split_once('"').map(|x| x.0))).filter(|x| x.ends_with(".js") || x.ends_with(".css")).collect();
    assert!(["abf.js", "cp.js", "souls.js"].iter().all(|j| pedidos.iter().any(|x| x.ends_with(j))), "{pedidos:?}");
    for x in pedidos { assert!(servir(Path::new("nada"), x).is_some(), "{x}"); }
}
