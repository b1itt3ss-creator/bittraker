//! Por onde dá para andar: as malhas de navegação (`nvm`), postas na fase como qualquer peça.
use crate::jogo::{Jogo, R, u32a};
use crate::msb::{Fase, Tipo};
use souls::{cena::{haste, ponto}, nav::Face};
use std::collections::HashMap;

/// `area` é "m10_01_00_00".
pub fn ler(j: &Jogo, area: &str, f: &Fase) -> R<Vec<Face>> {
    let malhas: HashMap<String, Vec<u8>> = j.bnd(&format!("map/{area}/{area}.nvmbnd.dcx"))?.into_iter().map(|(n, b)| (haste(&n), b)).collect();
    let mut r = vec![];
    for p in f.partes.iter().filter(|p| p.tipo == Tipo::Navegacao) {
        let Some(b) = malhas.get(&format!("{}a{}", p.modelo, &area[1..3])) else { continue };
        let m = p.matriz()?;
        let (nv, v, nf, t) = (u32a(b, 4)?, u32a(b, 8)?, u32a(b, 12)?, u32a(b, 16)?);
        let real = |o: usize| -> R<f32> { Ok(f32::from_bits(u32a(b, o)? as u32)) };
        let vert = |k: usize| -> R<[f32; 3]> { if k >= nv { return Err("vértice fora da malha".into()); } let o = v + k * 12; Ok(ponto(&m, [real(o)?, real(o + 4)?, real(o + 8)?])) };
        for k in 0..nf { let o = t + k * 28; r.push(Face { p: [vert(u32a(b, o)?)?, vert(u32a(b, o + 4)?)?, vert(u32a(b, o + 8)?)?] }); }
    }
    Ok(r)
}
