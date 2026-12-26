//! Pinta a cena vista de cima. Cada ponto da folha pode ter o seu próprio corte: o teto acompanha o chão, inclusive em rampas e escadas.
use crate::cena::{Cena, Malha, Pele, Peca, ponto};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

pub const FUNDO: [u8; 3] = [11, 12, 17];
const PAREDE: [f32; 3] = [58.0, 62.0, 74.0];
const CINZA: [u8; 4] = [112, 110, 106, 255];
const B: usize = 512;

pub struct Vista<'a> { /** Canto da folha no mundo. */ pub x: f32, pub y: f32, /** Metros por ponto. */ pub passo: f32, pub w: usize, pub h: usize, /** Altura do chão em cada ponto; sem ela, nada é cortado. */ pub chao: Option<&'a [f32]>, /** Os pontos deste nível; o resto aparece apagado. */ pub vale: Option<&'a [bool]>, /** Quantos pontos do desenho, de cada lado, cabem num ponto do chão: ele não precisa da mesma nitidez. */ pub junta: usize }

fn some(m: &str) -> bool { ["nolight", "sky", "cloud", "fog", "godray", "lightshaft", "_add", "glow", "shadow", "flare", "invisible"].iter().any(|k| m.contains(k)) }

/// Pinta em blocos quadrados de `lado` pontos, vários ao mesmo tempo, e entrega cada um: canto, cores e a altura do que ficou por cima.
/// Bloco sem nada desenhado não é entregue. A folha inteira nunca fica na memória.
pub fn blocos(c: &Cena, v: &Vista, lado: usize, entrega: &(dyn Fn(usize, usize, &mut [u8], &[f32]) + Sync)) {
    let (nx, ny) = (v.w.div_ceil(lado), v.h.div_ceil(lado));
    let n = AtomicUsize::new(0);
    let fios = std::thread::available_parallelism().map_or(4, |n| n.get()).saturating_sub(2).max(1);
    std::thread::scope(|s| { for _ in 0..fios { s.spawn(|| {
        let (mut o, mut z) = (vec![0u8; lado * lado * 3], vec![f32::MIN; lado * lado]);
        loop {
            let q = n.fetch_add(1, Ordering::Relaxed); if q >= nx * ny { break; }
            let (bx, by) = (q % nx * lado, q / nx * lado);
            z.fill(f32::MIN); for p in o.chunks_exact_mut(3) { p.copy_from_slice(&FUNDO); }
            if !bloco(c, v, bx, by, lado, &mut z, &mut o) { continue; }
            if let Some(vale) = v.vale {
                let wc = v.w.div_ceil(v.junta);
                for y in 0..lado.min(v.h - by) { for x in 0..lado.min(v.w - bx) { if !vale[(by + y) / v.junta * wc + (bx + x) / v.junta] { let k = (y * lado + x) * 3; for (p, f) in o[k..k + 3].iter_mut().zip(FUNDO) { *p = (f as f32 + (*p as f32 - f as f32) * 0.4).max(0.) as u8; } } } }
            }
            entrega(bx, by, &mut o, &z);
        }
    }); } });
}
/// Devolve as cores e a altura do que ficou por cima, da folha inteira.
pub fn pinta(c: &Cena, v: &Vista) -> (Vec<u8>, Vec<f32>) {
    let feito = Mutex::new((FUNDO.repeat(v.w * v.h), vec![f32::MIN; v.w * v.h]));
    blocos(c, v, B, &|bx, by, o, z| {
        let mut f = feito.lock().unwrap();
        for y in 0..B.min(v.h - by) { let l = B.min(v.w - bx); let d = (by + y) * v.w + bx; f.0[d * 3..(d + l) * 3].copy_from_slice(&o[y * B * 3..(y * B + l) * 3]); f.1[d..d + l].copy_from_slice(&z[y * B..y * B + l]); }
    });
    feito.into_inner().unwrap()
}
fn bloco(c: &Cena, v: &Vista, bx: usize, by: usize, lado: usize, z: &mut [f32], o: &mut [u8]) -> bool {
    let (x0, y0, l) = (v.x + bx as f32 * v.passo, v.y + by as f32 * v.passo, lado as f32 * v.passo);
    // O corte deste bloco, com a borda das folhas sem chão.
    let wc = v.w.div_ceil(v.junta);
    let chao: Option<Vec<f32>> = v.chao.map(|h| (0..lado * lado).map(|i| { let (x, y) = (bx + i % lado, by + i / lado); if x < v.w && y < v.h { h[y / v.junta * wc + x / v.junta] } else { f32::NAN } }).collect());
    // Sem chão não há o que pintar; com ele, as peças acima do corte ou muito abaixo nem são abertas.
    let faixa = chao.as_ref().map(|c| c.iter().filter(|h| !h.is_nan()).fold((f32::MAX, f32::MIN), |a, h| (a.0.min(*h), a.1.max(*h))));
    if faixa.is_some_and(|f| f.0 > f.1) { return false; }
    let (baixo, alto) = faixa.map_or((f32::MIN, f32::MAX), |f| (f.0 - 30., f.1 + 2.2));
    let mut quais: Vec<&Peca> = c.pecas.iter().filter(|p| p.caixa[0][0] <= x0 + l && p.caixa[1][0] >= x0 && p.caixa[0][1] <= y0 + l && p.caixa[1][1] >= y0 && p.caixa[0][2] <= alto && p.caixa[1][2] >= baixo).collect();
    quais.sort_by(|a, b| b.caixa[1][2].total_cmp(&a.caixa[1][2]));
    for p in quais { for m in &c.modelos[p.modelo] {
        if some(&m.mat) { continue; }
        malha(m, p, m.tex.as_ref().and_then(|t| c.cores.get(t)), x0, y0, v.passo, lado, chao.as_deref(), z, o);
    } }
    true
}
#[allow(clippy::too_many_arguments)]
fn malha(m: &Malha, p: &Peca, pele: Option<&Pele>, x0: f32, y0: f32, passo: f32, lado: usize, chao: Option<&[f32]>, z: &mut [f32], o: &mut [u8]) {
    let w: Vec<[f32; 3]> = m.v.iter().map(|q| { let q = ponto(&p.m, *q); [(q[0] - x0) / passo, (q[1] - y0) / passo, q[2]] }).collect();
    // O jogo gira as faces sempre no mesmo sentido; uma peça espelhada inverte. As normais não servem: nos terrenos elas vêm ao contrário.
    let sentido = { let a = &p.m; let d = a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0]) + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]); if d < 0. { 1. } else { -1. } };
    let agua = m.mat.contains("water");
    let recorte = !m.opaca && pele.is_some_and(|p| p.recorte);
    for t in &m.t {
        let i = t.map(|i| i as usize);
        let [a, b, c] = i.map(|i| w[i]);
        let l = lado as f32;
        let (mx, my) = ((a[0].min(b[0]).min(c[0]), a[0].max(b[0]).max(c[0])), (a[1].min(b[1]).min(c[1]), a[1].max(b[1]).max(c[1])));
        if mx.1 < 0. || my.1 < 0. || mx.0 >= l || my.0 >= l { continue; }
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area.abs() < 1e-5 { continue; }
        let (u, v) = ([(b[0] - a[0]) * passo, (b[1] - a[1]) * passo, b[2] - a[2]], [(c[0] - a[0]) * passo, (c[1] - a[1]) * passo, c[2] - a[2]]);
        let mut n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let k = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-9);
        n = n.map(|x| x * sentido / k);
        // Folha, capim e entulho são planos soltos: valem dos dois lados.
        let frente = n[2] > 0. || recorte;
        if !frente && chao.is_none() { continue; }
        let luz = 0.45 + 0.6 * (n[0] * -0.4 + n[1] * -0.5 + n[2].abs() * 0.77).max(0.);
        let uv = i.map(|i| m.uv[i]);
        let nivel = pele.map(|p| { let ta = ((uv[1][0] - uv[0][0]) * (uv[2][1] - uv[0][1]) - (uv[1][1] - uv[0][1]) * (uv[2][0] - uv[0][0])).abs(); &p.niveis[(((ta / area.abs()).sqrt() * p.niveis[0].0 as f32).max(1.).log2().round() as usize).min(p.niveis.len() - 1)] });
        let e = 1. / area;
        for y in my.0.max(0.) as usize..=my.1.min(l - 1.) as usize {
            let py = y as f32 + 0.5;
            let linha = |px: f32| { let wb = ((px - a[0]) * (c[1] - a[1]) - (py - a[1]) * (c[0] - a[0])) * e; let wc = ((b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0])) * e; [1. - wb - wc, wb, wc] };
            for x in mx.0.max(0.) as usize..=mx.1.min(l - 1.) as usize {
                let [wa, wb, wc] = linha(x as f32 + 0.5);
                if wa < -1e-4 || wb < -1e-4 || wc < -1e-4 { continue; }
                let h = a[2] * wa + b[2] * wb + c[2] * wc;
                let k = y * lado + x;
                if h <= z[k] { continue; }
                let mut fundo = 1.;
                if let Some(q) = chao { let q = q[k]; if q.is_nan() || h > q + 2.2 || h < q - 30. { continue; } if !frente && h < q - 0.5 { continue; } fundo = 1. / (1. + (q - h - 1.).max(0.) / 7.); }
                let cor = if !frente { PAREDE } else {
                    let t = if agua { [52, 78, 92, 255] } else { nivel.map_or(CINZA, |(l, px)| { let f = |q: f32| ((q - q.floor()) * *l as f32) as usize % l; px[f(uv[0][1] * wa + uv[1][1] * wb + uv[2][1] * wc) * l + f(uv[0][0] * wa + uv[1][0] * wb + uv[2][0] * wc)] }) };
                    if recorte && t[3] < 100 { continue; }
                    std::array::from_fn(|i| brilho((t[i] as f32 / 255.).powf(0.72) * 255. * luz) * fundo + FUNDO[i] as f32 * (1. - fundo))
                };
                z[k] = h;
                for i in 0..3 { o[k * 3 + i] = cor[i] as u8; }
            }
        }
    }
}
/// Segura o branco: a neve não pode apagar os pinos.
fn brilho(v: f32) -> f32 { if v < 130. { v } else { 130. + 75. * (1. - (-(v - 130.) / 75.).exp()) } }
/// Junta cada 2 por 2 pontos: as bordas ficam lisas.
pub fn metade(o: &[u8], w: usize, h: usize) -> (Vec<u8>, usize, usize) {
    let (a, b) = (w / 2, h / 2);
    let mut r = vec![0; a * b * 3];
    for y in 0..b { for x in 0..a { for k in 0..3 { let i = (y * 2 * w + x * 2) * 3 + k; r[(y * a + x) * 3 + k] = ((o[i] as u32 + o[i + 3] as u32 + o[i + w * 3] as u32 + o[i + w * 3 + 3] as u32) / 4) as u8; } } }
    (r, a, b)
}
