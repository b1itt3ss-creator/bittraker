//! `mochila <lsv> [arquivo]`: o que o grupo e o baú do acampamento carregam.
use larian::*;
use std::collections::*;
fn main() { let a: Vec<String> = std::env::args().collect(); let t = std::time::Instant::now(); let p = Pak::abrir(a[1].as_ref()).unwrap(); let arq = a.get(2).map_or("Globals.lsf", |x| x);
    let b = p.ler(arq).unwrap(); eprintln!("{:?} {}", t.elapsed(), b.len()); let l = Lsf::ler(&b).unwrap(); eprintln!("{:?}", t.elapsed()); let n = l.raiz("NewAge").unwrap(); let v = n.v("NewAge").unwrap(); let e = ecs::Entidades::ler(v.b).unwrap(); eprintln!("{:?}", t.elapsed());
    let fab = l.raizes().find(|r| r.nome() == "Items").and_then(|r| r.filho("ItemFactory")).unwrap();
    let cr: Vec<_> = fab.filho("Creators").unwrap().filhos().collect(); let it: Vec<_> = fab.filho("Items").unwrap().filhos().collect(); println!("creators {} itens {}", cr.len(), it.len());
    let item: HashMap<String, usize> = cr.iter().enumerate().map(|(i, c)| (c.s("Entity").unwrap(), i)).collect();
    let dono: HashMap<_, _> = e.de("inventory.v1.IsOwned").filter_map(|(g, d)| Some((g, d.entidade(0)?))).collect();
    let dentro: HashMap<_, _> = e.de("inventory.v0.Member").filter_map(|(g, d)| { let m = d.aponta(0)?; Some((g, m.entidade(0)?)) }).collect();
    let grupo: HashSet<_> = e.de("party.v0.Member").map(|x| x.0).collect(); println!("grupo {} dentro {} dono {}", grupo.len(), dentro.len(), dono.len());
    let mut q: BTreeMap<String, usize> = BTreeMap::new();
    for g in dentro.keys() { let mut x = *g; let mut fim = None; for _ in 0..12 { let Some(d) = dentro.get(&x).and_then(|i| dono.get(i)) else { break }; x = *d; fim = Some(x); }
        let f = fim.map(|f| if grupo.contains(&f) { "grupo".to_string() } else { item.get(&lsf::guid(&f)).map_or("?".into(), |i| format!("item {}", cr[*i].s("TemplateID").unwrap_or_default())) }).unwrap_or("nada".into());
        *q.entry(f.clone()).or_default() += 1;
        if a.len() > 3 && f == "grupo" { if let Some(i) = item.get(&lsf::guid(g)) { println!("{} {}", it[*i].s("Stats").unwrap_or_default(), cr[*i].atributos().map(|(k, v)| format!("{k}={}", v.texto())).collect::<Vec<_>>().join(" ")); } } }
    let mut q: Vec<_> = q.into_iter().collect(); q.sort_by_key(|x| std::cmp::Reverse(x.1)); for x in q.iter().take(12) { println!("{} {}", x.1, x.0); }
    eprintln!("{:?}", t.elapsed()); }
