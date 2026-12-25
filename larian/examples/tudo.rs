//! `tudo <pak> <filtro> <pasta>`: tira todos os arquivos com o filtro no nome, sem as pastas.
use larian::*;
fn main() { let a: Vec<String> = std::env::args().collect(); let k = Pak::abrir(a[1].as_ref()).unwrap(); std::fs::create_dir_all(&a[3]).unwrap(); let mut n = 0;
    for f in k.nomes().filter(|n| a[2].split('+').all(|f| n.contains(f))) { std::fs::write(format!("{}/{}", a[3], f.rsplit('/').next().unwrap()), k.ler(f).unwrap()).unwrap(); n += 1; } println!("{n}"); }
