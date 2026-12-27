//! Do que há na cena para pontos coloridos, com altura e sombra.
use crate::cena::{Tipo, Tri};

pub struct Quadro { pub n: usize, z: Vec<f32>, t: Vec<u8>, luz: Vec<f32> }
/// Pinta um quadrado de `n` pontos por lado a partir de `(x0, y1)`, com o norte para cima. `m` é metros por ponto.
pub fn pinta(tris: &[&Tri], x0: f64, y1: f64, m: f64, n: usize) -> Quadro {
    let mut q = Quadro { n, z: vec![-1e9; n * n], t: vec![255; n * n], luz: vec![1.0; n * n] };
    for t in tris {
        let p: [[f64; 3]; 3] = t.p.map(|v| [(v[0] as f64 - x0) / m - 0.5, (y1 - v[1] as f64) / m - 0.5, v[2] as f64]);
        let (ax, ay) = (p[1][0] - p[0][0], p[1][1] - p[0][1]);
        let (bx, by) = (p[2][0] - p[0][0], p[2][1] - p[0][1]);
        let d = ax * by - ay * bx;
        if d.abs() < 1e-9 { continue; }
        let l = |i: usize, f: fn(f64, f64) -> f64| f(f(p[0][i], p[1][i]), p[2][i]);
        let (xa, xb) = (l(0, f64::min).ceil().max(0.0) as usize, l(0, f64::max).floor().min(n as f64 - 1.0));
        let (ya, yb) = (l(1, f64::min).ceil().max(0.0) as usize, l(1, f64::max).floor().min(n as f64 - 1.0));
        if xb < 0.0 || yb < 0.0 { continue; }
        // A inclinação decide a luz: noroeste claro.
        let (za, zb) = (p[1][2] - p[0][2], p[2][2] - p[0][2]);
        let (gx, gy) = ((za * by - zb * ay) / d / m, (zb * ax - za * bx) / d / m);
        let luz = ((gx * 0.6 + gy * 0.6 + 1.0) / (1.0 + gx * gx + gy * gy).sqrt()).clamp(0.35, 1.5) as f32;
        // Ruas ficam um pouco acima do chão para não sumirem nele.
        let sobe = match t.t { Tipo::Rua => 1.5, Tipo::Beira => 1.6, Tipo::Metro => 2.0, _ => 0.0 };
        for y in ya..=yb as usize { for x in xa..=xb as usize {
            let (dx, dy) = (x as f64 - p[0][0], y as f64 - p[0][1]);
            let (u, v) = ((dx * by - dy * bx) / d, (dy * ax - dx * ay) / d);
            if u < -1e-6 || v < -1e-6 || u + v > 1.000001 { continue; }
            let z = (p[0][2] + u * za + v * zb + sobe) as f32;
            let i = y * n + x;
            if z > q.z[i] { q.z[i] = z; q.t[i] = t.t as u8; q.luz[i] = luz; }
        } }
    }
    q
}
fn mistura(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] { let t = t.clamp(0.0, 1.0); std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t) }
/// A cor de cada ponto. `m` é metros por ponto; `borda` é a faixa que só serve de vizinhança.
pub fn cores(q: &Quadro, m: f64, borda: usize) -> Vec<u8> {
    let (n, l) = (q.n, q.n - borda * 2);
    let mut o = vec![0u8; l * l * 3];
    let passos: Vec<(usize, f32)> = (1..=14).map(|k| ((k as f64 * 5.0 / m / 1.41).round().max(k as f64 * 0.5) as usize, k as f32 * 5.0 * 0.9)).filter(|s| s.0 > 0 && s.0 <= borda).collect();
    for y in 0..l { for x in 0..l {
        let (a, b) = (x + borda, y + borda);
        let i = b * n + a;
        let z = q.z[i];
        let c = match q.t[i] {
            0 => mistura([31.0, 33.0, 40.0], [92.0, 84.0, 74.0], (z - 5.0) / 260.0),
            1 => [13.0, 30.0, 44.0],
            2 => [104.0, 110.0, 124.0], 3 => [74.0, 80.0, 94.0], 4 => [198.0, 150.0, 62.0],
            5 => mistura([58.0, 62.0, 74.0], [170.0, 178.0, 196.0], (z / 260.0).max(0.0).sqrt()),
            6 => [176.0, 160.0, 120.0], _ => [13.0, 30.0, 44.0] };
        let mut luz = if q.t[i] == 1 || q.t[i] == 255 { 1.0 } else { q.luz[i] };
        // Sombra: algo mais alto na direção do sol.
        let sombra = passos.iter().filter(|(d, h)| { let j = (b - d) * n + a - d; q.t[j] >= 5 && q.t[j] != 255 && q.z[j] > z + h }).count();
        if sombra > 0 { luz *= 0.62; }
        // Contorno do prédio, onde a altura cai de repente.
        if q.t[i] == 5 { let cai = |j: usize| z - q.z[j] > 2.5; if cai(i - n) || cai(i - 1) { luz *= 1.28; } else if cai(i + n) || cai(i + 1) { luz *= 0.8; } }
        for k in 0..3 { o[(y * l + x) * 3 + k] = (c[k] * luz).clamp(0.0, 255.0) as u8; }
    } }
    o
}

const L: usize = 256;
const NIVEIS: usize = 6;
const AGUA: [u8; 3] = [13, 30, 44];
fn grava(c: &std::path::Path, o: &[u8]) -> Result<(), String> {
    let f = std::fs::File::create(c).map_err(|e| e.to_string())?;
    image::codecs::jpeg::JpegEncoder::new_with_quality(std::io::BufWriter::new(f), 82).encode(o, L as u32, L as u32, image::ExtendedColorType::Rgb8).map_err(|e| e.to_string())
}
/// Todos os azulejos, do mais fino ao mais aberto.
pub fn gravar(l: &red::Loja, saida: &std::path::Path) -> Result<(), String> {
    use std::sync::{Mutex, atomic::{AtomicUsize, Ordering::Relaxed}};
    let f = &crate::dados::FOLHA;
    let tris = crate::cena::ler(l)?;
    let dir = saida.join("mapa/0");
    for z in 0..NIVEIS { std::fs::create_dir_all(dir.join(z.to_string())).map_err(|e| e.to_string())?; }
    // Blocos de 4 por 4 azulejos, com uma borda para a sombra que vem de fora, e cada um só com os triângulos que o tocam.
    const B: usize = 4;
    const ZB: usize = B.ilog2() as usize;
    const BORDA: usize = 120;
    let (nx, ny) = (f.w / L, f.h / L);
    let (bx, by) = (nx.div_ceil(B), ny.div_ceil(B));
    let lado = (B * L) as f64 * f.passo;
    let folga = BORDA as f64 * f.passo;
    let mut por: Vec<Vec<&Tri>> = (0..bx * by).map(|_| vec![]).collect();
    for t in &tris {
        let e = |i: usize, g: fn(f32, f32) -> f32| g(g(t.p[0][i], t.p[1][i]), t.p[2][i]) as f64;
        let c = |v: f64, n: usize| (v / lado).floor().clamp(0.0, n as f64 - 1.0) as usize;
        let (x0, x1, y0, y1) = (e(0, f32::min) - folga - f.x, e(0, f32::max) + folga - f.x, f.y - e(1, f32::max) - folga, f.y - e(1, f32::min) + folga);
        if x1 < 0.0 || y1 < 0.0 || x0 > bx as f64 * lado || y0 > by as f64 * lado { continue; }
        for y in c(y0, by)..=c(y1, by) { for x in c(x0, bx)..=c(x1, bx) { por[y * bx + x].push(t); } }
    }
    let (i, menor, erro) = (AtomicUsize::new(0), Mutex::new(vec![AGUA; (f.w / B) * (f.h / B)].concat()), Mutex::new(None));
    // Só há azulejo onde há cidade: o mar é o fundo da página.
    let cheios = Mutex::new(std::collections::BTreeSet::<(usize, usize)>::new());
    let n = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 12);
    std::thread::scope(|s| for _ in 0..n { s.spawn(|| loop {
        let k = i.fetch_add(1, Relaxed);
        if k >= bx * by { break; }
        let (cx, cy) = (k % bx, k / bx);
        // Desenha com o dobro do tamanho e reduz: bordas lisas.
        let (m, borda) = (f.passo / 2.0, BORDA * 2);
        let t = B * L * 2;
        let q = pinta(&por[k], f.x + cx as f64 * lado - folga, f.y - cy as f64 * lado + folga, m, t + borda * 2);
        let mut o = metade(&cores(&q, m, borda), t);
        drop(q);
        let r = (|| -> Result<(), String> {
            let mut t = B * L;
            let tem: Vec<(usize, usize)> = (0..B * B).map(|k| (k % B, k / B)).filter(|(x, y)| cx * B + x < nx && cy * B + y < ny && (0..L).any(|l| { let i = ((y * L + l) * t + x * L) * 3; o[i..i + L * 3].chunks(3).any(|c| c != AGUA) })).collect();
            if tem.is_empty() { return Ok(()); }
            cheios.lock().unwrap().extend(tem.iter().map(|(x, y)| (cx * B + x, cy * B + y)));
            for z in 0..=ZB {
                let nl = t / L;
                for y in 0..nl { for x in 0..nl {
                    let (ax, ay) = (cx * nl + x, cy * nl + y);
                    if !tem.iter().any(|t| (t.0 >> z, t.1 >> z) == (x, y)) { continue; }
                    let v: Vec<u8> = (0..L).flat_map(|l| { let i = ((y * L + l) * t + x * L) * 3; o[i..i + L * 3].iter().copied() }).collect();
                    grava(&dir.join(format!("{z}/{ax}_{ay}.jpg")), &v)?;
                } }
                if z < ZB { o = metade(&o, t); t /= 2; }
            }
            // O último nível do bloco, inteiro, serve de base para os seguintes.
            let (lw, lh) = (f.w / B, f.h / B);
            let mut g = menor.lock().unwrap();
            for y in 0..L { let (yy, xx) = (cy * L + y, cx * L); if yy < lh && xx < lw { let n = L.min(lw - xx); let i = (yy * lw + xx) * 3; g[i..i + n * 3].copy_from_slice(&o[y * L * 3..(y * L + n) * 3]); } }
            Ok(())
        })();
        if let Err(e) = r { *erro.lock().unwrap() = Some(e); break; }
    }); });
    if let Some(e) = erro.into_inner().unwrap() { return Err(e); }
    let cheios = cheios.into_inner().unwrap();
    let (mut o, mut w, mut h) = (menor.into_inner().unwrap(), f.w / B, f.h / B);
    for z in ZB + 1..NIVEIS {
        let (nw, nh) = (w.div_ceil(2), h.div_ceil(2));
        o = (0..nh).flat_map(|y| (0..nw).flat_map(move |x| [(x * 2, y * 2), (x * 2 + 1, y * 2), (x * 2, y * 2 + 1), (x * 2 + 1, y * 2 + 1)].into_iter().map(|(a, b)| (a, b)).collect::<Vec<_>>()).collect::<Vec<_>>()).collect::<Vec<_>>().chunks(4).flat_map(|c| (0..3).map(|k| (c.iter().map(|(a, b)| if *a < w && *b < h { o[(b * w + a) * 3 + k] as u32 } else { AGUA[k] as u32 }).sum::<u32>() / 4) as u8).collect::<Vec<_>>()).collect();
        (w, h) = (nw, nh);
        for y in 0..h.div_ceil(L) { for x in 0..w.div_ceil(L) {
            if !cheios.iter().any(|c| (c.0 >> z, c.1 >> z) == (x, y)) { continue; }
            let mut v = AGUA.repeat(L * L);
            for l in 0..L.min(h - y * L) { let n = L.min(w - x * L); let i = ((y * L + l) * w + x * L) * 3; v[l * L * 3..(l * L + n) * 3].copy_from_slice(&o[i..i + n * 3]); }
            grava(&dir.join(format!("{z}/{x}_{y}.jpg")), &v)?;
        } }
    }
    std::fs::write(saida.join("andares.json"), serde_json::json!([{ "0": cheios }]).to_string()).map_err(|e| e.to_string())
}
fn metade(o: &[u8], n: usize) -> Vec<u8> {
    let m = n / 2;
    let mut v = Vec::with_capacity(m * m * 3);
    for y in 0..m { for x in 0..m { let i = (y * 2 * n + x * 2) * 3; for k in 0..3 { v.push(((o[i + k] as u32 + o[i + 3 + k] as u32 + o[i + n * 3 + k] as u32 + o[i + n * 3 + 3 + k] as u32 + 2) / 4) as u8); } } }
    v
}
