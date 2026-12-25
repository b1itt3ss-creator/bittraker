//! `novo <lsv> <arquivo> <saida>`: tira o bloco NewAge.
use larian::*;
fn main() { let a: Vec<String> = std::env::args().collect(); let l = Lsf::ler(&Pak::abrir(a[1].as_ref()).unwrap().ler(&a[2]).unwrap()).unwrap(); let n = l.raiz("NewAge").unwrap(); std::fs::write(&a[3], n.v("NewAge").unwrap().b).unwrap(); }
