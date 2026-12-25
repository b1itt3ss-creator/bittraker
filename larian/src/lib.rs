//! Formatos dos arquivos do Baldur's Gate 3, só leitura.
pub mod ecs;
pub mod loca;
pub mod lsf;
pub mod osiris;
pub mod pak;
pub mod vt;
pub use lsf::{Lsf, No, Valor};
pub use pak::Pak;

pub(crate) fn u16_(b: &[u8], o: usize) -> Option<u16> { Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?)) }
pub(crate) fn u32_(b: &[u8], o: usize) -> Option<u32> { Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?)) }
pub(crate) fn u64_(b: &[u8], o: usize) -> Option<u64> { Some(u64::from_le_bytes(b.get(o..o + 8)?.try_into().ok()?)) }

/// `metodo`: 0 sem compressão, 1 zlib, 2 lz4, 3 zstd. `quadros`: lz4 em quadros, e não num bloco só.
pub(crate) fn abre(b: &[u8], tamanho: usize, metodo: u8, quadros: bool) -> Option<Vec<u8>> {
    use std::io::Read;
    // Um arquivo estragado não pode pedir memória à vontade.
    if tamanho > 2_000_000_000 { return None; }
    let mut v = Vec::new();
    match metodo {
        0 => return Some(b.to_vec()),
        1 => { flate2::read::ZlibDecoder::new(b).take(tamanho as u64).read_to_end(&mut v).ok()?; }
        2 if quadros => lz4_quadros(b, tamanho, &mut v)?,
        2 => lz4(b, tamanho, &mut v)?,
        3 => { zstd::stream::read::Decoder::new(b).ok()?.take(tamanho as u64).read_to_end(&mut v).ok()?; }
        _ => return None,
    }
    (v.len() == tamanho).then_some(v)
}

/// Um bloco LZ4, somado ao que já saiu: os blocos seguintes podem copiar dos anteriores.
fn lz4(b: &[u8], max: usize, v: &mut Vec<u8>) -> Option<()> {
    let mut i = 0;
    let mais = |i: &mut usize, n: usize| -> Option<usize> { let mut n = n; if n == 15 { loop { let x = *b.get(*i)?; *i += 1; n += x as usize; if x != 255 { break; } } } Some(n) };
    while i < b.len() {
        let t = b[i]; i += 1;
        let l = mais(&mut i, (t >> 4) as usize)?;
        v.extend_from_slice(b.get(i..i + l)?); i += l;
        if i == b.len() { break; }
        let d = u16_(b, i)? as usize; i += 2;
        let n = mais(&mut i, (t & 15) as usize)? + 4;
        if d == 0 || d > v.len() || v.len() + n > max { return None; }
        let o = v.len() - d;
        if d >= n { v.extend_from_within(o..o + n); } else { for k in 0..n { v.push(v[o + k]); } }
    }
    (v.len() <= max).then_some(())
}
fn lz4_quadros(b: &[u8], max: usize, v: &mut Vec<u8>) -> Option<()> {
    if u32_(b, 0)? != 0x184D_2204 { return None; }
    let f = *b.get(4)?;
    let mut i = 7 + if f & 8 != 0 { 8 } else { 0 } + if f & 1 != 0 { 4 } else { 0 };
    loop {
        let n = u32_(b, i)?; i += 4;
        if n == 0 { return Some(()); }
        let l = (n & 0x7fff_ffff) as usize;
        let x = b.get(i..i + l)?;
        if n >> 31 == 1 { v.extend_from_slice(x); } else { lz4(x, max, v)?; }
        i += l + if f & 16 != 0 { 4 } else { 0 };
    }
}
