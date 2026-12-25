//! `cobertura <pasta Data> <lsv> <nível>`: de que pasta do jogo vem cada objeto do save.
use larian::*; use std::collections::*;
fn main() { let a: Vec<String> = std::env::args().collect(); let d = std::path::Path::new(&a[1]); let paks: Vec<Pak> = ["Gustav.pak", "GustavX.pak", "Shared.pak"].iter().filter_map(|n| Pak::abrir(&d.join(n))).collect();
    let mut de: HashMap<String, Vec<String>> = HashMap::new(); let mut pais: HashMap<String, String> = HashMap::new();
    for p in &paks { let n: Vec<String> = p.nomes().filter(|n| n.starts_with("Mods/") && n.ends_with(".lsf") && (n.contains("/Items/") || n.contains("/Characters/"))).map(String::from).collect();
        for n in n { let Some(l) = p.ler(&n).and_then(|b| Lsf::ler(&b)) else { println!("falhou {n}"); continue }; for g in l.todos().filter(|x| x.nome() == "GameObjects") { if let Some(k) = g.s("MapKey") { if let Some(t) = g.s("TemplateName") { pais.insert(k.clone(), t); } de.entry(k).or_default().push(n.replace("/_merged.lsf", "").replace("Mods/", "")); } } } }
    println!("objetos {}", de.len());
    let l = Lsf::ler(&Pak::abrir(a[2].as_ref()).unwrap().ler(&format!("LevelCache/{}.lsf", a[3])).unwrap()).unwrap();
    for (r, f) in [("Items", "ItemFactory"), ("Characters", "CharacterFactory")] { let Some(fab) = l.raizes().find(|x| x.nome() == r).and_then(|x| x.filho(f)) else { println!("sem {r}"); continue }; let mut q: BTreeMap<String, usize> = BTreeMap::new(); let mut vistos = HashSet::new();
        for c in fab.filho("Creators").unwrap().filhos() { let t = c.s("TemplateID").unwrap(); let tt = c.s("TemplateType").unwrap(); vistos.insert(t.clone()); *q.entry(format!("tipo {tt} {}", de.get(&t).map_or("?".into(), |v| v[0].clone()))).or_default() += 1; }
        let mut q: Vec<_> = q.into_iter().collect(); q.sort_by_key(|x| std::cmp::Reverse(x.1)); println!("== {r}"); for x in q.iter().take(14) { println!("{} {}", x.1, x.0); }
        let falta = de.iter().filter(|(k, v)| v.iter().any(|v| v.contains(&format!("/Levels/{}/{r}", a[3]))) && !vistos.contains(*k)).count(); let tem = de.iter().filter(|(k, v)| v.iter().any(|v| v.contains(&format!("/Levels/{}/{r}", a[3]))) && vistos.contains(*k)).count(); println!("do nível: no save {tem}, ausentes {falta}"); } }
