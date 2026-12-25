//! Azulejos do mapa e ícones dos itens, tirados das texturas do jogo.
use idioma::tr;
use crate::jogo::Jogo;
use crate::mundo::{Camada, Mapa, ESCALA};
use larian::vt::{Blocos, Vt};
use larian::{Lsf, Pak};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

const L: usize = 256;
/// Cor onde a região não tem mapa. É a mesma do fundo da tela (ver mundo.js).
const FUNDO: [u8; 3] = [11, 12, 17];
/// Níveis de zoom: o 0 é o tamanho cheio, cada um depois tem metade do anterior.
const NIVEIS: usize = 6;

struct Imagem { b: Blocos, x: i32, y: i32, andar: i32, predio: String }
impl Imagem {
    /// Desenha por cima do azulejo que começa em (tx, ty). Devolve se pintou algo.
    fn pinta(&self, tx: i32, ty: i32, o: &mut [u8]) -> bool {
        let (w, h) = (self.b.largura.div_ceil(4), self.b.altura.div_ceil(4));
        let (x0, y0) = ((tx - self.x).div_euclid(4).max(0), (ty - self.y).div_euclid(4).max(0));
        let (x1, y1) = ((tx + L as i32 - self.x).div_euclid(4).min(w as i32 - 1), (ty + L as i32 - self.y).div_euclid(4).min(h as i32 - 1));
        let (mut q, mut pintou) = ([0u8; 64], false);
        for by in y0..=y1 { for bx in x0..=x1 {
            let i = (by as usize * w + bx as usize) * 16;
            let Some(b) = self.b.dados.get(i..i + 16) else { continue };
            if self.b.fourcc.starts_with(b"BC7") { bcdec_rs::bc7(b, &mut q, 16) } else { bcdec_rs::bc3(b, &mut q, 16) }
            for (k, p) in q.chunks_exact(4).enumerate() {
                let a = p[3] as u32;
                if a == 0 { continue; }
                let (x, y) = (bx * 4 + (k % 4) as i32 + self.x - tx, by * 4 + (k / 4) as i32 + self.y - ty);
                if x < 0 || y < 0 || x >= L as i32 || y >= L as i32 { continue; }
                pintou |= a > 24;
                let d = (y as usize * L + x as usize) * 3;
                for c in 0..3 { o[d + c] = ((p[c] as u32 * a + o[d + c] as u32 * (255 - a)) / 255) as u8; }
            }
        } }
        pintou
    }
}

struct Texturas { paks: Vec<Pak>, vts: HashMap<char, OnceLock<Option<(usize, Vt)>>>, nomes: HashMap<String, String> }
impl Texturas {
    fn abrir(j: &Jogo, data: &Path) -> Result<Texturas, String> {
        let mut nomes = HashMap::new();
        for n in j.nomes(|n| n.contains("[PAK]_Minimaps/") && n.ends_with(".lsf")) {
            if let Some(l) = j.arq(&n).and_then(|b| Lsf::ler(&b)) { for r in l.todos() { if let (Some(i), Some(g)) = (r.s("ID"), r.s("GTexFileName")) { nomes.insert(i, g); } } }
        }
        if nomes.is_empty() { return Err(tr("Não achei as imagens de mapa do jogo.").into()); }
        let paks = ["VirtualTextures.pak"].iter().filter_map(|n| Pak::abrir(&data.join(n))).collect::<Vec<_>>();
        if paks.is_empty() { return Err(tr("O pacote de texturas não abriu.").into()); }
        Ok(Texturas { paks, vts: "0123456789abcdef".chars().map(|c| (c, OnceLock::new())).collect(), nomes })
    }
    fn tirar(&self, m: &Mapa) -> Option<Blocos> {
        let g = self.nomes.get(&m.textura)?;
        let c = g.chars().next()?;
        let (p, v) = self.vts.get(&c)?.get_or_init(|| self.paks.iter().enumerate().find_map(|(i, p)| Some((i, Vt::abrir(p, &format!("Generated/Public/VirtualTextures/Albedo_Normal_Physical_{c}.gts"))?)))).as_ref()?;
        v.tirar(&self.paks[*p], g, 1, 0)
    }
}

fn grava(f: &Path, o: &[u8]) -> Result<(), String> {
    let mut v = Vec::with_capacity(24_000);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut v, 82).encode(o, L as u32, L as u32, image::ExtendedColorType::Rgb8).map_err(|e| e.to_string())?;
    std::fs::write(f, v).map_err(|e| e.to_string())
}
fn metade(o: &[u8], d: &mut [u8], qx: usize, qy: usize) {
    for y in 0..L / 2 { for x in 0..L / 2 { for c in 0..3 {
        let i = (y * 2 * L + x * 2) * 3 + c;
        d[((y + qy * L / 2) * L + x + qx * L / 2) * 3 + c] = ((o[i] as u32 + o[i + 3] as u32 + o[i + L * 3] as u32 + o[i + L * 3 + 3] as u32 + 2) / 4) as u8;
    } } }
}
fn vazio() -> Vec<u8> { FUNDO.repeat(L * L) }

type Niveis = Vec<BTreeMap<(i32, i32), Vec<u8>>>;
/// Uma pasta de azulejos. `so` limita aos lugares em que há construção e `sob` é o térreo já reduzido, que completa os azulejos do andar nos zooms afastados.
fn piramide(dir: &Path, w: i32, h: i32, so: Option<&HashSet<(i32, i32)>>, sob: Option<&Niveis>, pinta: impl Fn(i32, i32, &mut [u8]) -> bool) -> Result<Niveis, String> {
    let mut niveis: Niveis = vec![BTreeMap::new(); NIVEIS + 1];
    let novo = |z: usize, p: (i32, i32)| sob.and_then(|s| s[z].get(&p).cloned()).unwrap_or_else(vazio);
    let (nx, ny) = ((w + L as i32 - 1) / L as i32, (h + L as i32 - 1) / L as i32);
    for z in 0..NIVEIS { std::fs::create_dir_all(dir.join(z.to_string())).map_err(|e| e.to_string())?; }
    for y in 0..ny { for x in 0..nx {
        if so.is_some_and(|s| !s.contains(&(x, y))) { continue; }
        let mut o = vazio();
        if !pinta(x * L as i32, y * L as i32, &mut o) { continue; }
        grava(&dir.join(format!("0/{x}_{y}.jpg")), &o)?;
        metade(&o, niveis[1].entry((x / 2, y / 2)).or_insert_with(|| novo(1, (x / 2, y / 2))), (x % 2) as usize, (y % 2) as usize);
    } }
    for z in 1..NIVEIS {
        let (a, b) = niveis.split_at_mut(z + 1);
        for ((x, y), o) in &a[z] { grava(&dir.join(format!("{z}/{x}_{y}.jpg")), o)?; metade(o, b[0].entry((x / 2, y / 2)).or_insert_with(|| novo(z + 1, (x / 2, y / 2))), (x % 2) as usize, (y % 2) as usize); }
    }
    Ok(niveis)
}

/// Grava `mapa/<camada>/<zoom>/x_y.jpg` e, por andar, `mapa/<camada>a<andar>/…`. Devolve os azulejos cheios de cada andar.
pub fn gravar(j: &Jogo, data: &Path, camadas: &[Camada], saida: &Path) -> Result<Vec<BTreeMap<i32, Vec<(i32, i32)>>>, String> {
    let t = Texturas::abrir(j, data)?;
    let (n, saidas, erro) = (AtomicUsize::new(0), Mutex::new(vec![BTreeMap::new(); camadas.len()]), Mutex::new(None));
    // As maiores primeiro, para as linhas de execução terminarem juntas.
    let mut ordem: Vec<usize> = (0..camadas.len()).collect();
    ordem.sort_by_key(|i| std::cmp::Reverse((camadas[*i].base.l * camadas[*i].base.a) as i64));
    let uma = |i: usize| -> Result<(), String> {
        let c = &camadas[i];
        let (w, h) = ((c.base.l * ESCALA).round() as i32, (c.base.a * ESCALA).round() as i32);
        let abre = |m: &Mapa| Some(Imagem { b: t.tirar(m)?, x: ((m.x - m.l / 2.0 - c.base.x + c.base.l / 2.0) * ESCALA).round() as i32, y: ((c.base.z + c.base.a / 2.0 - m.z - m.a / 2.0) * ESCALA).round() as i32, andar: m.andar, predio: m.predio.clone() });
        let base = abre(&c.base).ok_or_else(|| format!("Falta a imagem do mapa {} ({}).", c.nome, c.base.textura))?;
        let chao = piramide(&saida.join(format!("mapa/{i}")), w, h, None, None, |x, y, o| base.pinta(x, y, o))?;
        let andares: Vec<Imagem> = c.andares.iter().filter_map(abre).collect();
        let mut feitos = BTreeMap::new();
        for f in andares.iter().map(|a| a.andar).collect::<BTreeSet<_>>() {
            // De cada construção vale o andar mais alto até este; no subsolo, só o próprio.
            let mut dono: HashMap<&str, i32> = HashMap::new();
            for a in andares.iter().filter(|a| if f < 0 { a.andar == f } else { (0..=f).contains(&a.andar) }) { let e = dono.entry(&a.predio).or_insert(a.andar); *e = (*e).max(a.andar); }
            let usa: Vec<&Imagem> = andares.iter().filter(|a| dono.get(a.predio.as_str()) == Some(&a.andar)).collect();
            let mut so = HashSet::new();
            for a in &usa { for y in a.y.max(0) / L as i32..=(a.y + a.b.altura as i32 - 1).min(h - 1) / L as i32 { for x in a.x.max(0) / L as i32..=(a.x + a.b.largura as i32 - 1).min(w - 1) / L as i32 { so.insert((x, y)); } } }
            let tem = Mutex::new(vec![]);
            piramide(&saida.join(format!("mapa/{i}a{f}")), w, h, Some(&so), Some(&chao), |x, y, o| {
                base.pinta(x, y, o);
                let mut p = false; for a in &usa { p |= a.pinta(x, y, o); }
                if p { tem.lock().unwrap().push((x / L as i32, y / L as i32)); }
                p
            })?;
            feitos.insert(f, tem.into_inner().unwrap());
        }
        saidas.lock().unwrap()[i] = feitos;
        Ok(())
    };
    let linhas = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 8) - 1;
    std::thread::scope(|s| { for _ in 0..linhas { s.spawn(|| loop {
        let Some(i) = ordem.get(n.fetch_add(1, Ordering::Relaxed)) else { break };
        if let Err(e) = uma(*i) { *erro.lock().unwrap() = Some(e); break; }
    }); } });
    match erro.into_inner().unwrap() { Some(e) => Err(e), None => Ok(saidas.into_inner().unwrap()) }
}

/// Ícones dos itens, um PNG de 128 px por número.
pub fn icones(j: &Jogo, nomes: &[String], saida: &Path) -> Result<usize, String> {
    let d = saida.join("icones/item");
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let pastas = ["Public/Game/GUI/Assets/Tooltips/ItemIcons", "Mods/GustavX/GUI/Assets/Tooltips/ItemIcons", "Public/Game/GUI/Assets/ControllerUIIcons/items_png"];
    let (n, faltam) = (AtomicUsize::new(0), AtomicUsize::new(0));
    std::thread::scope(|s| { for _ in 0..4 { s.spawn(|| loop {
        let i = n.fetch_add(1, Ordering::Relaxed);
        let Some(nome) = nomes.get(i) else { break };
        let ok = pastas.iter().find_map(|p| j.arq(&format!("{p}/{nome}.DDS"))).and_then(|b| dds(&b)).is_some_and(|m| image::imageops::thumbnail(&m, 128, 128).save(d.join(format!("{i}.png"))).is_ok());
        if !ok { faltam.fetch_add(1, Ordering::Relaxed); }
    }); } });
    Ok(faltam.into_inner())
}
fn dds(b: &[u8]) -> Option<image::RgbaImage> {
    let u = |o: usize| Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?) as usize);
    let (h, w) = (u(12)?, u(16)?);
    if b.get(..4)? != b"DDS " || w > 4096 || h > 4096 { return None; }
    let (ini, bc7) = match b.get(84..88)? { b"DX10" => (148, matches!(u(128)?, 97..=99)), b"DXT5" => (128, false), _ => return None };
    let (bw, bh) = (w.div_ceil(4), h.div_ceil(4));
    let mut o = vec![0u8; bw * bh * 64];
    for (k, q) in b.get(ini..ini + bw * bh * 16)?.chunks_exact(16).enumerate() {
        let i = (k / bw * bw * 16 + k % bw * 4) * 4;
        if bc7 { bcdec_rs::bc7(q, &mut o[i..], bw * 16) } else { bcdec_rs::bc3(q, &mut o[i..], bw * 16) }
    }
    let m = image::RgbaImage::from_raw(bw as u32 * 4, bh as u32 * 4, o)?;
    Some(image::imageops::crop_imm(&m, 0, 0, w as u32, h as u32).to_image())
}
