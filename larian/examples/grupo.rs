//! `grupo <lsv>`: modelo e ficha de cada item que o grupo carrega.
use larian::*;
use std::collections::*;
fn main() { let a: Vec<String> = std::env::args().collect(); let b = Pak::abrir(a[1].as_ref()).unwrap().ler("Globals.lsf").unwrap(); let l = Lsf::ler(&b).unwrap(); let v = l.raiz("NewAge").unwrap(); let v = v.v("NewAge").unwrap(); let e = ecs::Entidades::ler(v.b).unwrap();
    let fab = l.raizes().find(|r| r.nome() == "Items").and_then(|r| r.filho("ItemFactory")).unwrap();
    let cr: Vec<_> = fab.filho("Creators").unwrap().filhos().collect(); let it: Vec<_> = fab.filho("Items").unwrap().filhos().collect();
    let dono: HashMap<_, _> = e.de("inventory.v1.IsOwned").filter_map(|(g, d)| Some((g, d.entidade(0)?))).collect();
    let dentro: HashMap<_, _> = e.de("inventory.v0.Member").filter_map(|(g, d)| Some((g, d.aponta(0)?.entidade(0)?))).collect();
    let grupo: HashSet<_> = e.de("party.v0.Member").map(|x| x.0).collect();
    let por: HashMap<String, _> = dentro.keys().map(|g| (lsf::guid(g), *g)).collect();
    let nome: HashMap<String, String> = cr.iter().map(|c| (c.s("Entity").unwrap_or_default(), c.s("TemplateID").unwrap_or_default())).collect();
    for (c, i) in cr.iter().zip(&it) { let ent = c.s("Entity").unwrap(); let Some(g) = por.get(&ent) else { continue }; let mut x = *g; let mut meu = false; for _ in 0..12 { let Some(d) = dentro.get(&x).and_then(|i| dono.get(i)) else { break }; x = *d; meu |= grupo.contains(&x); }
        println!("{} | {} | {} | {} | fim {}", if meu { "G" } else { "-" }, c.s("TemplateID").unwrap_or_default(), i.s("CurrentTemplate").unwrap_or_default(), i.s("Stats").unwrap_or_default(), nome.get(&lsf::guid(&x)).cloned().unwrap_or_else(|| lsf::guid(&x))); } }
