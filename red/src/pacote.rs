//! O outro formato de objetos da engine, usado no save e nas entidades prontas: nomes, tabela de objetos e campos por deslocamento.
use crate::cr2w::V;
use crate::{f32le, u16le, u32le, u64le};
use std::sync::Arc;

pub struct Pacote<'a> { /** Nos setores os registros vêm por nome, não por número. */ por_nome: bool, b: &'a [u8], nomes: Vec<Arc<str>>, refs: Vec<Arc<str>>, objs: Vec<(u32, usize)>, /** Identificadores dos primeiros objetos. */ pub ids: Vec<u64> }
impl<'a> Pacote<'a> {
    pub fn ler(b: &'a [u8]) -> Option<Self> {
        let s = u16le(b, 2) as usize;
        if !(2..=4).contains(b.first()?) || !(6..=7).contains(&s) { return None; }
        let com_refs = s == 7;
        let mut p = 8;
        let mut o = || { let v = u32le(b, p) as usize; p += 4; v };
        let (rd, rt) = if com_refs { (o(), o()) } else { (0, 0) };
        let (nd, nt, cd, ct) = (o(), o(), o(), o());
        let n = if com_refs || u16le(b, p) == 0 && u16le(b, p + 2) > 0 { u16le(b, p + 2) as usize } else { u32le(b, p) as usize }; p += 4;
        let ids = (0..n).map(|i| u64le(b, p + i * 8)).collect();
        let base = b.get(p + n * 8..)?;
        let texto = |d: u32, t: usize, corta: usize| -> Arc<str> { let (o, z) = if t == 24 { ((d & 0xff_ffff) as usize, (d >> 24) as usize) } else { ((d & 0x7f_ffff) as usize, (d >> 23 & 0xff) as usize) }; String::from_utf8_lossy(base.get(o..(o + z).saturating_sub(corta).max(o)).unwrap_or(&[])).into() };
        let nomes = (nd..nt).step_by(4).map(|i| texto(u32le(base, i), 24, 1)).collect();
        let refs = (rd..rt).step_by(4).map(|i| texto(u32le(base, i), 23, 0)).collect();
        let objs = (cd..ct).step_by(8).map(|i| (u32le(base, i), u32le(base, i + 4) as usize)).collect();
        Some(Pacote { por_nome: b[0] == 2, b: base, nomes, refs, objs, ids })
    }
    pub fn quantos(&self) -> usize { self.objs.len() }
    pub fn classe(&self, i: usize) -> &str { self.objs.get(i).map_or("", |o| self.nomes.get(o.0 as usize).map_or("", |n| n)) }
    pub fn achar(&self, classe: &str) -> Option<usize> { (0..self.objs.len()).find(|i| self.classe(*i) == classe) }
    pub fn obj(&self, i: usize) -> V { let Some(o) = self.objs.get(i) else { return V::Nada }; let mut p = o.1; self.campos(self.nome(o.0 as u16), &mut p) }
    pub fn segue(&self, v: &V) -> V { if let V::Ref(i) = v { self.obj(*i) } else { v.clone() } }
    fn nome(&self, i: u16) -> Arc<str> { self.nomes.get(i as usize).cloned().unwrap_or_else(|| "".into()) }
    fn campos(&self, classe: Arc<str>, p: &mut usize) -> V {
        let ini = *p;
        let n = u16le(self.b, ini) as usize;
        let mut c = Vec::with_capacity(n.min(256));
        *p = ini + 2 + n * 8;
        for i in 0..n {
            let e = ini + 2 + i * 8;
            let mut q = ini + u32le(self.b, e + 4) as usize;
            // Os valores vêm sempre depois da tabela: outra coisa é um tipo lido errado.
            if q > self.b.len() || q < ini + 2 + n * 8 { break; }
            let t = self.nome(u16le(self.b, e + 2));
            c.push((self.nome(u16le(self.b, e)), self.valor(&t, &mut q)));
            *p = (*p).max(q);
        }
        V::Obj(classe, c)
    }
    fn valor(&self, t: &str, p: &mut usize) -> V {
        let b = self.b;
        macro_rules! anda { ($n:expr) => {{ let n = $n; let a = *p; *p += n; a }} }
        match t {
            "TweakDBID" if self.por_nome => { let n = u16le(b, anda!(2)) as usize & 0x7fff; let a = anda!(n); V::Texto(String::from_utf8_lossy(b.get(a..a + n).unwrap_or(&[])).into()) }
            "Bool" | "Uint8" => V::Int(b.get(anda!(1)).copied().unwrap_or(0) as u64), "Int8" => V::Num(b.get(anda!(1)).copied().unwrap_or(0) as i8 as f64),
            "Uint16" => V::Int(u16le(b, anda!(2)) as u64), "Int16" => V::Num(u16le(b, anda!(2)) as i16 as f64),
            "Uint32" => V::Int(u32le(b, anda!(4)) as u64), "Int32" => V::Num(u32le(b, anda!(4)) as i32 as f64),
            "Uint64" | "CRUID" | "TweakDBID" | "CDateTime" | "gamedataLocKeyWrapper" => V::Int(u64le(b, anda!(8))), "Int64" => V::Num(u64le(b, anda!(8)) as i64 as f64),
            "Float" => V::Num(f32le(b, anda!(4)) as f64), "Double" => V::Num(f64::from_bits(u64le(b, anda!(8)))),
            "CName" => V::Texto(self.nome(u16le(b, anda!(2)))),
            "String" | "NodeRef" => { let n = u16le(b, anda!(2)) as usize & 0x7fff; let a = anda!(n); V::Texto(String::from_utf8_lossy(b.get(a..a + n).unwrap_or(&[])).into()) }
            "LocalizationString" => { let h = u64le(b, anda!(8)); let n = u16le(b, anda!(2)) as usize & 0x7fff; let a = anda!(n); let s = String::from_utf8_lossy(b.get(a..a + n).unwrap_or(&[])); V::Texto(if s.is_empty() { format!("LocKey#{h}").into() } else { s.into() }) }
            "DataBuffer" | "SharedDataBuffer" => { let n = u32le(b, anda!(4)) as usize & 0x7fff_ffff; let a = anda!(n); V::Bruto(b.get(a..a + n).unwrap_or(&[]).to_vec()) }
            _ => {
                if t.starts_with("handle:") || t.starts_with("whandle:") { let i = u32le(b, anda!(4)); return if i as usize >= self.objs.len() { V::Nada } else { V::Ref(i as usize) }; }
                if t.starts_with("rRef:") || t.starts_with("raRef:") { let i = u16le(b, anda!(2)) as usize; return self.refs.get(i).map_or(V::Nada, |r| V::Arquivo(r.clone())); }
                let dentro = t.strip_prefix("array:").or_else(|| t.strip_prefix("static:").and_then(|r| r.split_once(',')).map(|r| r.1)).or_else(|| t.starts_with('[').then(|| t.split_once(']')).flatten().map(|r| r.1));
                if let Some(e) = dentro {
                    let n = u32le(b, anda!(4)) as usize;
                    let mut l = Vec::with_capacity(n.min(1 << 16));
                    for _ in 0..n { if *p >= b.len() { break; } l.push(self.valor(e, p)); }
                    return V::Lista(l);
                }
                if crate::cr2w::enumerado(t) || t.starts_with("gamedata") && !t.contains("Record") { return V::Texto(self.nome(u16le(b, anda!(2)))); }
                self.campos(t.into(), p)
            }
        }
    }
}
