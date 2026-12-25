//! Exploração: `ls lista <pak> [filtro]`, `ls tira <pak> <nome> <arquivo>`, `ls ver <pak|-> <nome|arquivo> [nível]`.
use larian::*;
fn mostra(n: No, k: usize, max: usize, o: &mut String) {
    let a: Vec<_> = n.atributos().map(|(x, v)| format!("{x}={}", v.texto())).collect();
    o.push_str(&format!("{}{} {}\n", "  ".repeat(k), n.nome(), a.join(" | ")));
    if k < max { for f in n.filhos() { mostra(f, k + 1, max, o); } } else { let q = n.filhos().count(); if q > 0 { o.push_str(&format!("{}+{q} filhos\n", "  ".repeat(k + 1))); } }
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a[1].as_str() {
        "lista" => for p in a[2].split(';') { let k = Pak::abrir(p.as_ref()).expect("pak"); for n in k.nomes().filter(|n| a.get(3).is_none_or(|f| f.split('+').all(|f| n.to_lowercase().contains(&f.to_lowercase())))) { println!("{:>10} {n}", k.tamanho(n).unwrap()); } },
        "tira" => std::fs::write(&a[4], Pak::abrir(a[2].as_ref()).expect("pak").ler(&a[3]).expect("arquivo")).unwrap(),
        "ver" => { let b = if a[2] == "-" { std::fs::read(&a[3]).unwrap() } else { Pak::abrir(a[2].as_ref()).expect("pak").ler(&a[3]).expect("arquivo") };
            let l = Lsf::ler(&b).expect("lsf"); let mut o = String::new(); let m = a.get(4).and_then(|x| x.parse().ok()).unwrap_or(99); for r in l.raizes() { mostra(r, 0, m, &mut o); } print!("{o}"); }
        _ => {}
    }
}
