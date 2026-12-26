//! Texturas prontas para a placa de vídeo, de volta a RGBA.
use crate::pacote::{Alvo, Jogo, Pacote};
use crate::Res;

pub struct Imagem { pub w: usize, pub h: usize, pub px: Vec<u8> }
impl Imagem {
    /// A cor média, contando só o que não é transparente.
    pub fn media(&self) -> [u8; 3] {
        let (mut s, mut n) = ([0u64; 3], 0u64);
        for p in self.px.chunks_exact(4) { let a = p[3].max(1) as u64; for k in 0..3 { s[k] += p[k] as u64 * a; } n += a; }
        s.map(|v| (v / n.max(1)) as u8)
    }
}

/// A imagem com o maior lado até `max` (0 = a maior que houver).
pub fn ler(j: &Jogo, nome: &str, max: usize) -> Res<Imagem> {
    let p = j.pacote(nome).ok_or_else(|| format!("textura {nome} não existe"))?;
    let i = p.objetos.iter().position(|o| matches!(&o.classe, Alvo::Nativo(c) if c == "Texture2D" || c == "LightMapTexture2D")).ok_or("não é uma textura")?;
    numero(j, &p, i, max)
}
/// Uma textura guardada dentro de outro pacote (`@número`) ou no dela.
pub fn objeto(j: &Jogo, p: &Pacote, nome: &str, max: usize) -> Res<Imagem> {
    match nome.strip_prefix('@') { Some(i) => numero(j, p, i.parse().map_err(|_| "número ruim")?, max), None => ler(j, nome.split('.').next().unwrap_or(""), max) }
}
fn numero(j: &Jogo, p: &Pacote, i: usize, max: usize) -> Res<Imagem> {
    let (_, mut r) = j.valores(p, i)?;
    if r.u32()? != 0 { r.pega(16)?; }
    r.pega(4)?;
    if r.u32()? == 0 { return Err("textura sem os dados prontos".into()); }
    r.u32()?;
    if p.fname(&mut r)? == "None" { return Err("textura vazia".into()); }
    r.pega(8 + 16)?;
    let (_, _, dados) = (r.u32()?, r.u32()?, r.u32()?);
    let formato = r.texto()?;
    if dados & 1 << 30 != 0 { r.pega(8)?; }
    if dados & 1 << 29 != 0 { return Err("textura guardada de outro jeito".into()); }
    r.u32()?;
    let n = r.conta()?;
    let mut achou = None;
    for _ in 0..n {
        let antes = r.clone();
        let k = r.i32()?;
        let s = *p.soltos.get(k as usize).ok_or("nível que não existe")?;
        if s.2 & 0x40 != 0 { r.pega(s.1)?; }
        let (w, h, _) = (r.u32()? as usize, r.u32()? as usize, r.u32()?);
        if s.1 == 0 { continue; }
        // Do maior para o menor: fica o primeiro que cabe, ou o último.
        achou = Some((antes, w, h));
        if max == 0 || w.max(h) <= max { break; }
    }
    let (mut a, w, h) = achou.ok_or("textura sem imagem")?;
    Ok(Imagem { w, h, px: abre(&formato, &j.grande(p, &mut a)?, w, h)? })
}
/// Descomprime uma imagem.
pub fn abre(formato: &str, b: &[u8], w: usize, h: usize) -> Res<Vec<u8>> {
    let (bw, bh) = (w.div_ceil(4), h.div_ceil(4));
    let bloco = |n: usize, f: &dyn Fn(&[u8], &mut [u8])| -> Res<Vec<u8>> {
        let b = b.get(..bw * bh * n).ok_or("imagem cortada")?;
        let mut px = vec![255u8; w * h * 4];
        let mut t = [255u8; 64];
        for (i, c) in b.chunks_exact(n).enumerate() {
            f(c, &mut t);
            let (x, y) = (i % bw * 4, i / bw * 4);
            for l in 0..4.min(h - y) { let c = 4.min(w - x); let d = ((y + l) * w + x) * 4; px[d..d + c * 4].copy_from_slice(&t[l * 16..l * 16 + c * 4]); }
        }
        Ok(px)
    };
    Ok(match formato {
        "PF_DXT1" => bloco(8, &|c, t| bcdec_rs::bc1(c, t, 16))?, "PF_DXT3" => bloco(16, &|c, t| bcdec_rs::bc2(c, t, 16))?, "PF_DXT5" => bloco(16, &|c, t| bcdec_rs::bc3(c, t, 16))?, "PF_BC7" => bloco(16, &|c, t| bcdec_rs::bc7(c, t, 16))?,
        "PF_BC4" => bloco(8, &|c, t| { let mut g = [0u8; 16]; bcdec_rs::bc4(c, &mut g, 4, false); for (p, g) in t.chunks_exact_mut(4).zip(g) { p.copy_from_slice(&[g, g, g, 255]); } })?,
        "PF_B8G8R8A8" => b.get(..w * h * 4).ok_or("imagem cortada")?.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect(),
        "PF_R8G8B8A8" => b.get(..w * h * 4).ok_or("imagem cortada")?.to_vec(),
        "PF_G8" | "PF_A8" => b.get(..w * h).ok_or("imagem cortada")?.iter().flat_map(|g| [*g, *g, *g, 255]).collect(),
        f => return Err(format!("formato de imagem não lido: {f}")),
    })
}
