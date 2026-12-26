//! Um nível do jogo: as malhas no lugar em que aparecem e os objetos com posição no mundo.
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::rc::Rc;
use unreal::pacote::{Alvo, Jogo, Pacote};

/// Três colunas de rotação e escala e a posição: `p = x*a + y*b + z*c + d`.
#[derive(Clone, Copy, Debug)]
pub struct Mat(pub [[f64; 3]; 4]);
impl Mat {
    pub const NADA: Mat = Mat([[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.0; 3]]);
    pub fn ponto(&self, p: [f64; 3]) -> [f64; 3] { let m = &self.0; std::array::from_fn(|i| m[0][i] * p[0] + m[1][i] * p[1] + m[2][i] * p[2] + m[3][i]) }
    fn eixo(&self, p: [f64; 3]) -> [f64; 3] { let m = &self.0; std::array::from_fn(|i| m[0][i] * p[0] + m[1][i] * p[1] + m[2][i] * p[2]) }
    /// Primeiro `b`, depois este.
    pub fn vezes(&self, b: &Mat) -> Mat { Mat([self.eixo(b.0[0]), self.eixo(b.0[1]), self.eixo(b.0[2]), self.ponto(b.0[3])]) }
    pub fn quat(q: [f64; 4], p: [f64; 3], s: [f64; 3]) -> Mat {
        let [x, y, z, w] = q;
        let r = [[1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y + z * w), 2.0 * (x * z - y * w)], [2.0 * (x * y - z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z + x * w)], [2.0 * (x * z + y * w), 2.0 * (y * z - x * w), 1.0 - 2.0 * (x * x + y * y)]];
        Mat([r[0].map(|v| v * s[0]), r[1].map(|v| v * s[1]), r[2].map(|v| v * s[2]), p])
    }
    /// Rotação da Unreal: inclinação, giro e rolagem, em graus.
    fn giro(r: [f64; 3], p: [f64; 3], s: [f64; 3]) -> Mat {
        let [(sp, cp), (sy, cy), (sr, cr)] = r.map(|a| a.to_radians().sin_cos());
        Mat([[cp * cy, cp * sy, sp].map(|v| v * s[0]), [sr * sp * cy - cr * sy, sr * sp * sy + cr * cy, -sr * cp].map(|v| v * s[1]), [-(cr * sp * cy + sr * sy), cy * sr - cr * sp * sy, cr * cp].map(|v| v * s[2]), p])
    }
}
pub fn vetor(v: Option<&Value>, padrao: f64) -> [f64; 3] { let v = v.and_then(|v| v.as_array()); std::array::from_fn(|i| v.and_then(|v| v.get(i)).and_then(|v| v.as_f64()).unwrap_or(padrao)) }

pub struct Inst { pub malha: String, pub m: Mat, /** Materiais trocados neste lugar; vazio = o da malha. */ pub mats: Vec<String> }
pub struct Ator { pub nome: String, pub classe: String, pub v: Map<String, Value>, pub p: [f64; 3] }
#[derive(Default)]
pub struct Cena { pub inst: Vec<Inst>, pub atores: Vec<Ator>, pub relevo: Vec<Relevo> }
/// Um pedaço de terreno: alturas em grade.
pub struct Relevo { pub m: Mat, pub n: usize, pub h: Vec<f32>, pub mat: String }

type Molde = Rc<Map<String, Value>>;
/// Os valores do modelo de um objeto, com os dos modelos dele por baixo.
struct Modelos<'a> { j: &'a Jogo, feitos: HashMap<(String, u64), Molde> }
impl Modelos<'_> {
    fn de(&mut self, a: &Alvo) -> Option<Molde> {
        let Alvo::Fora(q, h) = a else { return None };
        if let Some(m) = self.feitos.get(&(q.clone(), *h)) { return Some(m.clone()); }
        let m = Rc::new(self.j.pacote(q).and_then(|x| { let k = x.objetos.iter().position(|o| o.publico == *h)?; Some(self.j.completo(&x, k)) }).unwrap_or_default());
        self.feitos.insert((q.clone(), *h), m.clone()); Some(m)
    }
}

const SEM_DESENHO: [&str; 6] = ["/Environment/Spawns/", "/Environment/Triggers/", "/Blueprints/Meta/", "/Environment/Volumes/", "BP_LevelHLOD", "/AI/"];

/// Lê um nível. `base` leva as posições dele para o mundo.
pub fn ler(j: &Jogo, nivel: &str, base: &Mat) -> Result<Cena, String> {
    let p = j.pacote(nivel).ok_or_else(|| format!("nível {nivel} não existe"))?;
    let vs: Vec<Map<String, Value>> = (0..p.objetos.len()).map(|i| j.valores(&p, i).map(|v| v.0).unwrap_or_default()).collect();
    let mut mo = Modelos { j, feitos: HashMap::new() };
    let mut lugares: Vec<Option<Mat>> = vec![None; vs.len()];
    let mut c = Cena::default();
    let classes: Vec<String> = p.objetos.iter().map(|o| match &o.classe { Alvo::Nativo(n) => n.clone(), Alvo::Fora(q, _) => q.clone(), _ => String::new() }).collect();
    let dono = |i: usize| match p.objetos[i].dono { Alvo::Aqui(k) => Some(k), _ => None };
    for i in 0..vs.len() {
        if p.objetos[i].sinais & 0x10 != 0 { continue; }
        let cl = &classes[i];
        if cl == "StaticMeshComponent" || cl.ends_with("InstancedStaticMeshComponent") || cl == "LandscapeMeshProxyComponent" {
            let me = mo.de(&p.objetos[i].molde);
            let v = |k: &str| vs[i].get(k).or_else(|| me.as_ref()?.get(k));
            let sim = |k: &str| v(k).and_then(|x| x.as_bool());
            if sim("bVisible") == Some(false) || sim("bHiddenInGame") == Some(true) || sim("bIsEditorOnly") == Some(true) { continue; }
            if let Some(d) = dono(i) {
                if SEM_DESENHO.iter().any(|s| classes[d].contains(s)) || p.objetos[i].nome.starts_with("Editor") { continue; }
                let md = mo.de(&p.objetos[d].molde);
                if vs[d].get("bHidden").or_else(|| md.as_ref()?.get("bHidden")).and_then(|x| x.as_bool()) == Some(true) { continue; }
            }
            let Some(malha) = v("StaticMesh").and_then(|m| m.as_str()).filter(|m| !m.is_empty() && !m.contains('@')).map(|m| m.split('.').next().unwrap().to_string()) else { continue };
            let mats: Vec<String> = v("OverrideMaterials").and_then(|m| m.as_array()).map(|m| m.iter().map(|m| m.as_str().filter(|m| !m.contains('@')).unwrap_or("").to_string()).collect()).unwrap_or_default();
            let m = lugar(&p, &vs, &mut mo, &mut lugares, i, 0);
            if cl == "StaticMeshComponent" || cl == "LandscapeMeshProxyComponent" { c.inst.push(Inst { malha, m: base.vezes(&m), mats }); continue; }
            let Ok((_, mut r)) = j.valores(&p, i) else { continue };
            for q in unreal::malha::copias(&p, &mut r).unwrap_or_default() {
                let q = q.map(|v| v as f64);
                c.inst.push(Inst { malha: malha.clone(), m: base.vezes(&m).vezes(&Mat([[q[0], q[1], q[2]], [q[4], q[5], q[6]], [q[8], q[9], q[10]], [q[12], q[13], q[14]]])), mats: mats.clone() });
            }
        } else if cl == "LandscapeComponent" {
            let m = lugar(&p, &vs, &mut mo, &mut lugares, i, 0);
            if let Some(r) = relevo(j, &p, &vs[i], base.vezes(&m)) { c.relevo.push(r); }
        } else if let Some(r) = vs[i].get("RootComponent").and_then(|r| r.as_str()).and_then(|r| r.strip_prefix('@')).and_then(|r| r.parse::<usize>().ok()) && r < vs.len() {
            let m = base.vezes(&lugar(&p, &vs, &mut mo, &mut lugares, r, 0));
            if cl.starts_with("StaticMeshActor") || cl == "Brush" { continue; }
            let mut v = mo.de(&p.objetos[i].molde).map(|m| (*m).clone()).unwrap_or_default();
            v.extend(vs[i].clone());
            c.atores.push(Ator { nome: p.objetos[i].nome.clone(), classe: j.nome(&p, &p.objetos[i].classe), v, p: m.0[3] });
        }
    }
    Ok(c)
}
fn lugar(p: &Pacote, vs: &[Map<String, Value>], mo: &mut Modelos, l: &mut [Option<Mat>], i: usize, fundo: u8) -> Mat {
    if let Some(m) = l[i] { return m; }
    let me = mo.de(&p.objetos[i].molde);
    let v = |k: &str| vs[i].get(k).or_else(|| me.as_ref()?.get(k));
    let m = Mat::giro(vetor(v("RelativeRotation"), 0.0), vetor(v("RelativeLocation"), 0.0), vetor(v("RelativeScale3D"), 1.0));
    let mae = vs[i].get("AttachParent").and_then(|a| a.as_str()).and_then(|a| a.strip_prefix('@')).and_then(|a| a.parse::<usize>().ok()).filter(|k| *k != i && *k < vs.len() && fundo < 40);
    let m = match mae { Some(k) => lugar(p, vs, mo, l, k, fundo + 1).vezes(&m), None => m };
    l[i] = Some(m); m
}
/// As alturas de um terreno vêm numa textura: vermelho e verde formam um número de 16 bits.
fn relevo(j: &Jogo, p: &Pacote, v: &Map<String, Value>, m: Mat) -> Option<Relevo> {
    let t = v.get("HeightmapTexture")?.as_str()?;
    let n = v.get("ComponentSizeQuads")?.as_u64()? as usize;
    let subs = v.get("NumSubsections").and_then(|s| s.as_u64()).unwrap_or(1) as usize;
    let sub = v.get("SubsectionSizeQuads").and_then(|s| s.as_u64()).unwrap_or(n as u64) as usize;
    let im = unreal::textura::objeto(j, p, t, 0).ok()?;
    let sb: Vec<f64> = v.get("HeightmapScaleBias")?.as_array()?.iter().filter_map(|x| x.as_f64()).collect();
    let (ox, oy) = ((sb.get(2)? * im.w as f64).round() as usize, (sb.get(3)? * im.h as f64).round() as usize);
    let mut h = Vec::with_capacity((n + 1) * (n + 1));
    for y in 0..=n { for x in 0..=n {
        // As metades de um pedaço repetem a linha do meio.
        let q = |k: usize| k + if subs > 1 && k > sub { 1 } else { 0 };
        let o = ((oy + q(y)).min(im.h - 1) * im.w + (ox + q(x)).min(im.w - 1)) * 4;
        h.push(((im.px[o] as f32 * 256.0 + im.px[o + 1] as f32) - 32768.0) / 128.0);
    } }
    Some(Relevo { m, n, h, mat: v.get("OverrideMaterial").or(v.get("OverrideHoleMaterial")).and_then(|m| m.as_str()).unwrap_or("").into() })
}
