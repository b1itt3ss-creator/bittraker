//! Desenha um setor visto de cima, com o teto cortado: cada andar é um corte numa altura.
use crate::cena::{Cena, Mat};
use std::collections::HashMap;
use unreal::pacote::Jogo;
use unreal::{malha, textura};

pub const FUNDO: [u8; 3] = [11, 12, 17];
/// O interior de uma parede cortada.
const PAREDE: [f32; 3] = [66.0, 72.0, 88.0];
/// Cada nível de redução de uma textura; o primeiro é o maior.
struct Pele { niveis: Vec<(usize, Vec<[u8; 4]>)>, recorte: bool }
struct Malha { v: Vec<[f32; 3]>, uv: Vec<[f32; 2]>, partes: Vec<(usize, Vec<[u32; 3]>)>, mats: Vec<String>, caixa: [[f32; 3]; 2] }
struct Peca { malha: usize, m: Mat, peles: Vec<Option<usize>>, caixa: [[f64; 3]; 2] }
/// O setor pronto para desenhar.
#[derive(Default)]
pub struct Setor { /** Cubos de 15 m em que o setor tem alguma coisa. */ pub cubos: std::collections::HashSet<[i32; 3]>, /** E aqueles em que há o que fazer: portas, móveis, inimigos. */ vivos: std::collections::HashSet<[i32; 3]>, malhas: Vec<Malha>, peles: Vec<Pele>, pecas: Vec<Peca>, ja: HashMap<String, Option<usize>>, ja_pele: HashMap<String, Option<usize>> }

const LADO: usize = 64;
pub fn cubo(p: [f64; 3]) -> [i32; 3] { p.map(|v| (v / 1500.0).floor() as i32) }
impl Setor {
    /// Um ponto está dentro ou encostado no setor.
    pub fn perto(&self, p: [f64; 3]) -> bool { let c = cubo(p); (-1..=1).any(|x| (-1..=1).any(|y| (-1..=1).any(|z| self.cubos.contains(&[c[0] + x, c[1] + y, c[2] + z])))) }
    fn vivo(&self, p: [f64; 3]) -> bool { let c = cubo(p); (-1..=1).any(|x| (-1..=1).any(|y| self.vivos.contains(&[c[0] + x, c[1] + y, c[2]]))) }
    /// Junta uma cena. Com `perto`, só o que encosta naquele setor.
    pub fn soma(&mut self, j: &Jogo, c: &Cena, perto: bool) {
        let perto = perto.then(|| Setor { cubos: self.cubos.clone(), ..Default::default() }); let perto = perto.as_ref();
        if perto.is_none() { for a in &c.atores { if ["/Nodes/", "/DeployedObjects/", "/Doors/", "/NarrativeNPCs/", "/Spawns/", "/Switches/", "/Special/", "/Triggers/", "/Elevators/"].iter().any(|k| a.classe.contains(k)) { self.vivos.insert(cubo(a.p)); } } }
        for i in &c.inst {
            let k = match self.ja.get(&i.malha) { Some(k) => *k, None => {
                let n = i.malha.rsplit('/').next().unwrap_or("").to_lowercase();
                let k = if n.contains("sky") || n.contains("invisible") || n.contains("cloud") || n.contains("lightbeam") || n.contains("godray") || n.contains("fogsheet") { None } else { malha::ler(j, &i.malha, 3000).ok().filter(|m| !m.v.is_empty()) };
                let k = k.map(|m| { let mut cx = [[f32::MAX; 3], [f32::MIN; 3]]; for v in &m.v { for e in 0..3 { cx[0][e] = cx[0][e].min(v[e]); cx[1][e] = cx[1][e].max(v[e]); } } self.malhas.push(Malha { v: m.v, uv: m.uv, partes: m.partes, mats: m.materiais, caixa: cx }); self.malhas.len() - 1 });
                self.ja.insert(i.malha.clone(), k); k
            } };
            let Some(k) = k else { continue };
            let mats = self.malhas[k].mats.clone();
            let peles = (0..mats.len().max(1)).map(|q| { let m = i.mats.get(q).filter(|m| !m.is_empty()).or_else(|| mats.get(q)).cloned().unwrap_or_default(); self.pele(j, &m) }).collect();
            let c = self.malhas[k].caixa;
            let mut cx = [[f64::MAX; 3], [f64::MIN; 3]];
            for q in 0..8 { let p = i.m.ponto(std::array::from_fn(|e| c[q >> e & 1][e] as f64)); for e in 0..3 { cx[0][e] = cx[0][e].min(p[e]); cx[1][e] = cx[1][e].max(p[e]); } }
            // Cúpulas de céu e planos de fundo.
            if cx[1][0] - cx[0][0] > 60000.0 || cx[1][1] - cx[0][1] > 60000.0 || !cx[0][0].is_finite() { continue; }
            let e = std::array::from_fn(|e| (cx[0][e] + cx[1][e]) / 2.0);
            if perto.is_some_and(|q| !q.perto(e)) { continue; }
            if perto.is_none() { self.cubos.insert(cubo(e)); }
            self.pecas.push(Peca { malha: k, m: i.m, peles, caixa: cx });
        }
        for r in &c.relevo {
            let l = r.n + 1;
            let v: Vec<[f32; 3]> = (0..l * l).map(|i| [(i % l) as f32, (i / l) as f32, r.h[i]]).collect();
            let t = (0..r.n * r.n).flat_map(|i| { let a = (i / r.n * l + i % r.n) as u32; let b = a + l as u32; [[a, b, a + 1], [a + 1, b, b + 1]] }).collect();
            let (lo, hi) = r.h.iter().fold((f32::MAX, f32::MIN), |(a, b), h| (a.min(*h), b.max(*h)));
            let c = [[0.0, 0.0, lo], [r.n as f32, r.n as f32, hi]];
            let mut cx = [[f64::MAX; 3], [f64::MIN; 3]];
            for q in 0..8 { let p = r.m.ponto(std::array::from_fn(|e| c[q >> e & 1][e] as f64)); for e in 0..3 { cx[0][e] = cx[0][e].min(p[e]); cx[1][e] = cx[1][e].max(p[e]); } }
            let pe = self.pele(j, &r.mat);
            self.malhas.push(Malha { v, uv: vec![], partes: vec![(0, t)], mats: vec![], caixa: c });
            self.pecas.push(Peca { malha: self.malhas.len() - 1, m: r.m, peles: vec![pe], caixa: cx });
        }
    }
    /// A cor de um material: a imagem dele, reduzida, e a tinta por cima. Vidro e efeitos ficam de fora.
    fn pele(&mut self, j: &Jogo, nome: &str) -> Option<usize> {
        if let Some(p) = self.ja_pele.get(nome) { return *p; }
        let p = cor(j, nome).map(|p| { self.peles.push(p); self.peles.len() - 1 });
        self.ja_pele.insert(nome.into(), p); p
    }
    /// Quanto há de chão em cada faixa de altura de meio metro, e o retângulo que o setor ocupa.
    pub fn chao(&self) -> (std::collections::BTreeMap<i64, f64>, [f64; 4]) {
        let (mut f, mut xs, mut ys) = (std::collections::BTreeMap::new(), vec![], vec![]);
        for p in &self.pecas {
            let m = &self.malhas[p.malha];
            let w: Vec<[f64; 3]> = m.v.iter().map(|v| p.m.ponto(v.map(|x| x as f64))).collect();
            for t in m.partes.iter().flat_map(|q| &q.1) {
                let [a, b, c] = t.map(|i| w[i as usize]);
                let (u, v) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
                let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
                let ar = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                // Só o que é grande e deitado conta como chão.
                if ar > 20000.0 && n[2].abs() > ar * 0.95 && self.vivo([a[0], a[1], a[2] + 100.0]) { *f.entry((a[2] / 50.0).round() as i64).or_insert(0.0) += ar / 2.0; xs.push((a[0], ar)); ys.push((a[1], ar)); }
            }
        }
        // Descarta o meio por cento de cada ponta: enfeites soltos longe do setor.
        let faixa = |l: &mut Vec<(f64, f64)>| { l.sort_by(|a, b| a.0.total_cmp(&b.0)); let t: f64 = l.iter().map(|x| x.1).sum(); let mut s = 0.0; let mut r = [0.0, 0.0]; for (x, a) in l.iter() { if s <= t * 0.002 { r[0] = *x; } s += a; if s <= t * 0.998 { r[1] = *x; } } r };
        let (x, y) = (faixa(&mut xs), faixa(&mut ys));
        (f, [x[0] - 1000.0, y[0] - 1000.0, x[1] + 1000.0, y[1] + 1000.0])
    }
    /// Pinta um quadrado de `lado` pontos com o canto em `x, y` (do mundo) e tudo acima de `corte` escondido. Diz quais dos 16 pedaços dele têm alguma coisa.
    pub fn pinta(&self, x: f64, y: f64, passo: f64, corte: f64, chao: f64, lado: usize, o: &mut [u8]) -> [bool; 16] {
        let fim = lado as f64 * passo;
        let mut z = vec![f32::MIN; lado * lado];
        let mut quais: Vec<&Peca> = self.pecas.iter().filter(|p| p.caixa[0][0] <= x + fim && p.caixa[1][0] >= x && p.caixa[0][1] <= y + fim && p.caixa[1][1] >= y && p.caixa[0][2] <= corte && p.caixa[1][2] >= corte - 6000.0).collect();
        // De cima para baixo: o que fica escondido nem é pintado.
        quais.sort_by(|a, b| b.caixa[1][2].min(corte).total_cmp(&a.caixa[1][2].min(corte)));
        for p in quais {
            let m = &self.malhas[p.malha];
            let w: Vec<[f32; 3]> = m.v.iter().map(|v| { let q = p.m.ponto(v.map(|x| x as f64)); [((q[0] - x) / passo) as f32, ((q[1] - y) / passo) as f32, (q[2] - corte) as f32] }).collect();
            let espelho = { let a = &p.m.0; a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0]) + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]) < 0.0 };
            for (q, ts) in &m.partes {
                let Some(pele) = p.peles.get(*q).copied().flatten().map(|i| &self.peles[i]) else { continue };
                for t in ts { tri(t.map(|i| w[i as usize]), t.map(|i| m.uv.get(i as usize).copied().unwrap_or_default()), !m.uv.is_empty(), pele, espelho, (chao - corte) as f32, passo as f32, lado, &mut z, o); }
            }
        }
        let q = lado / 4;
        std::array::from_fn(|k| (0..q).any(|y| z[(k / 4 * q + y) * lado + k % 4 * q..][..q].iter().any(|h| *h > f32::MIN)))
    }
}
#[allow(clippy::too_many_arguments)]
fn tri(p: [[f32; 3]; 3], uv: [[f32; 2]; 3], tem_uv: bool, pele: &Pele, espelho: bool, chao: f32, passo: f32, lado: usize, z: &mut [f32], o: &mut [u8]) {
    let [a, b, c] = p;
    let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
    if area.abs() < 1e-4 || a[2] > 0.0 && b[2] > 0.0 && c[2] > 0.0 { return; }
    let mm = |i: usize| (a[i].min(b[i]).min(c[i]), a[i].max(b[i]).max(c[i]));
    let ((x0, x1), (y0, y1)) = (mm(0), mm(1));
    let l = lado as f32;
    if x1 < 0.0 || y1 < 0.0 || x0 >= l || y0 >= l { return; }
    let (x0, x1, y0, y1) = (x0.max(0.0) as usize, (x1.min(l - 1.0)) as usize, y0.max(0.0) as usize, (y1.min(l - 1.0)) as usize);
    // Na Unreal, com y para baixo na tela, a frente de um triângulo gira num sentido só.
    let frente = (area < 0.0) != espelho;
    let (u, v) = ([(b[0] - a[0]) * passo, (b[1] - a[1]) * passo, b[2] - a[2]], [(c[0] - a[0]) * passo, (c[1] - a[1]) * passo, c[2] - a[2]]);
    let mut n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
    let t = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
    // Visto por trás, o que é fino e deitado é a base de uma parede e serve para desenhá-la; o que é largo é um teto e não pode esconder a sala.
    if !frente && n[2].abs() > t * 0.9 {
        let d = |p: [f32; 3], q: [f32; 3]| ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt() * passo;
        if t / d(a, b).max(d(b, c)).max(d(c, a)) > 90.0 { return; }
    }
    let (teto, piso) = if frente { (0.0, f32::MIN) } else { (chao + 115.0, chao - 160.0) };
    if n[2] < 0.0 { n = n.map(|x| -x); }
    let luz = (0.42 + 0.58 * ((n[0] * -0.35 + n[1] * -0.45 + n[2] * 0.82) / t).max(0.0)).min(1.0);
    let nivel = if tem_uv { let ta = ((uv[1][0] - uv[0][0]) * (uv[2][1] - uv[0][1]) - (uv[1][1] - uv[0][1]) * (uv[2][0] - uv[0][0])).abs(); (((ta / area.abs()).sqrt() * LADO as f32).max(1.0).log2().round() as usize).min(pele.niveis.len() - 1) } else { pele.niveis.len() - 1 };
    let (tl, tx) = &pele.niveis[nivel];
    let (ex, ey) = (1.0 / area, 1.0 / 260.0);
    // Quanto cada peso muda ao andar um ponto para o lado.
    let (db, dc) = ((c[1] - a[1]) * ex, -(b[1] - a[1]) * ex);
    let (dh, da) = (a[2] * (-db - dc) + b[2] * db + c[2] * dc, -db - dc);
    for y in y0..=y1 {
        let (px, py) = (x0 as f32 + 0.5, y as f32 + 0.5);
        let wb = ((px - a[0]) * (c[1] - a[1]) - (py - a[1]) * (c[0] - a[0])) * ex;
        let wc = ((b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0])) * ex;
        let wa = 1.0 - wb - wc;
        // O trecho da linha em que os três pesos são positivos.
        let (mut de, mut ate) = (0f32, (x1 - x0) as f32);
        for (w, d) in [(wa, da), (wb, db), (wc, dc)] { let w = w + 1e-4; if d.abs() < 1e-9 { if w < 0.0 { ate = -1.0; } } else if d > 0.0 { de = de.max(-w / d); } else { ate = ate.min(-w / d); } }
        if ate < de { continue; }
        let h0 = a[2] * wa + b[2] * wb + c[2] * wc;
        let ini = y * lado + x0;
        for q in de.ceil() as usize..=ate.floor() as usize {
            let t = q as f32;
            let h = h0 + dh * t;
            let k = ini + q;
            if h > teto || h <= z[k] || h < piso { continue; }
            let cor = if frente {
                let f = |q: f32| ((q - q.floor()) * *tl as f32) as usize & (tl - 1);
                let (wa, wb, wc) = (wa + da * t, wb + db * t, wc + dc * t);
                let t = tx[f(uv[0][1] * wa + uv[1][1] * wb + uv[2][1] * wc) * tl + f(uv[0][0] * wa + uv[1][0] * wb + uv[2][0] * wc)];
                if pele.recorte && t[3] < 90 { continue; }
                // O que está abaixo do andar escurece aos poucos.
                let fundo = 1.0 / (1.0 + (chao - h - 60.0).max(0.0) * ey);
                std::array::from_fn(|i| t[i] as f32 * luz * fundo + FUNDO[i] as f32 * (1.0 - fundo))
            } else { PAREDE };
            z[k] = h;
            for i in 0..3 { o[k * 3 + i] = cor[i] as u8; }
        }
    }
}

fn cor(j: &Jogo, nome: &str) -> Option<Pele> {
    let n = nome.split('.').next()?;
    let p = j.pacote(n)?;
    let mut v = j.completo(&p, p.objetos.iter().position(|o| o.sinais & 0x10 == 0 && nome.ends_with(&o.nome))?);
    // Os parâmetros que faltam vêm do material de cima.
    let (mut tex, mut tinta, mut recorte, mut some) = (None, None, false, None::<bool>);
    let mut ramo = 0;
    loop {
        for t in v.get("TextureParameterValues").and_then(|t| t.as_array()).into_iter().flatten() { let q = t["ParameterInfo"]["Name"].as_str().unwrap_or("").to_lowercase(); if tex.is_none() && (q == "texture" || q.contains("diffuse") || q.contains("albedo") || q.contains("basecolor") || q.contains("base color") || q == "tex" || q.contains("color map")) { tex = t["ParameterValue"].as_str().filter(|s| !s.is_empty()).map(String::from); } }
        for t in v.get("VectorParameterValues").and_then(|t| t.as_array()).into_iter().flatten() { let q = t["ParameterInfo"]["Name"].as_str().unwrap_or("").to_lowercase(); if tinta.is_none() && (q == "diffusecolor" || q == "tint" || q == "color" || q.contains("base color") || q.contains("basecolor") || q.contains("watercolor")) { tinta = Some(crate::cena::vetor(Some(&t["ParameterValue"]), 1.0).map(|x| (x.max(0.0) as f32).powf(1.0 / 2.2))); } }
        let b = v.get("BasePropertyOverrides").and_then(|b| b.get("BlendMode")).or_else(|| v.get("BlendMode")).and_then(|b| b.as_str());
        if some.is_none() && let Some(b) = b { some = Some(matches!(b, "BLEND_Translucent" | "BLEND_Additive" | "BLEND_Modulate" | "BLEND_AlphaComposite" | "BLEND_AlphaHoldout")); recorte = b == "BLEND_Masked"; }
        let Some(q) = v.get("Parent").and_then(|p| p.as_str()).filter(|p| !p.is_empty() && ramo < 8).map(String::from) else {
            // Material raiz sem parâmetro: a primeira imagem que não seja de relevo.
            if tex.is_none() { tex = v.get("CachedExpressionData").and_then(|c| c.get("ReferencedTextures")).and_then(|t| t.as_array()).and_then(|t| t.iter().filter_map(|t| t.as_str()).find(|t| { let t = t.to_lowercase(); t.starts_with("/game/") && !["normal", "_n.", "noise", "rough", "mask", "specular", "emissive"].iter().any(|r| t.contains(r)) }).map(String::from)); }
            break;
        };
        let Some(pk) = j.pacote(q.split('.').next()?) else { break };
        let Some(i) = pk.objetos.iter().position(|o| o.sinais & 0x10 == 0 && q.ends_with(&o.nome)) else { break };
        v = j.completo(&pk, i); ramo += 1;
    }
    let baixo = n.to_lowercase();
    if some == Some(true) && !baixo.contains("water") || ["glass", "decal", "lightshaft", "fogcard"].iter().any(|r| baixo.contains(r)) { return None; }
    let im = tex.and_then(|t| textura::ler(j, t.split('.').next().unwrap(), LADO * 2).ok());
    let mut niveis = vec![];
    if let Some(im) = im {
        let mut l = LADO;
        let mut px: Vec<[u8; 4]> = (0..l * l).map(|i| media(&im.px, im.w, im.h, i % l * im.w / l, i / l * im.h / l, (im.w / l).max(1), (im.h / l).max(1))).collect();
        loop { niveis.push((l, px.clone())); if l == 1 { break; } let b: Vec<u8> = px.iter().flatten().copied().collect(); px = (0..l * l / 4).map(|i| media(&b, l, l, i % (l / 2) * 2, i / (l / 2) * 2, 2, 2)).collect(); l /= 2; }
    } else { niveis.push((1, vec![if baixo.contains("water") { [60, 96, 120, 255] } else if baixo.contains("landscape") { [98, 104, 78, 255] } else { [120, 120, 120, 255] }])); }
    // A tinta e o clareamento já entram na imagem.
    let tinta = tinta.unwrap_or([1.0; 3]).map(|t| t.min(1.4));
    for (_, px) in &mut niveis { for p in px { for i in 0..3 { p[i] = ((p[i] as f32 / 255.0 * tinta[i]).powf(0.82) * 255.0).min(255.0) as u8; } } }
    Some(Pele { niveis, recorte })
}
fn media(b: &[u8], w: usize, h: usize, x: usize, y: usize, dx: usize, dy: usize) -> [u8; 4] {
    let (mut s, mut n) = ([0u32; 4], 0u32);
    for q in y..(y + dy).min(h) { for p in x..(x + dx).min(w) { for k in 0..4 { s[k] += b[(q * w + p) * 4 + k] as u32; } n += 1; } }
    s.map(|v| (v / n.max(1)) as u8)
}
