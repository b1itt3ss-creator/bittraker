//! `mundo.json`: as áreas, os tesouros, os lugares e os itens. E os ícones que eles usam.
use crate::planta::{PASSO, Planta};
use crate::{Fonte, R, cena::{imagem, paralelo}};
use fromsoft_formats::tpf::Package;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Uma área: a entrada em `camadas` e os pontos dela.
pub fn area(j: &impl Fonte, i: usize, p: &Planta) -> (Value, Vec<Value>, BTreeSet<String>) {
    let (w, h) = p.tamanho();
    let (mut marcas, mut usados) = (vec![], BTreeSet::new());
    let ponto = |q: [f32; 3], andar: i32| json!([((q[0] - p.r[0]) / PASSO).round(), ((q[1] - p.r[1]) / PASSO).round(), i, q[2].round(), andar]);
    for l in &p.fase.lugares { if let Some(k) = p.andar(l.pos) { let mut m = json!({ "g": [l.grupo], "f": l.marca.iter().collect::<Vec<_>>(), "p": ponto(l.pos, k), "n": l.nome }); if let Some(t) = &l.nota { m["t"] = t.as_str().into(); } marcas.push(m); } }
    for t in &p.fase.tesouros {
        let Some(k) = p.andar(t.pos) else { continue };
        let marca: BTreeSet<i32> = t.ganhos.iter().map(|g| g.marca).collect();
        usados.extend(t.ganhos.iter().map(|g| g.item.clone()));
        let mut m = json!({ "g": [], "f": marca, "p": ponto(t.pos, k), "i": t.ganhos.iter().map(|g| json!([g.item, g.qtd, g.marca])).collect::<Vec<_>>() });
        match t.onde { crate::Onde::Chao => {} crate::Onde::Bau => m["b"] = 1.into(), crate::Onde::Inimigo => m["b"] = 2.into() }
        if let Some(f) = p.perto(t, "fogueira") { m["q"] = f.nome.as_str().into(); }
        marcas.push(m);
    }
    let a = &j.areas()[i];
    (json!({ "id": a.id, "n": a.nome, "ato": a.ato, "o": i, "x": p.r[0], "z": p.r[1], "w": w, "h": h, "passo": PASSO, "chao": p.chao() }), marcas, usados)
}
pub fn itens(j: &impl Fonte, usados: &BTreeSet<String>) -> Map<String, Value> { usados.iter().map(|c| (c.clone(), j.item(c))).collect() }
/// A primeira imagem de um pacote (TPF), no nível cujo lado menor não passa de `lado`.
pub fn figura(b: &[u8], lado: usize) -> R<image::RgbaImage> {
    let (w, h, c) = imagem(Package::view(b)?.textures.first().ok_or("ícone vazio")?.dds, lado).ok_or("ícone num formato desconhecido")?;
    Ok(image::RgbaImage::from_raw(w.next_multiple_of(4) as u32, h.next_multiple_of(4) as u32, c.concat()).ok_or("ícone cortado")?)
}
/// `icones/item/<número>.png`, com 96 pontos no lado maior. Devolve quantos o jogo não tem.
pub fn icones(j: &impl Fonte, usados: &Map<String, Value>, saida: &Path) -> R<usize> {
    let dir = saida.join("icones/item");
    std::fs::create_dir_all(&dir)?;
    let quais: Vec<u64> = usados.values().filter_map(|v| v["i"].as_u64()).collect::<BTreeSet<_>>().into_iter().collect();
    let feitos = paralelo(&quais, |n| -> R<()> {
        let i = j.icone(*n)?;
        // A figura ocupa só o meio da folha dela.
        let mut r = [i.width(), i.height(), 0, 0];
        for (x, y, p) in i.enumerate_pixels() { if p[3] > 8 { r = [r[0].min(x), r[1].min(y), r[2].max(x + 1), r[3].max(y + 1)]; } }
        if r[2] <= r[0] { return Err("ícone transparente".into()); }
        let (w, h) = (r[2] - r[0], r[3] - r[1]);
        let k = 96. / w.max(h) as f32;
        Ok(image::imageops::resize(&image::imageops::crop_imm(&i, r[0], r[1], w, h).to_image(), ((w as f32 * k) as u32).max(1), ((h as f32 * k) as u32).max(1), image::imageops::FilterType::Triangle).save(dir.join(format!("{n}.png")))?)
    });
    let ruins: BTreeMap<u64, String> = quais.iter().zip(feitos).filter_map(|(n, r)| Some((*n, r.err()?.to_string()))).collect();
    for (n, e) in &ruins { println!("sem ícone {n}: {e}"); }
    Ok(ruins.len())
}
