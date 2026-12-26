//! Por onde dá para andar: as malhas de navegação da fase, postas no lugar pelo arquivo `nva`.
use crate::jogo::{Jogo, R};
use havok_formats::packfile::Packfile;
use souls::{cena::ponto, nav::Face};
use std::collections::HashMap;

fn faces(b: &[u8]) -> R<Vec<[[f32; 3]; 3]>> {
    let p = Packfile::read(b)?;
    let mut r = vec![];
    for o in p.objects_of("hkaiNavMesh").collect::<Vec<_>>() {
        let lista = |d: usize| -> R<(usize, usize)> { Ok((p.pointer(o + d)?.unwrap_or(0), p.u32(o + d + 8)? as usize)) };
        let ((f, nf), (e, ne), (v, nv)) = (lista(0x10)?, lista(0x20)?, lista(0x30)?);
        let vert = |i: usize| -> R<[f32; 3]> { if i >= nv { return Err("vértice fora da malha".into()); } Ok(p.floats::<3>(v + i * 16)?) };
        for k in 0..nf {
            let (ini, n) = (p.u32(f + k * 16)? as usize, p.u16(f + k * 16 + 8)? as usize);
            if ini + n > ne { return Err("aresta fora da malha".into()); }
            let mut a = vec![];
            for q in ini..ini + n { a.push(vert(p.u32(e + q * 20)? as usize)?); }
            for q in 1..n.saturating_sub(1) { r.push([a[0], a[q], a[q + 1]]); }
        }
    }
    Ok(r)
}
pub fn ler(j: &Jogo, area: &str) -> R<Vec<Face>> {
    let b = j.binder(&format!("/map/{area}/{area}.nvmhktbnd.dcx"))?;
    let mut malhas = HashMap::new();
    for f in &b.files {
        let Some(id) = f.name.as_deref().and_then(|n| n.rsplit('_').next()?.split('.').next()?.parse::<u32>().ok()) else { continue };
        // Pedaços vazios existem: são só um cabeçalho.
        match faces(&f.bytes) { Ok(l) => { malhas.insert(id, l); } Err(e) if f.bytes.len() > 1100 => return Err(format!("navegação {id}: {e}").into()), _ => {} }
    }
    let n = j.ler(&format!("/map/{area}/{area}.nva.dcx"))?;
    let u = |o: usize| n.get(o..o + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()));
    let v3 = |o: usize| [f32::from_bits(u(o)), f32::from_bits(u(o + 4)), f32::from_bits(u(o + 8))];
    let (tam, qtd) = (u(0x18) as usize, u(0x1c) as usize);
    let mut r = vec![];
    for k in 0..qtd {
        let o = 0x20 + k * (tam / qtd.max(1));
        let m = fromsoft_formats::msb::euler_matrix(v3(o), v3(o + 16).map(f32::to_degrees), v3(o + 32), 0)?;
        let Some(l) = malhas.get(&u(o + 0x34)) else { continue };
        r.extend(l.iter().map(|t| Face { p: t.map(|q| ponto(&m, q)) }));
    }
    eprintln!("{area}: {} malhas de navegação postas, {} triângulos", qtd, r.len());
    Ok(r)
}
