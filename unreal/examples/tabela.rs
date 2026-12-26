// tabela <pasta do projeto> <nome /Game/...> [linhas]
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let p = std::path::Path::new(&a[1]);
    let j = unreal::pacote::Jogo::abrir(p, &p.join("Binaries/Win64/AbioticFactor-Win64-Shipping.exe")).unwrap();
    for n in a[2].split(',') {
        if a.get(3).is_some_and(|x| x == "objetos") {
            let k = j.pacote(n).unwrap();
            for (i, o) in k.objetos.iter().enumerate() { let v = j.valores(&k, i).map(|v| serde_json::json!(v.0).to_string()).unwrap_or_else(|e| format!("ERRO {e}")); println!("{i} {} [{}] {}", o.nome, j.nome(&k, &o.classe), v); }
            continue;
        }
        match j.tabela(n) { Ok(l) => { println!("== {n} {}", l.len()); for (k, v) in l.iter().take(a.get(3).map_or(2, |x| x.parse().unwrap())) { println!("{k}: {}", v.to_string().replace('\u{1f}', "|")); } } Err(e) => println!("== {n} ERRO {e}") }
    }
}
