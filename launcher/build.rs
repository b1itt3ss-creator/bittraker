//! Põe o `bittraker.ico` dentro do executável. O arquivo de recursos (.res) é escrito aqui mesmo: dispensa o `rc.exe`.
use std::{env, fs, path::Path};

fn recurso(tipo: u16, nome: u16, dados: &[u8]) -> Vec<u8> {
    let mut v = Vec::new();
    v.extend((dados.len() as u32).to_le_bytes());
    v.extend(32u32.to_le_bytes());
    for x in [0xFFFF, tipo, 0xFFFF, nome] { v.extend(x.to_le_bytes()) }
    v.extend([0; 4]);
    v.extend(0x1030u16.to_le_bytes());
    v.extend(0x0416u16.to_le_bytes());
    v.extend([0; 8]);
    v.extend(dados);
    v.resize(v.len().next_multiple_of(4), 0);
    v
}
fn main() {
    println!("cargo:rerun-if-changed=../bittraker.ico");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") { return }
    let ico = fs::read("../bittraker.ico").expect("bittraker.ico");
    let quantos = u16::from_le_bytes([ico[4], ico[5]]) as usize;
    let (mut res, mut grupo) = (Vec::new(), ico[..6].to_vec());
    // O arquivo começa por um recurso vazio.
    res.extend([0, 0, 0, 0, 32, 0, 0, 0, 0xFF, 0xFF, 0, 0, 0xFF, 0xFF, 0, 0]);
    res.extend([0; 16]);
    for i in 0..quantos {
        let e = &ico[6 + i * 16..22 + i * 16];
        let n = |a: usize| u32::from_le_bytes(e[a..a + 4].try_into().unwrap()) as usize;
        grupo.extend(&e[..12]);
        grupo.extend((i as u16 + 1).to_le_bytes());
        res.extend(recurso(3, i as u16 + 1, &ico[n(12)..n(12) + n(8)]));
    }
    res.extend(recurso(14, 1, &grupo));
    let f = Path::new(&env::var("OUT_DIR").unwrap()).join("icone.res");
    fs::write(&f, res).unwrap();
    println!("cargo:rustc-link-arg-bins={}", f.display());
}
