//! O `sav.dat`: blocos LZ4 e, no fim, uma árvore de nós com nome.
use crate::{cr2w::texto, u32le};

/// Um pedaço do save, com o lugar dele nos dados abertos.
pub struct No { pub nome: String, pub inicio: usize, pub tamanho: usize }
pub struct Save { pub dados: Vec<u8>, pub nos: Vec<No> }
impl Save {
    pub fn ler(b: &[u8]) -> Option<Save> {
        if b.get(..4)? != b"VASC" && b.get(..4)? != b"CSAV" { return None; }
        let fim = b.len();
        if b.get(fim - 4..)? != b"ENOD" && b.get(fim - 4..)? != b"DONE" { return None; }
        let mut p = u32le(b, fim - 8) as usize;
        if b.get(p..p + 4)? != b"EDON" && b.get(p..p + 4)? != b"NODE" { return None; }
        p += 4;
        let n = conta(b, &mut p)?;
        let mut nos = Vec::with_capacity(n);
        for _ in 0..n { let nome = texto(b, &mut p); nos.push(No { nome, inicio: u32le(b, p + 8) as usize, tamanho: u32le(b, p + 12) as usize }); p += 16; }
        let t = b.iter().take(4096).copied().collect::<Vec<_>>().windows(4).position(|w| w == b"FZLC" || w == b"CLZF")?;
        let q = u32le(b, t + 4) as usize;
        let ini = u32le(b, t + 8) as usize;
        // Os lugares dos nós contam a partir do começo do arquivo, como se ele não fosse comprimido.
        let mut dados = b.get(..ini)?.to_vec();
        for i in 0..q {
            let e = t + 8 + i * 12;
            let (o, z, d) = (u32le(b, e) as usize, u32le(b, e + 4) as usize, u32le(b, e + 8) as usize);
            let c = b.get(o..o + z)?;
            if c.get(..4)? == b"4ZLX" || c.get(..4)? == b"XLZ4" { lz4(&c[8..], &mut dados, d)?; } else { dados.extend_from_slice(c); }
        }
        nos.retain(|n| n.inicio + n.tamanho <= dados.len());
        Some(Save { dados, nos })
    }
    pub fn no(&self, nome: &str) -> Option<&[u8]> { self.nos.iter().find(|n| n.nome == nome).map(|n| &self.dados[n.inicio..n.inicio + n.tamanho]) }
}
/// Contagem em até cinco bytes.
pub fn conta(b: &[u8], p: &mut usize) -> Option<usize> {
    let c = *b.get(*p)?; *p += 1;
    let (mut n, mut k, mut mais) = ((c & 0x3f) as usize, 6, c & 0x40 != 0);
    while mais { let d = *b.get(*p)?; *p += 1; n |= ((d & 0x7f) as usize) << k; k += 7; mais = d & 0x80 != 0 && k < 32; }
    Some(n)
}
fn lz4(b: &[u8], s: &mut Vec<u8>, tamanho: usize) -> Option<()> {
    let (base, mut p) = (s.len(), 0);
    let longo = |p: &mut usize, n: usize| -> Option<usize> { let mut n = n; if n == 15 { loop { let c = *b.get(*p)?; *p += 1; n += c as usize; if c != 255 { break; } } } Some(n) };
    while p < b.len() {
        let t = b[p] as usize; p += 1;
        let n = longo(&mut p, t >> 4)?;
        s.extend_from_slice(b.get(p..p + n)?); p += n;
        if p >= b.len() { break; }
        let o = b[p] as usize | (*b.get(p + 1)? as usize) << 8; p += 2;
        let m = longo(&mut p, t & 15)? + 4;
        if o == 0 || o > s.len() - base { return None; }
        for i in s.len() - o..s.len() - o + m { s.push(s[i]); }
    }
    (s.len() - base == tamanho).then_some(())
}
