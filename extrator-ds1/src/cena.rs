//! Os modelos e as imagens de uma fase.
use crate::jogo::{Jogo, R};
use crate::msb::{Fase, Tipo};
use souls::cena::{Cena, haste};

/// `area` é "m10_01_00_00".
pub fn montar(j: &Jogo, area: &str, f: &Fase) -> R<Cena> {
    let usa = f.partes.iter().filter(|p| matches!(p.tipo, Tipo::Peca | Tipo::Objeto)).map(|p| Ok((p.modelo.clone(), p.matriz()?))).collect::<R<Vec<_>>>()?;
    let ler = |b: &[u8]| souls::flver::ler(b, |t| t.to_lowercase().contains("diffuse"));
    souls::cena::montar(usa, |n| {
        if n.starts_with('m') { return Ok((ler(&j.ler(&format!("map/{area}/{n}A{}.flver.dcx", &area[1..3]))?)?, vec![])); }
        let (mut v, mut t) = (vec![], vec![]);
        for (k, b) in j.bnd(&format!("obj/{n}.objbnd.dcx"))? { if k.ends_with(".flver") && haste(&k) == n { v.extend(ler(&b)?); } else if k.ends_with(".tpf") { t.push(b); } }
        Ok((v, t))
    }, |quer| {
        // As imagens dos objetos vêm com eles; as da fase ficam em quatro pacotes por região.
        let mut l = vec![];
        for i in 0..4 {
            let n = format!("map/{0}/{0}_{i:04}.tpfbhd", &area[..3]);
            if j.tem(&n) { l.extend(j.par(&n, |n| quer.contains(&haste(n)))?.into_iter().map(|f| f.1)); }
        }
        Ok(l)
    })
}
