//! Figuras dos itens, recortadas das folhas de ícones do jogo.
use red::{Loja, textura};
use std::collections::BTreeMap;
use std::path::Path;

/// `(nome do arquivo, folha, parte)`. Devolve os que saíram.
pub fn gravar(l: &Loja, lista: &BTreeMap<String, (u64, String)>, saida: &Path) -> Result<Vec<String>, String> {
    let dir = saida.join("icones/item");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut por = BTreeMap::<u64, Vec<(&String, &String)>>::new();
    for (n, (f, p)) in lista { por.entry(*f).or_default().push((n, p)); }
    let folhas: Vec<_> = por.into_iter().collect();
    let feitos = std::sync::Mutex::new(vec![]);
    let i = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| for _ in 0..6 { s.spawn(|| while let Some((f, ps)) = folhas.get(i.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
        let Some(r) = l.por_hash(*f) else { continue };
        let o = r.obj(0);
        for s in o.g("slots").l() {
            let mut img = None;
            for q in s.g("parts").l() {
                // Itens diferentes podem ter a mesma figura.
                let donos: Vec<_> = ps.iter().filter(|p| p.1.as_str() == q.g("partName").s() && !feitos.lock().unwrap().contains(p.0)).collect();
                if donos.is_empty() { continue; }
                if img.is_none() { match textura::abrir(l, s.g("texture").s()) { Ok(t) => img = Some(t), Err(_) => break } }
                let (t, c) = (img.as_ref().unwrap(), q.g("clippingRectInUVCoords"));
                let k = |n: &str, z: usize| (c.g(n).n() * z as f64).round() as usize;
                let (x, y) = (k("Left", t.w), k("Top", t.h));
                let (w, h) = (k("Right", t.w).min(t.w).saturating_sub(x), k("Bottom", t.h).min(t.h).saturating_sub(y));
                if w < 4 || h < 4 { continue; }
                let e = (w.max(h) as f64 / 150.0).max(1.0);
                let (lw, lh) = ((w as f64 / e) as usize, (h as f64 / e) as usize);
                // Média dos pontos cobertos, com a cor pesada pela transparência. A folha é guardada de baixo para cima.
                let mut o = Vec::with_capacity(lw * lh * 4);
                for v in 0..lh { for u in 0..lw {
                    let (x0, x1) = (x + (u as f64 * e) as usize, x + (((u + 1) as f64 * e) as usize).min(w));
                    let (y0, y1) = (y + (v as f64 * e) as usize, y + (((v + 1) as f64 * e) as usize).min(h));
                    let (mut a, mut c, mut n) = (0u32, [0u32; 3], 0u32);
                    for yy in y0..y1.max(y0 + 1) { for xx in x0..x1.max(x0 + 1) { let p = t.em(xx.min(t.w - 1), t.h - 1 - yy.min(t.h - 1)); a += p[3] as u32; n += 1; for i in 0..3 { c[i] += p[i] as u32 * p[3] as u32; } } }
                    o.extend(c.map(|c| (c / a.max(1)) as u8)); o.push((a / n) as u8);
                } }
                if o.chunks(4).all(|p| p[3] < 8) { continue; }
                for (n, _) in donos { if image::save_buffer(dir.join(format!("{n}.png")), &o, lw as u32, lh as u32, image::ExtendedColorType::Rgba8).is_ok() { feitos.lock().unwrap().push((*n).clone()); } }
            }
            if ps.iter().all(|p| feitos.lock().unwrap().contains(p.0)) { break; }
        }
    }); });
    Ok(feitos.into_inner().unwrap())
}
