//! `osi <lsv> <trecho do nome> [máximo]`: mostra os fatos da história.
use larian::*;
fn main() { let a: Vec<String> = std::env::args().collect(); let b = Pak::abrir(a[1].as_ref()).unwrap().ler("StorySave.bin").unwrap(); let t = std::time::Instant::now();
    let h = osiris::Historia::ler(&b, |n| a[2].split(',').any(|x| n.contains(x))).expect("história"); eprintln!("{:?}", t.elapsed());
    let mut n: Vec<_> = h.nomes().map(|x| (x.0.to_string(), x.1)).collect(); n.sort(); let m = a.get(3).map_or(20, |x| x.parse().unwrap());
    for (k, q) in n { println!("{k} ({q})"); for f in h.fatos(k.rsplit_once('/').unwrap().0).take(m) { println!("   {}", f.join(" | ")); } } }
