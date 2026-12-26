//! Junta a fase com os modelos dela: triângulos no mundo e a cor de cada material.
use crate::R;
use fromsoft_formats::tpf::Package;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Mutex, atomic::{AtomicUsize, Ordering}};

/// Coordenadas do mapa: leste, sul (para baixo na folha) e altura, em metros.
pub struct Malha { pub v: Vec<[f32; 3]>, pub uv: Vec<[f32; 2]>, pub t: Vec<[u32; 3]>, pub mat: String, pub tex: Option<String>, /** O material não fura onde a imagem é transparente: a transparência dela guarda outra coisa. */ pub opaca: bool }
pub struct Peca { pub modelo: usize, pub m: [[f32; 3]; 4], pub caixa: [[f32; 3]; 2] }
pub struct Cena { pub modelos: Vec<Vec<Malha>>, pub pecas: Vec<Peca>, pub cores: HashMap<String, Pele> }
/// A imagem de um material em vários tamanhos, do maior para o menor.
pub struct Pele { pub niveis: Vec<(usize, Vec<[u8; 4]>)>, pub recorte: bool }

/// O nome de um arquivo, sem a pasta nem o que vem depois do primeiro ponto.
pub fn haste(p: &str) -> String { p.rsplit(['\\', '/']).next().unwrap_or("").split('.').next().unwrap_or("").to_lowercase() }
pub fn paralelo<T: Sync, U: Send>(l: &[T], f: impl Fn(&T) -> U + Sync) -> Vec<U> {
    let (n, r) = (AtomicUsize::new(0), Mutex::new(Vec::with_capacity(l.len())));
    let fios = std::thread::available_parallelism().map_or(4, |n| n.get()).saturating_sub(2).clamp(1, 8);
    std::thread::scope(|s| { for _ in 0..fios { s.spawn(|| loop { let i = n.fetch_add(1, Ordering::Relaxed); let Some(x) = l.get(i) else { break }; let u = f(x); r.lock().unwrap().push((i, u)); }); } });
    let mut r = r.into_inner().unwrap(); r.sort_by_key(|x| x.0); r.into_iter().map(|x| x.1).collect()
}
/// Um ponto do modelo no mundo, já virado para o mapa.
pub fn ponto(m: &[[f32; 3]; 4], p: [f32; 3]) -> [f32; 3] { let q = vetor(m, p); [q[0] + m[3][0], q[1] - m[3][2], q[2] + m[3][1]] }
pub fn vetor(m: &[[f32; 3]; 4], p: [f32; 3]) -> [f32; 3] { let q: [f32; 3] = std::array::from_fn(|e| m[0][e] * p[0] + m[1][e] * p[1] + m[2][e] * p[2]); [q[0], -q[2], q[1]] }

/// Uma peça da fase: o modelo e a posição dele, na matriz do jogo.
pub type Posta = (String, [[f32; 3]; 4]);
/// O que `carrega` devolve de um modelo: as malhas e os pacotes de imagens que vieram junto.
pub type Carga = (Vec<Malha>, Vec<Vec<u8>>);
/// Junta tudo. `texturas` recebe os nomes que faltam e devolve os pacotes em que eles estão.
pub fn montar(usa: Vec<Posta>, carrega: impl Fn(&str) -> R<Carga> + Sync, texturas: impl FnOnce(&BTreeSet<String>) -> R<Vec<Vec<u8>>>) -> R<Cena> {
    let nomes: Vec<&str> = usa.iter().map(|p| p.0.as_str()).collect::<BTreeSet<_>>().into_iter().collect();
    let (erros, soltas) = (Mutex::new(BTreeMap::<String, usize>::new()), Mutex::new(vec![]));
    let modelos = paralelo(&nomes, |n| match carrega(n) {
        Ok((v, t)) => { soltas.lock().unwrap().extend(t); v }
        Err(e) => { let e = e.to_string(); *erros.lock().unwrap().entry(e.split(": ").last().unwrap().chars().take(90).collect()).or_default() += 1; vec![] }
    });
    for (e, n) in erros.lock().unwrap().iter() { eprintln!("{n} modelos: {e}"); }
    let mut pecas = vec![];
    for (n, m) in &usa {
        let k = nomes.binary_search(&n.as_str()).unwrap();
        if modelos[k].is_empty() { continue; }
        let mut cx = [[f32::MAX; 3], [f32::MIN; 3]];
        for v in modelos[k].iter().flat_map(|q| &q.v) { let q = ponto(m, *v); for e in 0..3 { cx[0][e] = cx[0][e].min(q[e]); cx[1][e] = cx[1][e].max(q[e]); } }
        pecas.push(Peca { modelo: k, m: *m, caixa: cx });
    }
    let quer: BTreeSet<String> = modelos.iter().flatten().filter_map(|m| m.tex.clone()).collect();
    let mut pacotes: Vec<Vec<u8>> = soltas.into_inner().unwrap();
    pacotes.extend(texturas(&quer)?);
    let mut cores = HashMap::new();
    for l in paralelo(&pacotes, |b| -> Vec<(String, Pele)> { let Ok(p) = Package::view(b) else { return vec![] }; p.textures.iter().filter(|t| quer.contains(&t.name.to_lowercase())).filter_map(|t| Some((t.name.to_lowercase(), pele(t.dds)?))).collect() }) { cores.extend(l); }
    Ok(Cena { modelos, pecas, cores })
}

const LADO: usize = 128;
/// Abre o DDS no primeiro nível cujo lado menor não passa de `lado`: não precisa abrir a imagem inteira. Devolve o tamanho dele e as cores, em linhas de múltiplos de 4 pontos.
pub fn imagem(d: &[u8], lado: usize) -> Option<(usize, usize, Vec<[u8; 4]>)> {
    let u = |o: usize| Some(u32::from_le_bytes(d.get(o..o + 4)?.try_into().ok()?));
    let (mut h, mut w, mips) = (u(12)? as usize, u(16)? as usize, u(28)?.max(1));
    let (mut o, cod) = match &d[84..88] { b"DX10" => (148, u(128)?), b"DXT1" => (128, 71), b"DXT3" => (128, 74), b"DXT5" => (128, 77), _ => return None };
    let bl = match cod { 70..=72 => 8, 73..=78 | 97..=99 => 16, _ => return None };
    for _ in 1..mips { if w.min(h) <= lado { break; } o += w.div_ceil(4) * h.div_ceil(4) * bl; w = (w / 2).max(1); h = (h / 2).max(1); }
    let (bw, bh) = (w.div_ceil(4), h.div_ceil(4));
    let mut px = vec![0u8; bw * bh * 64];
    for y in 0..bh { for x in 0..bw {
        let s = d.get(o + (y * bw + x) * bl..)?.get(..bl)?;
        let p = &mut px[y * 4 * bw * 16 + x * 16..];
        match cod { 70..=72 => bcdec_rs::bc1(s, p, bw * 16), 73..=75 => bcdec_rs::bc2(s, p, bw * 16), 76..=78 => bcdec_rs::bc3(s, p, bw * 16), _ => bcdec_rs::bc7(s, p, bw * 16) }
    } }
    Some((w, h, px.chunks_exact(4).map(|c| [c[0], c[1], c[2], c[3]]).collect()))
}
fn pele(d: &[u8]) -> Option<Pele> {
    let (w, h, cheia) = imagem(d, LADO)?;
    let media = |b: &[[u8; 4]], l: usize, a: usize, x: usize, y: usize, dx: usize, dy: usize| -> [u8; 4] { let (mut s, mut n) = ([0u32; 4], 0); for q in y..(y + dy).min(a) { for p in x..(x + dx).min(l) { for k in 0..4 { s[k] += b[q * l + p][k] as u32; } n += 1; } } s.map(|v| (v / n.max(1)) as u8) };
    let mut l = LADO.min(w.next_power_of_two()).min(h.next_power_of_two());
    let mut atual: Vec<[u8; 4]> = (0..l * l).map(|i| media(&cheia, w.div_ceil(4) * 4, h.div_ceil(4) * 4, i % l * w / l, i / l * h / l, (w / l).max(1), (h / l).max(1))).collect();
    let recorte = atual.iter().filter(|p| p[3] < 90).count() * 50 > atual.len();
    let mut niveis = vec![];
    loop { niveis.push((l, atual.clone())); if l == 1 { break; } let m = l / 2; atual = (0..m * m).map(|i| media(&atual, l, l, i % m * 2, i / m * 2, 2, 2)).collect(); l = m; }
    Some(Pele { niveis, recorte })
}
