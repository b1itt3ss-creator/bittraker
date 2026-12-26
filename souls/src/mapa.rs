//! Os desenhos: um por andar de cada área, em azulejos de 256 pontos de seis a oito zooms. A `nitidez` (1 a 4) multiplica os pontos por metro.
//! As coordenadas do mundo.json não mudam com ela: só o desenho fica mais fino.
use crate::planta::{PASSO, Planta};
use crate::{Fonte, R, desenho, nav};
use desenho::FUNDO;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, atomic::{AtomicUsize, Ordering::Relaxed}};

const L: usize = 256;
type Folhas = BTreeMap<(usize, usize), Vec<u8>>;

/// Os zooms de cada nitidez: o mais grosso cobre sempre o mesmo pedaço do mundo. O programa e o overlay fazem a mesma conta.
fn niveis(nitidez: usize) -> usize { 6 + nitidez.next_power_of_two().ilog2() as usize }

/// Desenha todos os andares de uma área e devolve os azulejos de cada um.
pub fn gravar(j: &impl Fonte, i: usize, mut p: Planta, saida: &Path, nitidez: usize, anda: &(dyn Fn(f64) + Sync)) -> R<serde_json::Map<String, serde_json::Value>> {
    let c = match p.cena.take() { Some(c) => c, None => j.cena(i)? };
    let (w, h) = p.tamanho();
    let mut tem = serde_json::Map::new();
    let parte = 1. / p.andares.len() as f64;
    for (n, k) in &p.andares {
        let dir = saida.join(if *k == 0 { format!("mapa/{i}") } else { format!("mapa/{i}a{k}") });
        for z in 0..niveis(nitidez) { std::fs::create_dir_all(dir.join(z.to_string()))?; }
        let (ch, vale) = nav::chao_do(&p.fase.faces, &p.niveis, *n, p.r[0], p.r[1], PASSO / 2., w * 2, h * 2, 5.);
        // Pinta no dobro do tamanho e reduz, para as linhas finas ficarem inteiras.
        let v = desenho::Vista { x: p.r[0], y: p.r[1], passo: PASSO / 2. / nitidez as f32, w: w * 2 * nitidez, h: h * 2 * nitidez, chao: Some(&ch), vale: Some(&vale), junta: nitidez };
        // Cada bloco dá um número inteiro de azulejos, gravados ali mesmo.
        let lado = L * 2 * nitidez.next_power_of_two().max(2) / 2;
        let quantos = (v.w.div_ceil(lado) * v.h.div_ceil(lado)) as f64;
        let feitos = AtomicUsize::new(0);
        let (acima, tem_aqui, erro) = (Mutex::new(Folhas::new()), Mutex::new(vec![]), Mutex::new(None));
        desenho::blocos(&c, &v, lado, &|bx, by, o, _| {
            let (o, m, _) = desenho::metade(o, lado, lado);
            for ty in 0..m / L { for tx in 0..m / L {
                let mut t = vec![0; L * L * 3];
                for y in 0..L { let d = ((ty * L + y) * m + tx * L) * 3; t[y * L * 3..(y + 1) * L * 3].copy_from_slice(&o[d..d + L * 3]); }
                if t.chunks_exact(3).all(|p| p == FUNDO) { continue; }
                let (x, y) = (bx / 2 / L + tx, by / 2 / L + ty);
                if let Err(e) = grava(&dir.join(format!("0/{x}_{y}.jpg")), &t) { *erro.lock().unwrap() = Some(e.to_string()); }
                encolhe(&mut acima.lock().unwrap(), x, y, &t);
                tem_aqui.lock().unwrap().push((x, y));
            } }
            feitos.fetch_add(1, Relaxed);
            anda(parte * 0.9 / quantos);
        });
        if let Some(e) = erro.into_inner().unwrap() { return Err(e.into()); }
        sobe(acima.into_inner().unwrap(), 1..niveis(nitidez), &dir)?;
        let mut l = tem_aqui.into_inner().unwrap();
        l.sort();
        tem.insert(k.to_string(), serde_json::json!(l));
        // Os blocos vazios não foram contados.
        anda(parte * (1. - 0.9 * feitos.into_inner() as f64 / quantos));
    }
    Ok(tem)
}
fn grava(f: &Path, o: &[u8]) -> R<()> {
    let mut v = Vec::with_capacity(24_000);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut v, 82).encode(o, L as u32, L as u32, image::ExtendedColorType::Rgb8)?;
    Ok(std::fs::write(f, v)?)
}
/// Põe um azulejo, na metade do tamanho, no lugar dele no zoom de cima.
fn encolhe(acima: &mut Folhas, x: usize, y: usize, t: &[u8]) {
    let d = acima.entry((x / 2, y / 2)).or_insert_with(|| FUNDO.repeat(L * L));
    for q in 0..L / 2 { for p in 0..L / 2 { for c in 0..3 {
        let i = (q * 2 * L + p * 2) * 3 + c;
        d[((q + y % 2 * L / 2) * L + p + x % 2 * L / 2) * 3 + c] = ((t[i] as u32 + t[i + 3] as u32 + t[i + L * 3] as u32 + t[i + L * 3 + 3] as u32 + 2) / 4) as u8;
    } } }
}
fn sobe(mut n: Folhas, zooms: std::ops::Range<usize>, dir: &Path) -> R<()> {
    for z in zooms {
        let mut acima = Folhas::new();
        for ((x, y), t) in &n { grava(&dir.join(format!("{z}/{x}_{y}.jpg")), t)?; encolhe(&mut acima, *x, *y, t); }
        n = acima;
    }
    Ok(())
}
