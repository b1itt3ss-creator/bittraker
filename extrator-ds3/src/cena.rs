//! Os modelos e as imagens de uma fase.
use crate::jogo::{Jogo, R};
use crate::msb::{Fase, Tipo};
use fromsoft_formats::{Binder, flver::Model};
use souls::cena::{Cena, Malha, haste};

fn modelo(b: &[u8]) -> R<Vec<Malha>> {
    let m = Model::read(b)?;
    Ok(m.meshes.iter().filter_map(|q| {
        let mat = m.materials.get(q.material)?;
        let f = q.faces.iter().find(|f| f.is_lod0())?;
        let i = f.triangulate();
        let tex = mat.textures.iter().find(|t| { let k = t.kind.to_lowercase(); (k.contains("diffuse") || k.contains("albedo")) && !t.path.is_empty() }).map(|t| haste(&t.path));
        Some(Malha { v: q.vertices.iter().map(|v| v.position).collect(), uv: q.vertices.iter().map(|v| v.uvs.first().map_or([0.; 2], |u| [u[0], u[1]])).collect(), t: i.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect(), mat: haste(&mat.mtd), tex, opaca: false })
    }).collect())
}
/// `area` é "m40_00_00_00".
pub fn montar(j: &Jogo, area: &str, f: &Fase) -> R<Cena> {
    let usa = f.partes.iter().filter(|p| matches!(p.tipo, Tipo::Peca | Tipo::Objeto)).map(|p| Ok((p.modelo.clone(), fromsoft_formats::msb::euler_matrix(p.pos, p.giro, p.escala, 0)?))).collect::<R<Vec<_>>>()?;
    souls::cena::montar(usa, |n| {
        let p = if n.starts_with('m') { format!("/map/{area}/{area}_{}.mapbnd.dcx", &n[1..]) } else { format!("/obj/{n}.objbnd.dcx") };
        let (mut v, mut t) = (vec![], vec![]);
        for a in j.binder(&p)?.files { let k = a.name.as_deref().unwrap_or("").to_lowercase(); if k.ends_with(".flver") && !(n.starts_with('o') && haste(&k) != n) { v.extend(modelo(&a.bytes)?); } else if k.ends_with(".tpf") { t.push(a.bytes); } }
        Ok((v, t))
    }, |quer| {
        // As imagens dos objetos vêm com eles; as da fase ficam em quatro pacotes por região.
        let (mut l, reg) = (vec![], &area[..3]);
        for i in 0..4 {
            let n = format!("/map/{reg}/{reg}_{i:04}.tpfbdt");
            if !j.tem(&n) { continue; }
            let h = j.ler(&n.replace("bdt", "bhd"))?;
            let b = j.abre(&n, |d| Ok(Binder::read_split_where(&h, d, &souls::pacote::dec(), &|n| quer.contains(&haste(n)))?))?;
            l.extend(b.files.into_iter().map(|f| f.bytes));
        }
        Ok(l)
    })
}
