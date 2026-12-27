//! Recursos `CR2W`: uma lista de objetos com campos nomeados, que se descrevem sozinhos.
use crate::loja::Bloco;
use crate::{f32le, u16le, u32le, u64le};
use std::sync::Arc;

/// Um valor lido. `Obj` guarda a classe e os campos; `Ref` aponta para outro objeto do mesmo arquivo.
#[derive(Clone, Debug)]
pub enum V { Nada, Num(f64), Int(u64), Texto(Arc<str>), /** Caminho de outro arquivo. */ Arquivo(Arc<str>), Ref(usize), /** Número do bloco de dados. */ Bloco(usize), Lista(Vec<V>), Obj(Arc<str>, Vec<(Arc<str>, V)>), Bruto(Vec<u8>) }
static NADA: V = V::Nada;
impl V {
    pub fn g(&self, k: &str) -> &V { match self { V::Obj(_, c) => c.iter().find(|x| &*x.0 == k).map_or(&NADA, |x| &x.1), _ => &NADA } }
    pub fn classe(&self) -> &str { if let V::Obj(c, _) = self { c } else { "" } }
    pub fn s(&self) -> &str { match self { V::Texto(t) | V::Arquivo(t) => t, _ => "" } }
    pub fn n(&self) -> f64 { match self { V::Num(n) => *n, V::Int(n) => *n as f64, _ => 0.0 } }
    pub fn u(&self) -> u64 { match self { V::Int(n) => *n, V::Num(n) => *n as u64, _ => 0 } }
    pub fn l(&self) -> &[V] { if let V::Lista(l) = self { l } else { &[] } }
    pub fn ha(&self) -> bool { !matches!(self, V::Nada) }
    pub fn vec3(&self) -> [f64; 3] { let f = |a, b| { let v = self.g(a); if v.ha() { v.n() } else { self.g(b).n() } }; [f("x", "X"), f("y", "Y"), f("z", "Z")] }
    /// WorldPosition: ponto fixo de 17 bits.
    pub fn mundo(&self) -> [f64; 3] { ["x", "y", "z"].map(|k| self.g(k).g("Bits").n() / 131072.0) }
}
pub struct Recurso<'a> { b: Vec<u8>, nomes: Vec<Arc<str>>, importa: Vec<Arc<str>>, exporta: Vec<(u16, usize, usize)>, pub blocos: Vec<Bloco<'a>> }
impl<'a> Recurso<'a> {
    pub fn ler(b: Vec<u8>, blocos: Vec<Bloco<'a>>) -> Option<Self> {
        if b.get(..4)? != b"CR2W" { return None; }
        let t = |i: usize| (u32le(&b, 40 + i * 12) as usize, u32le(&b, 44 + i * 12) as usize);
        let base = t(0).0;
        let texto = |o: usize| -> Arc<str> { let i = base + o; let f = b.get(i..).and_then(|r| r.iter().position(|c| *c == 0)).unwrap_or(0); String::from_utf8_lossy(&b[i..i + f]).into() };
        let (o, n) = t(1);
        let nomes = (0..n).map(|i| texto(u32le(&b, o + i * 8) as usize)).collect();
        let (o, n) = t(2);
        let importa = (0..n).map(|i| texto(u32le(&b, o + i * 8) as usize)).collect();
        let (o, n) = t(4);
        let exporta = (0..n).map(|i| { let e = o + i * 24; (u16le(&b, e), u32le(&b, e + 8) as usize, u32le(&b, e + 12) as usize) }).collect();
        Some(Recurso { nomes, importa, exporta, blocos, b })
    }
    pub fn quantos(&self) -> usize { self.exporta.len() }
    pub fn classe(&self, i: usize) -> &str { self.exporta.get(i).map_or("", |e| self.nome(e.0)) }
    pub fn importa(&self) -> &[Arc<str>] { &self.importa }
    pub fn nomes(&self) -> &[Arc<str>] { &self.nomes }
    fn nome(&self, i: u16) -> &str { self.nomes.get(i as usize).map_or("", |n| n) }
    fn rc(&self, i: u16) -> Arc<str> { self.nomes.get(i as usize).cloned().unwrap_or_else(|| "".into()) }
    /// O objeto de número `i`.
    pub fn obj(&self, i: usize) -> V {
        let Some(&(c, t, o)) = self.exporta.get(i) else { return V::Nada };
        let mut p = o;
        V::Obj(self.rc(c), self.campos(&mut p, (o + t).min(self.b.len())))
    }
    /// O que sobra depois dos campos: algumas classes guardam ali uma tabela própria.
    pub fn resto(&self, i: usize) -> &[u8] {
        let Some(&(_, t, o)) = self.exporta.get(i) else { return &[] };
        let (mut p, fim) = (o, (o + t).min(self.b.len()));
        self.campos(&mut p, fim);
        &self.b[p.min(fim)..fim]
    }
    /// Uma tabela de nome, tipo e valor depois dos campos: é assim que os materiais guardam os parâmetros.
    pub fn tabela(&self, i: usize) -> Vec<(String, V)> {
        let z = self.resto(i).len();
        let Some(&(_, t, o)) = self.exporta.get(i) else { return vec![] };
        let mut p = o + t - z;
        let n = u32le(&self.b, p); p += 4;
        (0..n).map(|_| { let t = u32le(&self.b, p) as usize; let mut q = p + 8; let v = (self.nome(u16le(&self.b, p + 4)).to_string(), self.valor(self.nome(u16le(&self.b, p + 6)), &mut q, (p + t).min(self.b.len()))); p += t.max(8); v }).collect()
    }
    /// Segue uma referência; o resto volta como está.
    pub fn segue(&self, v: &V) -> V { if let V::Ref(i) = v { self.obj(*i) } else { v.clone() } }
    pub fn bloco(&self, v: &V) -> Option<Vec<u8>> { match v { V::Bloco(i) => self.blocos.get(*i)?.ler(), V::Bruto(b) => Some(b.clone()), _ => None } }
    fn campos(&self, p: &mut usize, fim: usize) -> Vec<(Arc<str>, V)> {
        let mut c = vec![];
        *p += 1;
        while *p + 2 <= fim {
            let n = u16le(&self.b, *p); *p += 2;
            if n == 0 { break; }
            let (t, z) = (u16le(&self.b, *p), u32le(&self.b, *p + 2) as usize);
            let d = *p + 6;
            *p += 2 + z.max(4);
            let mut q = d;
            c.push((self.rc(n), self.valor(self.nome(t), &mut q, (*p).min(fim))));
        }
        c
    }
    fn valor(&self, t: &str, p: &mut usize, fim: usize) -> V {
        let b = &self.b;
        macro_rules! anda { ($n:expr) => {{ let n = $n; let a = *p; *p += n; a }} }
        match t {
            "Bool" | "Uint8" => V::Int(b.get(anda!(1)).copied().unwrap_or(0) as u64),
            "Int8" => V::Num(b.get(anda!(1)).copied().unwrap_or(0) as i8 as f64),
            "Uint16" => V::Int(u16le(b, anda!(2)) as u64), "Int16" => V::Num(u16le(b, anda!(2)) as i16 as f64),
            "Uint32" => V::Int(u32le(b, anda!(4)) as u64), "Int32" => V::Num(u32le(b, anda!(4)) as i32 as f64),
            "Uint64" | "CRUID" | "TweakDBID" | "CDateTime" | "gamedataLocKeyWrapper" | "MessageResourcePath" => V::Int(u64le(b, anda!(8))), "Int64" => V::Num(u64le(b, anda!(8)) as i64 as f64),
            "Float" => V::Num(f32le(b, anda!(4)) as f64), "Double" => V::Num(f64::from_bits(u64le(b, anda!(8)))),
            "CName" => V::Texto(self.rc(u16le(b, anda!(2)))),
            "String" | "NodeRef" => { let s = texto(b, p); V::Texto(s.into()) }
            "LocalizationString" => { let h = u64le(b, anda!(8)); let s = texto(b, p); V::Texto(if s.is_empty() { format!("LocKey#{h}") } else { s }.into()) }
            "DataBuffer" | "serializationDeferredDataBuffer" | "SharedDataBuffer" => {
                let v = if t == "serializationDeferredDataBuffer" { u16le(b, anda!(2)) as u32 | 0x8000_0000 } else { u32le(b, anda!(4)) };
                if v & 0x8000_0000 != 0 { V::Bloco(((v & 0x7fff_ffff) as usize).wrapping_sub(1)) } else { let a = anda!(v as usize); V::Bruto(b.get(a..a + v as usize).unwrap_or(&[]).to_vec()) }
            }
            _ => {
                if t.starts_with("handle:") || t.starts_with("whandle:") { let i = u32le(b, anda!(4)) as usize; return if i == 0 { V::Nada } else { V::Ref(i - 1) }; }
                if t.starts_with("rRef:") || t.starts_with("raRef:") { let i = u16le(b, anda!(2)) as usize; return if i == 0 { V::Nada } else { V::Arquivo(self.importa.get(i - 1).cloned().unwrap_or_else(|| "".into())) }; }
                let dentro = t.strip_prefix("array:").or_else(|| t.strip_prefix("static:").and_then(|r| r.split_once(',')).map(|r| r.1)).or_else(|| t.starts_with('[').then(|| t.split_once(']')).flatten().map(|r| r.1));
                if let Some(e) = dentro {
                    let n = u32le(b, anda!(4)) as usize;
                    let mut l = Vec::with_capacity(n.min(1 << 16));
                    for _ in 0..n { if *p >= fim { break; } l.push(self.valor(e, p, fim)); }
                    return V::Lista(l);
                }
                if t.starts_with("curveData:") || t.starts_with("multiChannelCurve:") { let a = *p; *p = fim; return V::Bruto(b.get(a..fim).unwrap_or(&[]).to_vec()); }
                // Um enum é um nome de dois bytes; uma estrutura começa com um byte zero e termina com um nome vazio.
                if fim - *p >= 3 && b[*p] == 0 && !enumerado(t) { return V::Obj(t.into(), self.campos(p, fim)); }
                let n = u16le(b, anda!(2));
                V::Texto(self.rc(n))
            }
        }
    }
}
pub(crate) fn enumerado(t: &str) -> bool { let c = t.trim_start_matches(|c: char| c.is_ascii_lowercase()); c.starts_with('E') && c[1..].starts_with(|c: char| c.is_ascii_uppercase()) }
/// Texto com o tamanho em até cinco bytes; negativo é UTF-8, positivo é UTF-16.
pub fn texto(b: &[u8], p: &mut usize) -> String {
    let Some(&c) = b.get(*p) else { return String::new() };
    *p += 1;
    let (mut n, mut k, mut mais) = ((c & 0x3f) as usize, 6, c & 0x40 != 0);
    while mais { let Some(&d) = b.get(*p) else { break }; *p += 1; n |= ((d & 0x7f) as usize) << k; k += 7; mais = d & 0x80 != 0 && k < 32; }
    let z = if c & 0x80 != 0 { n } else { n * 2 };
    let r = b.get(*p..*p + z).unwrap_or(&[]);
    *p += z;
    if c & 0x80 != 0 { String::from_utf8_lossy(r).into() } else { String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) }
}
