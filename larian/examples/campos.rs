//! `campos <lsv> <arquivo> <n>`: atributos de alguns itens do save.
use larian::*;
fn main() { let a: Vec<String> = std::env::args().collect(); let l = Lsf::ler(&Pak::abrir(a[1].as_ref()).unwrap().ler(&a[2]).unwrap()).unwrap();
    let f = l.raizes().find(|r| r.nome() == "Items").and_then(|r| r.filho("ItemFactory")).unwrap(); let c: Vec<_> = f.filho("Creators").unwrap().filhos().collect(); let i: Vec<_> = f.filho("Items").unwrap().filhos().collect();
    for t in ["0", "1", "2", "3"] { for k in (0..c.len()).filter(|k| c[*k].s("TemplateType").as_deref() == Some(t)).take(a[3].parse().unwrap()) { for n in [&c[k], &i[k]] { println!("{t} {}", n.atributos().map(|(k, v)| format!("{k}={}", v.texto())).collect::<Vec<_>>().join(" ")); } } } }
