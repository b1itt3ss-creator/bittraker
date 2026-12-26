//! Os modelos e as imagens de uma fase.
use crate::jogo::{Jogo, R};
use crate::msb::{Parte, Tipo};
use souls::cena::{Cena, haste};
use std::collections::HashMap;

/// `area` é "m10_02_00_00".
pub fn montar(j: &Jogo, area: &str, partes: &[Parte]) -> R<Cena> {
    let usa = partes.iter().filter(|p| matches!(p.tipo, Tipo::Peca | Tipo::Objeto)).map(|p| Ok((p.modelo.clone(), fromsoft_formats::msb::euler_matrix(p.pos, p.giro, p.escala, 0)?))).collect::<R<Vec<_>>>()?;
    let abre = |b: &[u8]| souls::flver::ler(b, |t| t.to_lowercase().contains("diffuse"));
    // As peças da fase vêm todas num pacote só.
    let quais: std::collections::HashSet<&str> = usa.iter().map(|p| p.0.as_str()).filter(|n| n.starts_with('m')).collect();
    let pecas: HashMap<String, Vec<u8>> = j.par(&format!("/model/map/{area}.mapbhd"), |n| n.contains(".flv") && quais.contains(haste(n).as_str()))?.into_iter().map(|(n, b)| (haste(&n), b)).collect();
    souls::cena::montar(usa, |n| {
        if n.starts_with('m') { return Ok((abre(pecas.get(n).ok_or("peça sem modelo")?)?, vec![])); }
        let (mut v, mut t) = (vec![], vec![]);
        for (k, b) in j.bnd(&format!("/model/obj/{n}.bnd"))? { if k.ends_with(".flv") && haste(&k) == n { v.extend(abre(&b)?); } else if k.ends_with(".tpf") { t.push(b); } }
        Ok((v, t))
    }, |quer| Ok(j.par(&format!("/model/map/t{}.tpfbhd", &area[1..]), |n| quer.contains(&haste(n)))?.into_iter().map(|f| f.1).collect()))
}
