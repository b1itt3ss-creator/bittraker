//! `ecs <lsv> <arquivo> <componente> [máximo]`: mostra os dados de um componente. Com `-` no lugar do componente, lista todos.
use larian::*;
fn main() { let a: Vec<String> = std::env::args().collect(); let l = Lsf::ler(&Pak::abrir(a[1].as_ref()).unwrap().ler(&a[2]).unwrap()).unwrap(); let n = l.raiz("NewAge").unwrap(); let v = n.v("NewAge").unwrap(); let e = ecs::Entidades::ler(v.b).expect("entidades");
    if a[3] == "-" { let mut n: Vec<_> = e.nomes().collect(); n.sort(); for x in n { println!("{} {} {}", x.0, x.1, x.2); } return; }
    for (g, d) in e.de(&a[3]).take(a.get(4).map_or(10, |x| x.parse().unwrap())) { print!("{}", lsf::guid(&g)); for c in d.bytes().chunks(4) { print!(" {}", c.iter().map(|b| format!("{b:02x}")).collect::<String>()); }
        print!("  =>"); for o in (0..d.bytes().len() / 8 * 8).step_by(8) { if let Some(g) = d.entidade(o) { print!(" {}", lsf::guid(&g)); } } println!(); } }
