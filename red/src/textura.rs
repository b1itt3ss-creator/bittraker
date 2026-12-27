//! Texturas `.xbm`, abertas em RGBA de 8 bits.
use crate::{Loja, Recurso, f32le, malha::meio, u16le};

pub struct Imagem { pub w: usize, pub h: usize, pub rgba: Vec<u8> }
impl Imagem { pub fn em(&self, x: usize, y: usize) -> [u8; 4] { let i = (y * self.w + x) * 4; self.rgba[i..i + 4].try_into().unwrap() } }
pub fn abrir(l: &Loja, caminho: &str) -> Result<Imagem, String> { let r = l.recurso(caminho)?; ler(&r).ok_or_else(|| format!("não sei abrir a textura {caminho}")) }
fn cinza(b: &[u8], o: &mut [u8], p: usize) { let mut t = [0u8; 16]; bcdec_rs::bc4(b, &mut t, 4, false); for y in 0..4 { for x in 0..4 { let c = t[y * 4 + x]; o[y * p + x * 4..y * p + x * 4 + 4].copy_from_slice(&[c, c, c, 255]); } } }
/// Cada ponto em quatro números, sem perder a precisão das texturas de dados.
pub fn numeros(r: &Recurso) -> Option<(usize, usize, Vec<[f32; 4]>)> {
    let o = r.obj(0);
    let (w, h, d, linha) = dados(r, &o)?;
    let f = o.g("setup").g("rawFormat").s().to_string();
    let n = match f.as_str() { "TRF_HDRFloat" => 16, "TRF_HDRHalf" => 8, "TRF_DeepColor" => 8, _ => 4 };
    let mut v = Vec::with_capacity(w * h);
    for y in 0..h { for x in 0..w { let p = d.get(y * linha.max(w * n) + x * n..)?; v.push(std::array::from_fn(|k| match f.as_str() { "TRF_HDRFloat" => f32le(p, k * 4), "TRF_HDRHalf" => meio(u16le(p, k * 2)), "TRF_DeepColor" => u16le(p, k * 2) as f32 / 65535.0, _ => p[k] as f32 / 255.0 })); } }
    Some((w, h, v))
}
fn dados(r: &Recurso, o: &crate::V) -> Option<(usize, usize, Vec<u8>, usize)> {
    let b = r.segue(o.g("renderTextureResource").g("renderResourceBlobPC"));
    let mut d = r.bloco(b.g("textureData"))?;
    let m = b.g("header").g("mipMapInfo").l().first().cloned().unwrap_or(crate::V::Nada);
    d.drain(..(m.g("placement").g("offset").u() as usize).min(d.len()));
    Some((o.g("width").u() as usize, o.g("height").u() as usize, d, m.g("layout").g("rowPitch").u() as usize))
}
pub fn ler(r: &Recurso) -> Option<Imagem> {
    let o = r.obj(0);
    let (w, h, d, linha) = dados(r, &o)?;
    let s = o.g("setup");
    let bloco: Option<(usize, fn(&[u8], &mut [u8], usize))> = match s.g("compression").s() { "TCM_DXTNoAlpha" => Some((8, bcdec_rs::bc1)), "TCM_DXTAlpha" => Some((16, bcdec_rs::bc3)), "TCM_QualityColor" => Some((16, bcdec_rs::bc7)), "TCM_QualityR" => Some((8, cinza)), _ => None };
    let Some((z, f)) = bloco else {
        if s.g("rawFormat").s() == "TRF_Grayscale" { return Some(Imagem { w, h, rgba: (0..w * h).flat_map(|i| { let c = d.get(i / w * linha.max(w) + i % w).copied().unwrap_or(0); [c, c, c, 255] }).collect() }); }
        return Some(Imagem { w, h, rgba: numeros(r)?.2.iter().flat_map(|c| c.map(|x| (x.clamp(0.0, 1.0) * 255.0) as u8)).collect() });
    };
    let lw = w.next_multiple_of(4);
    let mut v = vec![0u8; lw * h.next_multiple_of(4) * 4];
    let linha = linha.max(w.div_ceil(4) * z);
    for y in 0..h.div_ceil(4) { for x in 0..w.div_ceil(4) { let i = y * linha + x * z; f(d.get(i..i + z)?, &mut v[(y * 4 * lw + x * 4) * 4..], lw * 4); } }
    let rgba = if lw == w { v.truncate(w * h * 4); v } else { (0..h).flat_map(|y| v[y * lw * 4..(y * lw + w) * 4].to_vec()).collect() };
    Some(Imagem { w, h, rgba })
}
