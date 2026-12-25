//! Texturas virtuais (`.gts` + `.gtp`): os mapas das regiões ficam aqui, em azulejos comprimidos.
use crate::{Pak, u16_, u32_, u64_};
use std::collections::HashMap;

pub struct Vt { b: Vec<u8>, nome: String, camadas: usize, lado: (usize, usize), borda: usize, pagina: usize, niveis: Vec<(usize, usize, usize)>, chatos: usize, texturas: HashMap<String, [usize; 4]>, blocos: HashMap<u32, usize>, arquivos: usize }
/// Imagem ainda em blocos BC: largura e altura em pixels, e um bloco de 16 bytes a cada 4 × 4 pixels.
/// Imagem comprimida em blocos 4x4.
pub struct Blocos { pub largura: usize, pub altura: usize, pub fourcc: [u8; 4], pub tipo: u8, pub dados: Vec<u8> }

fn fastlz(b: &[u8], max: usize) -> Option<Vec<u8>> {
    let mut v = Vec::with_capacity(max);
    let nivel2 = b.first()? >> 5 == 1;
    let mut i = 0;
    let mut c = (b[0] & 31) as usize;
    i += 1;
    loop {
        if c >= 32 {
            let (mut n, mut d) = ((c >> 5) - 1, (c & 31) << 8);
            if n == 6 { loop { let x = *b.get(i)? as usize; i += 1; n += x; if !nivel2 || x != 255 { break; } } }
            let x = *b.get(i)? as usize; i += 1;
            d += x;
            if nivel2 && x == 255 && c & 31 == 31 { d = ((*b.get(i)? as usize) << 8 | *b.get(i + 1)? as usize) + 8191; i += 2; }
            let o = v.len().checked_sub(d + 1)?;
            for k in 0..n + 3 { let x = v[o + k]; v.push(x); }
        } else { v.extend_from_slice(b.get(i..i + c + 1)?); i += c + 1; }
        if i >= b.len() || v.len() > max { break; }
        c = b[i] as usize; i += 1;
    }
    (v.len() <= max).then_some(v)
}

impl Vt {
    pub fn abrir(p: &Pak, nome: &str) -> Option<Vt> {
        let b = p.ler(nome)?;
        if b.get(..4)? != b"GRPG" { return None; }
        let (u, l) = (|o| u32_(&b, o).map(|x| x as usize), |o| u64_(&b, o).map(|x| x as usize));
        let (camadas, nn, no) = (u(28)?, u(40)?, l(44)?);
        let lado = (u(52)?, u(56)?);
        let borda = u(60)?;
        let chatos = l(72)?;
        let pagina = u(128)?;
        let arquivos = l(136)?;
        let (fl, fo) = (u(144)?, l(148)?);
        let (bn, bo) = (u(156)?, l(160)?);
        let niveis = (0..nn).map(|i| Some((u(no + i * 16)?, u(no + i * 16 + 4)?, l(no + i * 16 + 8)?))).collect::<Option<Vec<_>>>()?;
        let blocos = (0..bn).map(|i| Some((u32_(&b, bo + i * 20)?, l(bo + i * 20 + 12)?))).collect::<Option<HashMap<_, _>>>()?;
        let mut texturas = HashMap::new();
        arvore(&b, fo, fo + fl, &mut None, &mut texturas);
        Some(Vt { nome: nome.trim_end_matches(".gts").into(), camadas, lado, borda, pagina, niveis, chatos, texturas, blocos, arquivos, b })
    }
    pub fn texturas(&self) -> impl Iterator<Item = (&str, [usize; 4])> { self.texturas.iter().map(|(k, v)| (k.as_str(), *v)) }
    pub fn resumo(&self) -> String { format!("camadas {} lado {:?} borda {} página {} níveis {:?} texturas {}", self.camadas, self.lado, self.borda, self.pagina, self.niveis, self.texturas.len()) }
    /// Uma camada de uma textura num nível de detalhe (0 = tamanho cheio).
    pub fn tirar(&self, p: &Pak, textura: &str, nivel: usize, camada: usize) -> Option<Blocos> {
        let [w, h, x, y] = *self.texturas.get(textura)?;
        let (tw, th) = (self.lado.0 - 2 * self.borda, self.lado.1 - 2 * self.borda);
        let (w, h, x0, y0) = (w >> nivel, h >> nivel, (x >> nivel) / tw, (y >> nivel) / th);
        let (nw, _, no) = *self.niveis.get(nivel)?;
        let (bw, bh) = (w.div_ceil(4), h.div_ceil(4));
        let mut s = Blocos { largura: w, altura: h, fourcc: [0; 4], tipo: 0, dados: vec![0; bw * bh * 16] };
        let mut paginas: HashMap<u16, Vec<u8>> = HashMap::new();
        for ty in 0..h.div_ceil(th) { for tx in 0..w.div_ceil(tw) {
            let i = u32_(&self.b, no + (((y0 + ty) * nw + x0 + tx) * self.camadas + camada) * 4)?;
            if i >> 31 == 1 { continue; }
            let f = self.chatos + i as usize * 12;
            let (arq, pag, ped) = (u16_(&self.b, f)?, u16_(&self.b, f + 2)? as usize, u16_(&self.b, f + 4)? as usize);
            let g = match paginas.entry(arq) { std::collections::hash_map::Entry::Occupied(e) => e.into_mut(), std::collections::hash_map::Entry::Vacant(e) => {
                let n = self.b.get(self.arquivos + arq as usize * 536..)?.get(..512)?;
                let n: String = char::decode_utf16(n.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0)).flatten().collect();
                e.insert(p.ler(&format!("{}/{n}", self.nome.rsplit_once('/')?.0))?)
            } };
            let b0 = pag * self.pagina;
            // A primeira página começa com o cabeçalho do arquivo.
            let o = u32_(g, b0 + if pag == 0 { 24 } else { 0 } + 4 + ped * 4)? as usize + b0;
            let (codec, par, n) = (u32_(g, o)?, u32_(g, o + 4)?, u32_(g, o + 8)? as usize);
            if codec != 9 {
                // Codec 0: o pedaço inteiro tem uma cor só (RGBA).
                if let (0, Some(&[r, g, b, a])) = (codec, g.get(o + 12..o + 16)) && a > 0 {
                    let c = ((r as u16 >> 3) << 11 | (g as u16 >> 2) << 5 | b as u16 >> 3).to_le_bytes();
                    let bloco = [a, a, 0, 0, 0, 0, 0, 0, c[0], c[1], c[0], c[1], 0, 0, 0, 0];
                    for by in 0..(th / 4).min(bh - ty * th / 4) { for bx in 0..(tw / 4).min(bw - tx * tw / 4) { let d = ((ty * th / 4 + by) * bw + tx * tw / 4 + bx) * 16; s.dados[d..d + 16].copy_from_slice(&bloco); } }
                }
                continue;
            }
            let q = *self.blocos.get(&par)?;
            let metodo = self.b.get(q + 2..q + 18)?;
            s.tipo = *self.b.get(q + 41)?; s.fourcc = self.b.get(q + 44..q + 48)?.try_into().ok()?;
            let (pw, ph) = (self.lado.0 / 4, self.lado.1 / 4);
            let max = pw * ph * 16 * 2;
            let cru = g.get(o + 12..o + 12 + n)?;
            let t = if metodo.starts_with(b"lz77") { fastlz(cru, max)? } else if metodo.starts_with(b"lz4") { let mut v = vec![]; crate::lz4(cru, max, &mut v)?; v } else { cru.to_vec() };
            let bo = self.borda / 4;
            for by in 0..(th / 4).min(bh - ty * th / 4) {
                let q = (tw / 4).min(bw - tx * tw / 4) * 16;
                let (de, para) = (((by + bo) * pw + bo) * 16, ((ty * th / 4 + by) * bw + tx * tw / 4) * 16);
                s.dados[para..para + q].copy_from_slice(t.get(de..de + q)?);
            }
        } }
        Some(s)
    }
}
fn arvore(b: &[u8], mut o: usize, fim: usize, t: &mut Option<(String, [usize; 4])>, r: &mut HashMap<String, [usize; 4]>) -> Option<()> {
    while o + 8 <= fim {
        let (c, f, longo, mut n) = (b.get(o..o + 4)?, b[o + 4], b[o + 5], u16_(b, o + 6)? as usize);
        o += 8;
        if longo == 1 { n |= (u32_(b, o)? as usize) << 16; o += 4; }
        let d = b.get(o..o + n)?;
        if f == 1 {
            if c == b"TXTR" { let mut t = Some((String::new(), [0; 4])); arvore(b, o, o + n, &mut t, r); let t = t?; r.insert(t.0, t.1); } else { arvore(b, o, o + n, t, r); }
        } else if let Some(t) = t {
            let k = match c { b"WDTH" => 0, b"HGHT" => 1, b"XXXX" => 2, b"YYYY" => 3, _ => 9 };
            if k < 4 { t.1[k] = u32_(d, 0)? as usize; }
            else if c == b"NAME" { t.0 = char::decode_utf16(d.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0)).flatten().collect(); }
        }
        o += n.next_multiple_of(4);
    }
    Some(())
}
