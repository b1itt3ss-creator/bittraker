//! Por onde dá para andar: as malhas de navegação da fase (`ngp`), em relação à origem da área.
use crate::jogo::{Jogo, R};
use souls::{mundo, nav::Face};

pub fn ler(j: &Jogo, area: &str, origem: [f32; 3]) -> R<Vec<Face>> {
    let b = j.ler(&format!("/map/{area}/{area}.ngp"))?;
    let u = |o: usize| -> R<usize> { Ok(u32::from_le_bytes(b.get(o..o + 4).ok_or("navegação cortada")?.try_into()?) as usize) };
    let h = |o: usize| -> R<usize> { Ok(u16::from_le_bytes(b.get(o..o + 2).ok_or("navegação cortada")?.try_into()?) as usize) };
    if b.get(..4) != Some(b"NVG2") { return Err("não é uma navegação".into()); }
    let mut r = vec![];
    for i in 0..u(8)? {
        let m = u(0x40 + i * 8)?;
        let (nv, nf, v, f) = (u(m + 0x28)?, h(m + 0x2c)?, u(m + 0x40)?, u(m + 0x50)?);
        let c = |o: usize, e: usize| -> R<f32> { Ok(f32::from_bits(u(o + e * 4)? as u32) + origem[e]) };
        let vert = |k: usize| -> R<[f32; 3]> { if k >= nv { return Err("vértice fora da malha".into()); } let o = v + k * 12; Ok(mundo([c(o, 0)?, c(o, 1)?, c(o, 2)?])) };
        for k in 0..nf { let o = f + k * 12; r.push(Face { p: [vert(h(o)?)?, vert(h(o + 2)?)?, vert(h(o + 4)?)?] }); }
    }
    Ok(r)
}
