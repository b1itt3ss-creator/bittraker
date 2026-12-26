//! As folhas do mapa: uma por setor ou mundo, cada uma com seus andares, em azulejos de 256 pontos.
use crate::cena::{self, Mat, vetor};
use crate::desenho::{FUNDO, Setor, cubo};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use unreal::pacote::{Alvo, Jogo};

const L: usize = 256;
const NIVEIS: usize = 6;
/// Quanto do que está acima do piso ainda aparece.
const VISTA: f64 = 255.0;

/// `[nome do setor no jogo, níveis, unidades do mundo por ponto]`.
pub struct Folha { pub setor: String, pub niveis: Vec<String>, pub passo: f64, pub r: [f64; 4], pub andares: Vec<(i32, f64, f64)>, pub cubos: std::collections::HashSet<[i32; 3]>, /** Os azulejos de cada andar. */ pub tem: BTreeMap<i32, Vec<(i32, i32)>>, /** Os objetos, com o nível de cada um. */ pub atores: Vec<(String, cena::Ator)> }
impl Folha {
    pub fn dentro(&self, p: [f64; 3]) -> bool { self.cubos.contains(&cubo(p)) }
    pub fn beira(&self, p: [f64; 3]) -> bool { let c = cubo(p); (-1..=1).any(|x| (-1..=1).any(|y| (-1..=1).any(|z| self.cubos.contains(&[c[0] + x, c[1] + y, c[2] + z])))) }
    /// O andar de uma altura: o mais alto que não passa dela.
    pub fn andar(&self, z: f64) -> i32 { self.andares.iter().rev().find(|a| a.1 <= z + 70.0).or(self.andares.first()).map_or(0, |a| a.0) }
    pub fn ponto(&self, p: [f64; 3]) -> [i64; 2] { [((p[0] - self.r[0]) / self.passo).round() as i64, ((p[1] - self.r[1]) / self.passo).round() as i64] }
    pub fn w(&self) -> usize { ((self.r[2] - self.r[0]) / self.passo).ceil() as usize }
    pub fn h(&self) -> usize { ((self.r[3] - self.r[1]) / self.passo).ceil() as usize }
}
/// Os níveis do jogo com o lugar de cada um no mundo.
pub fn lugares(j: &Jogo) -> Result<BTreeMap<String, Mat>, String> {
    let p = j.pacote("/Game/Maps/Facility").ok_or("sem o nível principal")?;
    let mut l = BTreeMap::new();
    for (i, o) in p.objetos.iter().enumerate() {
        if !matches!(&o.classe, Alvo::Nativo(n) if n == "LevelStreamingDynamic") { continue; }
        let (v, _) = j.valores(&p, i)?;
        let Some(n) = v.get("WorldAsset").and_then(|w| w.as_str()).map(|w| w.split('.').next().unwrap().to_string()) else { continue };
        let t = v.get("LevelTransform").cloned().unwrap_or(Value::Null);
        let q = t["Rotation"].as_array().map(|q| std::array::from_fn(|i| q[i].as_f64().unwrap_or(0.0))).unwrap_or([0.0, 0.0, 0.0, 1.0]);
        l.insert(n, Mat::quat(q, vetor(t.get("Translation"), 0.0), vetor(t.get("Scale3D"), 1.0)));
    }
    l.insert("/Game/Maps/Facility".into(), Mat::NADA);
    l.insert("/Game/Maps/V_Intro".into(), Mat::NADA);
    Ok(l)
}
/// Os andares: as alturas com mais chão, afastadas uma da outra.
fn andares(chao: &BTreeMap<i64, f64>) -> Vec<(i32, f64, f64)> {
    let total: f64 = chao.values().sum();
    // Um piso conta com os vizinhos de meio metro.
    let peso = |z: i64| (z - 1..=z + 1).filter_map(|k| chao.get(&k)).sum::<f64>();
    let mut l: Vec<(i64, f64)> = chao.keys().map(|z| (*z, peso(*z))).collect();
    l.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut f: Vec<i64> = vec![];
    for (z, a) in l { if a > total * 0.02 && f.len() < 14 && f.iter().all(|x| (x - z).abs() >= 7) { f.push(z); } }
    let base = f.first().copied().unwrap_or(0);
    f.sort();
    let b = f.iter().position(|z| *z == base).unwrap_or(0) as i32;
    (0..f.len()).map(|i| { let z = f[i] as f64 * 50.0; (i as i32 - b, z, if i + 1 == f.len() { z + 1500.0 } else { (z + VISTA).min(f[i + 1] as f64 * 50.0 - 15.0) }) }).collect()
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
/// Todos os azulejos de um andar, em todos os zooms.
fn piramide(s: &Setor, f: &Folha, chao: f64, corte: f64, dir: &Path) -> Result<Vec<(i32, i32)>, String> {
    for z in 0..NIVEIS { std::fs::create_dir_all(dir.join(z.to_string())).map_err(|e| e.to_string())?; }
    let (nx, ny) = (f.w().div_ceil(L), f.h().div_ceil(L));
    let mut n: Vec<BTreeMap<(usize, usize), Vec<u8>>> = vec![BTreeMap::new(); NIVEIS + 1];
    let mut tem = vec![];
    // Desenha blocos de 4 por 4 azulejos com o dobro do tamanho e reduz: linhas finas ficam inteiras e cada peça é calculada poucas vezes.
    const B: usize = 4;
    let lado = L * B * 2;
    let mut g = vec![];
    for by in 0..ny.div_ceil(B) { for bx in 0..nx.div_ceil(B) {
        g.clear(); g.resize(lado * lado * 3, 0);
        for p in g.chunks_exact_mut(3) { p.copy_from_slice(&FUNDO); }
        let cheio = s.pinta(f.r[0] + (bx * B * L) as f64 * f.passo, f.r[1] + (by * B * L) as f64 * f.passo, f.passo / 2.0, corte, chao, lado, &mut g);
        for (k, tem_algo) in cheio.iter().enumerate() {
            let (x, y) = (bx * B + k % B, by * B + k / B);
            if !tem_algo || x >= nx || y >= ny { continue; }
            let mut o = vec![0u8; L * L * 3];
            let ini = ((k / B) * L * 2 * lado + (k % B) * L * 2) * 3;
            for q in 0..L { for p in 0..L { for c in 0..3 { let i = ini + (q * 2 * lado + p * 2) * 3 + c; o[(q * L + p) * 3 + c] = ((g[i] as u32 + g[i + 3] as u32 + g[i + lado * 3] as u32 + g[i + lado * 3 + 3] as u32 + 2) / 4) as u8; } } }
            grava(&dir.join(format!("0/{x}_{y}.jpg")), &o)?;
            metade(&o, n[1].entry((x / 2, y / 2)).or_insert_with(|| FUNDO.repeat(L * L)), x % 2, y % 2);
            tem.push((x as i32, y as i32));
        }
    } }
    for z in 1..NIVEIS {
        let (a, b) = n.split_at_mut(z + 1);
        for ((x, y), o) in &a[z] { grava(&dir.join(format!("{z}/{x}_{y}.jpg")), o)?; metade(o, b[0].entry((x / 2, y / 2)).or_insert_with(|| FUNDO.repeat(L * L)), x % 2, y % 2); }
    }
    Ok(tem)
}

/// Os setores na ordem da história. Nome do jogo, níveis e unidades por ponto (0 = conforme o tamanho).
pub fn folhas(j: &Jogo) -> Result<Vec<(String, Vec<String>)>, String> {
    let mut v: Vec<(String, Vec<String>)> = vec![];
    for (_, l) in j.tabela("/Game/Blueprints/DataTables/Environment/DT_Levels")? {
        let n = l["Level"].as_str().unwrap_or("").split('.').next().unwrap().to_string();
        let mut s = l["SectorName"].as_str().unwrap_or("").split('\u{1f}').nth(1).unwrap_or("").to_string();
        if n.is_empty() || n.ends_with("/Facility") { continue; }
        // Lugares que o jogo não nomeia ou que são parte de outro setor.
        s = match (s.as_str(), n.rsplit('/').next().unwrap()) { (_, "V_Tile") => "V_Tile".into(), (_, "H_Cabin") => "H_Cabin".into(), ("sector_maggot", _) => "sector_manufacturing".into(), ("sector_parking", _) => "sector_security".into(), _ => s };
        match v.iter_mut().find(|x| x.0 == s) { Some(x) => x.1.push(n), None => v.push((s, vec![n])) }
    }
    Ok(v)
}

/// Desenha as folhas. Sem `desenha`, só mede, para os pontos caírem no lugar certo.
pub fn gravar(pasta: &Path, exe: &Path, lista: &[(String, Vec<String>)], saida: &Path, desenha: bool) -> Result<Vec<Folha>, String> {
    let (n, feitas, erro) = (AtomicUsize::new(0), Mutex::new((0..lista.len()).map(|_| None).collect::<Vec<Option<Folha>>>()), Mutex::new(None));
    let uma = |j: &Jogo, geral: &cena::Cena, i: usize, l: &BTreeMap<String, Mat>| -> Result<Folha, String> {
        let t = std::time::Instant::now();
        let mut s = Setor::default();
        let mut atores = vec![];
        for n in &lista[i].1 { let Some(m) = l.get(n) else { continue }; let mut c = cena::ler(j, n, m)?; s.soma(j, &c, false); let curto = n.rsplit('/').next().unwrap(); atores.extend(crate::dados::poda(std::mem::take(&mut c.atores)).into_iter().map(|a| (curto.to_string(), a))); j.esquece(n); }
        if s.cubos.is_empty() { return Err(format!("o setor {} veio vazio", lista[i].0)); }
        s.soma(j, geral, true);
        let (chao, r) = s.chao();
        let maior = (r[2] - r[0]).max(r[3] - r[1]);
        let mut f = Folha { setor: lista[i].0.clone(), niveis: lista[i].1.clone(), passo: if maior < 45000.0 { 6.25 } else { 12.5 }, r, andares: andares(&chao), cubos: std::mem::take(&mut s.cubos), tem: BTreeMap::new(), atores };
        if desenha { for (a, z, c) in f.andares.clone() { let t = piramide(&s, &f, z, c, &saida.join(if a == 0 { format!("mapa/{i}") } else { format!("mapa/{i}a{a}") }))?; f.tem.insert(a, t); } }
        j.limpa();
        println!("{:>2} {} {}×{} andares {:?} {:.1?}", i, f.setor, f.w(), f.h(), f.andares.iter().map(|a| (a.0, a.1 as i32)).collect::<Vec<_>>(), t.elapsed());
        Ok(f)
    };
    let linhas = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(2, 7) - 1;
    std::thread::scope(|s| { for _ in 0..linhas { s.spawn(|| {
        let r = (|| -> Result<(), String> {
            let j = Jogo::abrir(pasta, exe)?;
            let l = lugares(&j)?;
            let mut geral = cena::ler(&j, "/Game/Maps/Facility", &Mat::NADA)?;
            geral.atores = vec![]; j.limpa();
            while let Some(i) = Some(n.fetch_add(1, Ordering::Relaxed)).filter(|i| *i < lista.len()) { let f = uma(&j, &geral, i, &l)?; feitas.lock().unwrap()[i] = Some(f); }
            Ok(())
        })();
        if let Err(e) = r { *erro.lock().unwrap() = Some(e); }
    }); } });
    if let Some(e) = erro.into_inner().unwrap() { return Err(e); }
    feitas.into_inner().unwrap().into_iter().collect::<Option<Vec<_>>>().ok_or_else(|| "uma folha do mapa ficou pelo caminho".into())
}
