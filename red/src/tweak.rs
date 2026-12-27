//! O TweakDB: valores e registros do jogo, todos por hash do nome.
use crate::cr2w::texto;
use crate::{V, f32le, fnv, u32le, u64le};
use std::collections::HashMap;
use std::path::Path;

/// CRC-32 comum.
fn crc(b: impl Iterator<Item = u8>, ini: u32) -> u32 { !b.fold(!ini, |c, x| (0..8).fold(c ^ x as u32, |c, _| if c & 1 != 0 { c >> 1 ^ 0xedb88320 } else { c >> 1 })) }
/// O número de um nome: CRC-32 e o tamanho.
pub fn id(nome: &str) -> u64 { crc(nome.bytes(), 0) as u64 | (nome.len() as u64) << 32 }
/// O número de `registro` + `.campo`.
pub fn campo(registro: u64, campo: &str) -> u64 { crc(b".".iter().copied().chain(campo.bytes()), registro as u32) as u64 | ((registro >> 32 & 0xff) + 1 + campo.len() as u64) << 32 }
pub struct Tweak { pub valores: HashMap<u64, V>, /** Registro e o hash da classe. */ pub registros: HashMap<u64, u32>, /** As listas prontas de registros ("todas as pistolas") que um lugar de sorteio usa. */ pub consultas: HashMap<u64, Vec<u64>> }
impl Tweak {
    pub fn abrir(jogo: &Path) -> Result<Tweak, String> {
        // O arquivo da expansão contém também o jogo base.
        let f = ["tweakdb_ep1.bin", "tweakdb.bin"].iter().map(|n| jogo.join("r6/cache").join(n)).find(|p| p.exists()).ok_or("não achei o banco de dados do jogo")?;
        Self::ler(&std::fs::read(f).map_err(|e| e.to_string())?).ok_or_else(|| "o banco de dados do jogo mudou de formato".into())
    }
    fn ler(b: &[u8]) -> Option<Tweak> {
        if u32le(b, 0) != 0x0bb1db47 { return None; }
        let tipos: HashMap<u64, &str> = ["Bool", "Int32", "Float", "String", "CName", "TweakDBID", "gamedataLocKeyWrapper", "raRef:CResource", "Vector2", "Vector3", "Quaternion", "EulerAngles", "Color"].iter()
            .flat_map(|t| [(fnv(t), *t), (fnv(&format!("array:{t}")), *t)]).collect();
        let (p, r) = (u32le(b, 16) as usize, u32le(b, 20) as usize);
        let n = u32le(b, p) as usize;
        // Cada tipo: hash do nome, quantos valores, quantas chaves e onde começa.
        let lista: Vec<(u64, usize)> = (0..n).map(|i| (u64le(b, p + 4 + i * 20), u32le(b, p + 20 + i * 20) as usize)).collect();
        let mut valores = HashMap::new();
        for (h, onde) in lista {
            let mut p = onde;
            let Some(&t) = tipos.get(&h) else { continue };
            let vetor = h == fnv(&format!("array:{t}"));
            let q = u32le(b, p) as usize; p += 4;
            if q > b.len() { return None; }
            let v: Vec<V> = (0..q).map(|_| if vetor { let n = crate::save::conta(b, &mut p).unwrap_or(0); V::Lista((0..n).map(|_| valor(b, &mut p, t)).collect()) } else { valor(b, &mut p, t) }).collect();
            let q = u32le(b, p) as usize; p += 4;
            for i in 0..q { valores.insert(u64le(b, p + i * 12), v.get(u32le(b, p + i * 12 + 8) as usize)?.clone()); }
        }
        let n = u32le(b, r) as usize;
        let registros = (0..n).map(|i| (u64le(b, r + 4 + i * 12), u32le(b, r + 12 + i * 12))).collect();
        let mut p = u32le(b, 24) as usize;
        let n = u32le(b, p) as usize; p += 4;
        let mut consultas = HashMap::new();
        for _ in 0..n {
            let (i, k) = (u64le(b, p), u32le(b, p + 8) as usize); p += 12;
            if p + k.checked_mul(8)? > b.len() { return None; }
            consultas.insert(i, (0..k).map(|j| u64le(b, p + j * 8)).collect());
            p += k * 8;
        }
        Some(Tweak { valores, registros, consultas })
    }
    pub fn v(&self, i: u64) -> &V { static N: V = V::Nada; self.valores.get(&i).unwrap_or(&N) }
    pub fn n(&self, nome: &str) -> &V { self.v(id(nome)) }
    pub fn c(&self, registro: u64, c: &str) -> &V { self.v(campo(registro, c)) }
    pub fn quantos(&self) -> usize { self.valores.len() }
}
fn valor(b: &[u8], p: &mut usize, t: &str) -> V {
    macro_rules! anda { ($n:expr) => {{ let a = *p; *p += $n; a }} }
    match t {
        "Bool" => V::Int(b.get(anda!(1)).copied().unwrap_or(0) as u64),
        "Int32" => V::Num(u32le(b, anda!(4)) as i32 as f64), "Float" => V::Num(f32le(b, anda!(4)) as f64),
        "String" | "CName" => V::Texto(texto(b, p).into()),
        "Vector2" | "Vector3" | "Quaternion" | "EulerAngles" => { let n = match t { "Vector2" => 2, "Quaternion" => 4, _ => 3 }; V::Lista((0..n).map(|_| V::Num(f32le(b, anda!(4)) as f64)).collect()) }
        "Color" => V::Int(u32le(b, anda!(4)) as u64),
        _ => V::Int(u64le(b, anda!(8))),
    }
}
