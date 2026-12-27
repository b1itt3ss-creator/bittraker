//! O que há em cada recipiente do mundo: a tabela que o jogo monta com as listas de itens.
use red::{Loja, save::conta, u64le};
use std::collections::HashMap;

pub struct Saque { pub itens: Vec<u64> }
pub fn ler(l: &Loja) -> Result<HashMap<u64, Saque>, String> {
    let r = l.recurso("base\\worlds\\03_night_city\\_compiled\\default\\03_night_city.loot")?;
    let (z, mut p) = (r.resto(1), 0);
    let f = || "a lista de recipientes do jogo mudou de formato".to_string();
    let n = conta(z, &mut p).ok_or_else(f)?;
    let mut q = p + n * 8;
    let mut o = HashMap::with_capacity(n);
    for i in 0..n {
        let k = conta(z, &mut q).ok_or_else(f)?;
        if q + k * 8 + 8 > z.len() { return Err(f()); }
        o.insert(u64le(z, p + i * 8), Saque { itens: (0..k).map(|j| u64le(z, q + j * 8)).collect() });
        q += k * 8 + 8;
    }
    Ok(o)
}
