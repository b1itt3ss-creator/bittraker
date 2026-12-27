//! O diário do jogo: missões, contatos, códice e pontos do mapa. Cada entrada tem um caminho, e o save guarda só o hash dele.
use crate::{Loja, V, u32le};
use std::collections::HashMap;
use std::sync::Arc;

/// Murmur3 de 32 bits, com a semente que o diário usa.
pub fn hash(caminho: &str) -> u32 {
    let b = caminho.as_bytes();
    let gira = |k: u32| k.wrapping_mul(0xcc9e2d51).rotate_left(15).wrapping_mul(0x1b873593);
    let mut h = 0x5eedba5eu32;
    let mut c = b.chunks_exact(4);
    for k in &mut c { h = (h ^ gira(u32::from_le_bytes(k.try_into().unwrap()))).rotate_left(13).wrapping_mul(5).wrapping_add(0xe6546b64); }
    let r = c.remainder();
    if !r.is_empty() { h ^= gira(r.iter().enumerate().fold(0, |k, (i, x)| k | (*x as u32) << (8 * i))); }
    h ^= b.len() as u32;
    h = (h ^ h >> 16).wrapping_mul(0x85ebca6b);
    h = (h ^ h >> 13).wrapping_mul(0xc2b2ae35);
    h ^ h >> 16
}
pub struct Entrada { pub caminho: Arc<str>, pub classe: Arc<str>, /** Os campos, sem as entradas de dentro. */ pub v: V, pub dentro: Vec<usize>, pub pai: usize }
pub struct Diario { pub e: Vec<Entrada>, pub por_hash: HashMap<u32, usize> }
impl Diario {
    pub fn ler(l: &Loja) -> Result<Diario, String> {
        let mut d = Diario { e: vec![], por_hash: HashMap::new() };
        for j in ["base", "ep1"] {
            let c = format!("{j}\\journal\\cooked_journal.journal");
            if !l.tem(&c) { continue; }
            let r = l.recurso(&c)?;
            d.junta(&r, r.obj(0).g("entry"), "", 0);
        }
        Ok(d)
    }
    fn junta(&mut self, r: &crate::Recurso, v: &V, pai: &str, dono: usize) -> usize {
        let V::Obj(classe, mut c) = r.segue(v) else { return 0 };
        let dentro = c.iter().position(|x| &*x.0 == "entries").map(|i| c.remove(i).1);
        for x in &mut c { if &*x.0 == "mappinData" || &*x.0 == "path" || matches!(x.1, V::Ref(_)) { x.1 = fundo(r, &x.1, 3); } }
        let v = V::Obj(classe.clone(), c);
        let id = v.g("id").s();
        let caminho = if id.is_empty() || pai.is_empty() { id.to_string() } else { format!("{pai}/{id}") };
        let eu = self.e.len();
        if !caminho.is_empty() { self.por_hash.insert(hash(&caminho), eu); }
        self.e.push(Entrada { caminho: caminho.as_str().into(), classe, v, dentro: vec![], pai: dono });
        for x in dentro.as_ref().map_or(&[][..], |d| d.l()) { let f = self.junta(r, x, &caminho, eu); self.e[eu].dentro.push(f); }
        eu
    }
    pub fn achar(&self, caminho: &str) -> Option<&Entrada> { self.por_hash.get(&hash(caminho)).map(|i| &self.e[*i]) }
}
fn fundo(r: &crate::Recurso, v: &V, n: usize) -> V {
    match v { V::Ref(_) if n > 0 => fundo(r, &r.segue(v), n - 1), V::Obj(c, l) => V::Obj(c.clone(), l.iter().map(|(k, x)| (k.clone(), fundo(r, x, n))).collect()), _ => v.clone() }
}
/// Estado de cada entrada no save: 1 inativa, 2 ativa, 3 concluída, 4 fracassada.
pub fn estados(no: &[u8]) -> HashMap<u32, u8> {
    let n = u32le(no, 4) as usize;
    (0..n).map(|i| 8 + i * 15).filter(|p| p + 15 <= no.len()).map(|p| (u32le(no, p), no[p + 4])).collect()
}
