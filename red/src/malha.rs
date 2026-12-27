//! Malhas prontas para a placa de vídeo: posições, textura e triângulos.
use crate::{Recurso, V, u16le, u32le};

#[derive(Default)]
pub struct Pedaco { pub pos: Vec<[f32; 3]>, pub uv: Vec<[f32; 2]>, pub tri: Vec<[u32; 3]> }
pub fn meio(h: u16) -> f32 {
    let (s, e, m) = ((h >> 15) as u32, (h >> 10 & 31) as i32, (h & 1023) as f32);
    let v = match e { 0 => m / 1024.0 * 2f32.powi(-14), 31 => 0.0, _ => (1.0 + m / 1024.0) * 2f32.powi(e - 15) };
    if s == 1 { -v } else { v }
}
/// Os pedaços do nível de detalhe mais fino.
pub fn ler(r: &Recurso) -> Option<Vec<Pedaco>> {
    let o = r.obj(0);
    let b = r.segue(o.g("renderResourceBlob"));
    let (h, d) = (b.g("header"), r.bloco(b.g("renderBuffer"))?);
    let q = |k: &str| { let v = h.g(k); [v.g("X").n() as f32, v.g("Y").n() as f32, v.g("Z").n() as f32] };
    let (esc, des) = (q("quantizationScale"), q("quantizationOffset"));
    let ini = h.g("indexBufferOffset").u() as usize;
    let mut l = vec![];
    for c in h.g("renderChunkInfos").l() {
        let m = c.g("lodMask").u();
        if m & 1 == 0 && m != 0 { continue; }
        let v = c.g("chunkVertices");
        let (nv, ni) = (c.g("numVertices").u() as usize, c.g("numIndices").u() as usize);
        let (onde, passo) = (v.g("byteOffsets").l(), v.g("vertexLayout").g("slotStrides").l());
        let s = |i: usize| (onde.get(i).map_or(0, |v| v.u() as usize), passo.get(i).map_or(0, |v| v.u() as usize));
        let (a, p) = s(0);
        let pos = (0..nv).map(|i| std::array::from_fn(|k| (u16le(&d, a + i * p + k * 2) as i16 as f32 / 32767.0).max(-1.0) * esc[k] + des[k])).collect();
        let tem_uv = v.g("vertexLayout").g("elements").l().iter().any(|e| e.g("usage").s() == "PS_TexCoord" && e.g("streamIndex").u() == 1 && e.g("type").s() == "PT_Float16_2");
        let (a, p) = s(1);
        let uv = if tem_uv { (0..nv).map(|i| [meio(u16le(&d, a + i * p)), meio(u16le(&d, a + i * p + 2))]).collect() } else { vec![] };
        let t = ini + c.g("chunkIndices").g("teOffset").u() as usize;
        let larga = c.g("chunkIndices").g("pe").s().contains("UInt");
        let i = |k: usize| if larga { u32le(&d, t + k * 4) } else { u16le(&d, t + k * 2) as u32 };
        l.push(Pedaco { pos, uv, tri: (0..ni / 3).map(|k| [i(k * 3), i(k * 3 + 1), i(k * 3 + 2)]).filter(|t| t.iter().all(|i| (*i as usize) < nv)).collect() });
    }
    Some(l)
}
/// As instâncias de material guardadas dentro da malha: `(nome, valores)`.
pub fn materiais(r: &Recurso) -> Vec<(String, Vec<(String, V)>)> {
    let o = r.obj(0);
    let m = o.g("localMaterialBuffer");
    let Some(b) = r.bloco(m.g("rawData")) else { return vec![] };
    let nomes = o.g("materialEntries").l().iter().filter(|e| e.g("isLocalInstance").u() == 1).map(|e| e.g("name").s().to_string());
    m.g("rawDataHeaders").l().iter().zip(nomes).filter_map(|(h, n)| { let i = h.g("offset").u() as usize; Some((n, Recurso::ler(b.get(i..i + h.g("size").u() as usize)?.to_vec(), vec![])?.tabela(0))) }).collect()
}
