//! Árvore binária da Larian (`.lsf`, versões 2 a 7).
use crate::{abre, u16_, u32_};

#[derive(Clone, Debug)]
struct Cru { nome: u32, pai: i32, attr: i32 }
struct Atr { nome: u32, tipo: u8, tam: usize, prox: i32, onde: usize }
pub struct Lsf { nomes: Vec<Vec<String>>, nos: Vec<Cru>, filhos: Vec<Vec<u32>>, raizes: Vec<u32>, atrs: Vec<Atr>, dados: Vec<u8> }
#[derive(Clone, Copy)]
pub struct No<'a> { l: &'a Lsf, i: usize }
#[derive(Clone, Copy, Debug)]
pub struct Valor<'a> { pub tipo: u8, pub b: &'a [u8] }

impl Lsf {
    pub fn ler(b: &[u8]) -> Option<Lsf> {
        if b.get(..4)? != b"LSOF" { return None; }
        let v = u32_(b, 4)?;
        if !(2..=7).contains(&v) { return None; }
        let mut o = if v >= 5 { 16 } else { 12 };
        let mut t = || { let r = u32_(b, o).map(|x| x as usize); o += 4; r };
        let s = (t()?, t()?);
        let k = if v >= 6 { (t()?, t()?) } else { (0, 0) };
        let (n, a, d) = ((t()?, t()?), (t()?, t()?), (t()?, t()?));
        let (metodo, formato) = (*b.get(o)? & 15, u32_(b, o + 4)?);
        o += 8;
        let mut parte = |(cheio, disco): (usize, usize), quadros: bool| -> Option<Vec<u8>> {
            let l = if disco == 0 { cheio } else { disco };
            let x = b.get(o..o + l)?;
            o += l;
            if disco == 0 || metodo == 0 { Some(x.to_vec()) } else { abre(x, cheio, metodo, quadros) }
        };
        let (s, n, a, d) = (parte(s, false)?, parte(n, true)?, parte(a, true)?, parte(d, true)?);
        let _ = k;
        let mut nomes = vec![];
        let mut p = 4;
        for _ in 0..u32_(&s, 0)? {
            let mut l = vec![];
            let q = u16_(&s, p)?; p += 2;
            for _ in 0..q { let t = u16_(&s, p)? as usize; p += 2; l.push(String::from_utf8_lossy(s.get(p..p + t)?).into_owned()); p += t; }
            nomes.push(l);
        }
        let longo = v >= 3 && formato == 1;
        let i = |b: &[u8], o| u32_(b, o).map(|x| x as i32);
        let nos: Vec<Cru> = if longo { n.chunks_exact(16).filter_map(|e| Some(Cru { nome: u32_(e, 0)?, pai: i(e, 4)?, attr: i(e, 12)? })).collect() }
            else { n.chunks_exact(12).filter_map(|e| Some(Cru { nome: u32_(e, 0)?, attr: i(e, 4)?, pai: i(e, 8)? })).collect() };
        let mut atrs = vec![];
        if longo { for e in a.chunks_exact(16) { let t = u32_(e, 4)?; atrs.push(Atr { nome: u32_(e, 0)?, tipo: (t & 63) as u8, tam: (t >> 6) as usize, prox: i(e, 8)?, onde: u32_(e, 12)? as usize }); } }
        else {
            // Aqui cada atributo diz o nó, e o valor vem em seguida do anterior.
            let (mut onde, mut ultimo) = (0, vec![-1i32; nos.len()]);
            for (k, e) in a.chunks_exact(12).enumerate() {
                let (t, no) = (u32_(e, 4)?, i(e, 8)?);
                atrs.push(Atr { nome: u32_(e, 0)?, tipo: (t & 63) as u8, tam: (t >> 6) as usize, prox: -1, onde });
                onde += (t >> 6) as usize;
                if let Some(u) = ultimo.get_mut(no as usize) { if *u >= 0 { atrs[*u as usize].prox = k as i32; } *u = k as i32; }
            }
        }
        let (mut filhos, mut raizes) = (vec![vec![]; nos.len()], vec![]);
        for (k, x) in nos.iter().enumerate() { match filhos.get_mut(x.pai as usize) { Some(f) if x.pai >= 0 => f.push(k as u32), _ => raizes.push(k as u32) } }
        Some(Lsf { nomes, nos, filhos, raizes, atrs, dados: d })
    }
    fn nome(&self, n: u32) -> &str { self.nomes.get((n >> 16) as usize).and_then(|l| l.get((n & 0xffff) as usize)).map_or("", String::as_str) }
    pub fn raizes(&self) -> impl Iterator<Item = No<'_>> { self.raizes.iter().map(|i| No { l: self, i: *i as usize }) }
    pub fn raiz(&self, nome: &str) -> Option<No<'_>> { self.raizes().find(|n| n.nome() == nome) }
    /// Todos os nós, na ordem do arquivo.
    pub fn todos(&self) -> impl Iterator<Item = No<'_>> { (0..self.nos.len()).map(|i| No { l: self, i }) }
}
impl<'a> No<'a> {
    pub fn nome(&self) -> &'a str { self.l.nome(self.l.nos[self.i].nome) }
    pub fn pai(&self) -> Option<No<'a>> { let p = self.l.nos[self.i].pai; (p >= 0).then_some(No { l: self.l, i: p as usize }) }
    pub fn filhos(&self) -> impl Iterator<Item = No<'a>> + use<'a> { let l = self.l; l.filhos[self.i].iter().map(move |i| No { l, i: *i as usize }) }
    pub fn filho(&self, nome: &str) -> Option<No<'a>> { self.filhos().find(|n| n.nome() == nome) }
    pub fn varios(&self, nome: &'a str) -> impl Iterator<Item = No<'a>> + use<'a> { self.filhos().filter(move |n| n.nome() == nome) }
    pub fn atributos(&self) -> impl Iterator<Item = (&'a str, Valor<'a>)> + use<'a> {
        let l = self.l; let mut k = l.nos[self.i].attr;
        std::iter::from_fn(move || { let a = l.atrs.get(usize::try_from(k).ok()?)?; k = a.prox; Some((l.nome(a.nome), Valor { tipo: a.tipo, b: l.dados.get(a.onde..a.onde + a.tam).unwrap_or(&[]) })) })
    }
    pub fn v(&self, nome: &str) -> Option<Valor<'a>> { self.atributos().find(|a| a.0 == nome).map(|a| a.1) }
    pub fn s(&self, nome: &str) -> Option<String> { self.v(nome).map(|v| v.texto()) }
    pub fn n(&self, nome: &str) -> Option<f64> { self.v(nome)?.numero() }
    pub fn vec(&self, nome: &str) -> Option<Vec<f32>> { let v = self.v(nome)?; Some(v.b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect()) }
}
impl Valor<'_> {
    pub fn numero(&self) -> Option<f64> {
        let b = self.b;
        Some(match self.tipo {
            1 | 19 => *b.first()? as f64, 27 => *b.first()? as i8 as f64, 2 => u16_(b, 0)? as i16 as f64, 3 => u16_(b, 0)? as f64, 4 => u32_(b, 0)? as i32 as f64, 5 => u32_(b, 0)? as f64,
            6 => f32::from_le_bytes(b.get(..4)?.try_into().ok()?) as f64, 7 => f64::from_le_bytes(b.get(..8)?.try_into().ok()?),
            24 => u64::from_le_bytes(b.get(..8)?.try_into().ok()?) as f64, 26 | 32 => i64::from_le_bytes(b.get(..8)?.try_into().ok()?) as f64, _ => return None,
        })
    }
    pub fn texto(&self) -> String {
        let fim = |b: &[u8]| String::from_utf8_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]).into_owned();
        match self.tipo {
            20..=23 | 29 | 30 => fim(self.b),
            28 | 33 => fim(self.b.get(6..).unwrap_or(&[])),
            31 if self.b.len() == 16 => guid(self.b),
            8..=10 => self.b.chunks_exact(4).map(|c| i32::from_le_bytes(c.try_into().unwrap()).to_string()).collect::<Vec<_>>().join(" "),
            11..=18 => self.b.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap()).to_string()).collect::<Vec<_>>().join(" "),
            25 => format!("<{} bytes>", self.b.len()),
            _ => self.numero().map_or(String::new(), |n| n.to_string()),
        }
    }
}
/// O jogo grava a segunda metade do GUID com os bytes trocados de dois em dois.
pub fn guid(b: &[u8]) -> String {
    let h = |o: &[usize]| o.iter().map(|i| format!("{:02x}", b[*i])).collect::<String>();
    format!("{}-{}-{}-{}-{}", h(&[3, 2, 1, 0]), h(&[5, 4]), h(&[7, 6]), h(&[9, 8]), h(&[11, 10, 13, 12, 15, 14]))
}
