//! O mapa do próprio jogo: junta os azulejos de cada camada na versão com todas as regiões reveladas.
use crate::jogo::*;
use fromsoft_formats::{Binder, tpf::Package};
use image::{RgbImage, RgbaImage, codecs::jpeg::JpegEncoder};
use std::collections::BTreeMap;
use std::path::Path;

/// Descomprime um DDS (BC1, BC2, BC3 ou BC7) para RGBA.
pub fn dds(d: &[u8]) -> R<RgbaImage> {
    let u = |o: usize| u32::from_le_bytes(d[o..o + 4].try_into().unwrap());
    let (h, w) = (u(12) as usize, u(16) as usize);
    let (ini, cod) = match &d[84..88] { b"DX10" => (148, u(128)), b"DXT1" => (128, 71), b"DXT3" => (128, 74), b"DXT5" => (128, 77), f => return Err(format!("DDS não suportado: {f:?}").into()) };
    let bloco = match cod { 70..=72 => 8, 73..=78 | 97..=99 => 16, c => return Err(format!("DXGI não suportado: {c}").into()) };
    let (bw, bh) = (w.div_ceil(4), h.div_ceil(4));
    let mut out = vec![0u8; bw * 4 * bh * 4 * 4];
    let passo = bw * 16;
    for by in 0..bh { for bx in 0..bw {
        let s = &d[ini + (by * bw + bx) * bloco..][..bloco];
        let o = &mut out[by * 4 * passo + bx * 16..];
        match cod { 70..=72 => bcdec_rs::bc1(s, o, passo), 73..=75 => bcdec_rs::bc2(s, o, passo), 76..=78 => bcdec_rs::bc3(s, o, passo), _ => bcdec_rs::bc7(s, o, passo) }
    } }
    let img = RgbaImage::from_raw((bw * 4) as u32, (bh * 4) as u32, out).ok_or("DDS truncado")?;
    Ok(if (bw * 4, bh * 4) == (w, h) { img } else { image::imageops::crop_imm(&img, 0, 0, w as u32, h as u32).to_image() })
}
fn rgb(i: &RgbaImage) -> RgbImage { RgbImage::from_fn(i.width(), i.height(), |x, y| { let p = i.get_pixel(x, y); image::Rgb([p[0], p[1], p[2]]) }) }
pub fn jpeg(img: &RgbImage, q: u8) -> R<Vec<u8>> { let mut v = vec![]; JpegEncoder::new_with_quality(&mut v, q).encode_image(img)?; Ok(v) }
fn attr(l: &str, k: &str) -> Option<u32> { let i = l.find(&format!("{k}=\""))? + k.len() + 2; l[i..].split('"').next()?.parse().ok() }

/// Lado do mapa em pixels no nível mais detalhado: 41 azulejos de 256.
pub const LADO: u32 = 41 * 256;
pub const CAMADAS: [&str; 3] = ["M00", "M01", "M10"];
type Tiles = BTreeMap<(u32, u32), RgbImage>;

/// Grava `mapa/<camada>/<z>/<x>_<y>.jpg`, com z=0 no mais detalhado e metade do tamanho a cada nível, y para baixo.
pub fn extrair(j: &Jogo, saida: &Path) -> R<()> {
    let idx = j.ler("/menu/71_maptile.tpfbhd")?;
    // O arquivo de máscaras diz quais azulejos o jogo usa e qual variante mostra tudo revelado (id = nível·10000 + x·100 + y).
    // Os níveis 1 e 2 dele são só reduções; aqui eles são refeitos em potências de 2.
    let mut quais: BTreeMap<String, (&str, u32, u32)> = BTreeMap::new();
    for f in &j.binder("/menu/71_maptile.mtmskbnd.dcx")?.files {
        let nome = f.name.as_deref().unwrap_or("");
        let Some(m) = CAMADAS.iter().find(|m| nome.ends_with(&format!("_{m}.mtmsk"))) else { continue };
        for l in String::from_utf8_lossy(&f.bytes).lines() {
            if let (Some(id), Some(k), Some(1)) = (attr(l, " id"), attr(l, "mask"), attr(l, "exists")) && id < 10000 {
                quais.insert(format!("MENU_MapTile_{m}_L0_{:02}_{:02}_{k:08x}.tpf.dcx", id / 100, id % 100), (*m, id / 100, 40 - id % 100));
            }
        }
    }
    let curto = |n: &str| n.rsplit(['\\', '/']).next().unwrap_or("").to_string();
    let mut b = Binder::read_split_where(&idx, &j.ler("/menu/71_maptile.tpfbdt")?, &j.dec(), &|n| quais.contains_key(&curto(n)))?;
    b.files.retain(|f| quais.contains_key(&curto(f.name.as_deref().unwrap_or(""))));
    if b.files.len() != quais.len() { return Err(format!("mapa incompleto: {} de {} azulejos", b.files.len(), quais.len()).into()); }
    let n = std::thread::available_parallelism().map_or(4, |n| n.get());
    let prontos: Vec<(&str, u32, u32, RgbImage)> = std::thread::scope(|s| {
        let hs: Vec<_> = b.files.chunks(b.files.len().div_ceil(n)).map(|c| { let (quais, curto) = (&quais, &curto); s.spawn(move || c.iter().map(|f| {
            let nome = curto(f.name.as_deref().unwrap_or(""));
            let go = || -> R<_> {
                let bytes = if f.bytes.starts_with(b"DCX") { j.dec().decode(&f.bytes)? } else { f.bytes.clone() };
                let img = dds(&Package::read(&bytes)?.textures.first().ok_or("azulejo vazio")?.dds)?;
                let (m, x, y) = quais[&nome]; Ok((m, x, y, rgb(&img)))
            };
            go().map_err(|e| format!("{nome}: {e}"))
        }).collect::<Result<Vec<_>, String>>()) }).collect();
        hs.into_iter().map(|h| h.join().map_err(|_| "falha ao converter o mapa".to_string())?).collect::<Result<Vec<_>, String>>()
    })?.into_iter().flatten().collect();
    let mut camadas: BTreeMap<&str, Tiles> = BTreeMap::new();
    for (m, x, y, i) in prontos { camadas.entry(m).or_default().insert((x, y), i); }
    for (m, mut t) in camadas {
        for z in 0..=5 {
            if z > 0 { t = reduzir(&t); }
            let d = saida.join("mapa").join(m).join(z.to_string()); std::fs::create_dir_all(&d)?;
            let itens: Vec<_> = t.iter().collect();
            std::thread::scope(|s| {
                let hs: Vec<_> = itens.chunks(itens.len().div_ceil(n)).map(|c| { let d = &d; s.spawn(move || c.iter().try_for_each(|((x, y), i)| std::fs::write(d.join(format!("{x}_{y}.jpg")), jpeg(i, 86).map_err(|e| e.to_string())?).map_err(|e| e.to_string()))) }).collect();
                hs.into_iter().try_for_each(|h| h.join().map_err(|_| "falha ao gravar o mapa".to_string())?)
            })?;
        }
    }
    Ok(())
}
fn reduzir(t: &Tiles) -> Tiles {
    let mut o = Tiles::new();
    for ((x, y), i) in t {
        let p = image::imageops::resize(i, 128, 128, image::imageops::FilterType::Triangle);
        image::imageops::replace(o.entry((x / 2, y / 2)).or_insert_with(|| RgbImage::new(256, 256)), &p, (x % 2 * 128).into(), (y % 2 * 128).into());
    }
    o
}
/// Recorta das folhas do jogo os ícones pedidos: `icones/item/<id>.png` e `icones/local/<id>.png`.
pub fn icones(j: &Jogo, quais: &std::collections::BTreeSet<(String, u32)>, saida: &Path) -> R<usize> {
    let mut alvo: BTreeMap<String, Vec<String>> = BTreeMap::new(); // nome no jogo → arquivos
    for (t, n) in quais { alvo.entry(if t == "item" { format!("MENU_ItemIcon_{n:05}.png") } else { format!("MENU_MAP_{n:02}.png") }).or_default().push(format!("{t}/{n}.png")); }
    for d in ["item", "local"] { std::fs::create_dir_all(saida.join("icones").join(d))?; }
    let mut folhas: BTreeMap<String, Vec<(String, [u32; 4])>> = BTreeMap::new();
    for f in &j.binder("/menu/hi/01_common.sblytbnd.dcx")?.files {
        let folha = f.name.as_deref().unwrap_or("").rsplit(['\\', '/']).next().unwrap_or("").trim_end_matches(".layout").to_string();
        for l in String::from_utf8_lossy(&f.bytes).lines() {
            let Some(n) = l.split("name=\"").nth(1).and_then(|s| s.split('"').next()) else { continue };
            if let (true, Some(x), Some(y), Some(w), Some(h)) = (alvo.contains_key(n), attr(l, " x"), attr(l, " y"), attr(l, "width"), attr(l, "height")) { folhas.entry(folha.clone()).or_default().push((n.into(), [x, y, w, h])); }
        }
    }
    let p = Package::read(&j.ler("/menu/hi/01_common.tpf.dcx")?)?;
    let feitos: Vec<Result<usize, String>> = std::thread::scope(|s| {
        let hs: Vec<_> = p.textures.iter().filter_map(|t| Some((t, folhas.get(&t.name)?))).map(|(t, rs)| { let alvo = &alvo; s.spawn(move || -> Result<usize, String> {
            let img = dds(&t.dds).map_err(|e| format!("{}: {e}", t.name))?;
            for (n, [x, y, w, h]) in rs {
                let r = image::imageops::crop_imm(&img, *x, *y, *w, *h).to_image();
                let k = 80. / (*w).max(*h) as f32;
                let r = image::imageops::resize(&r, ((*w as f32 * k) as u32).max(1), ((*h as f32 * k) as u32).max(1), image::imageops::FilterType::Triangle);
                for a in &alvo[n] { r.save(saida.join("icones").join(a)).map_err(|e| e.to_string())?; }
            }
            Ok(rs.len())
        }) }).collect();
        hs.into_iter().map(|h| h.join().unwrap_or_else(|_| Err("falha nos ícones".into()))).collect()
    });
    Ok(feitos.into_iter().collect::<Result<Vec<_>, _>>()?.iter().sum())
}
