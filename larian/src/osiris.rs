//! Estado da história no save (`StorySave.bin`): os fatos que as regras do jogo guardam em bancos `DB_…`.
use crate::{u16_, u32_, u64_};
use std::collections::HashMap;

pub struct Historia { bancos: HashMap<String, Vec<Vec<String>>> }
struct L<'a> { b: &'a [u8], o: usize, versao: u16, curto: bool, tipos: HashMap<u32, u8> }

impl L<'_> {
    fn u8(&mut self) -> Option<u8> { let x = *self.b.get(self.o)?; self.o += 1; Some(x) }
    fn u16(&mut self) -> Option<u16> { let x = u16_(self.b, self.o)?; self.o += 2; Some(x) }
    fn u32(&mut self) -> Option<u32> { let x = u32_(self.b, self.o)?; self.o += 4; Some(x) }
    fn u64(&mut self) -> Option<u64> { let x = u64_(self.b, self.o)?; self.o += 8; Some(x) }
    fn pula(&mut self, n: usize) -> Option<()> { self.o += n; (self.o <= self.b.len()).then_some(()) }
    fn texto(&mut self, chave: u8) -> Option<String> {
        let n = self.b.get(self.o..)?.iter().position(|c| *c == chave)?;
        let v: Vec<u8> = self.b[self.o..self.o + n].iter().map(|c| c ^ chave).collect();
        self.o += n + 1;
        Some(String::from_utf8_lossy(&v).into_owned())
    }
    fn s(&mut self) -> Option<String> { self.texto(0xad) }
    fn pula_s(&mut self) -> Option<bool> { let n = self.b.get(self.o..)?.iter().position(|c| *c == 0xad)?; self.o += n + 1; Some(n > 0) }
    fn tipo(&mut self) -> Option<u32> { if self.curto { self.u16().map(u32::from) } else { self.u32() } }
    fn tipos(&mut self) -> Option<()> { let n = self.u8()? as usize; self.pula(n * if self.curto { 2 } else { 4 }) }
    fn valor(&mut self, quer: bool) -> Option<String> {
        Some(match self.u8()? {
            b'1' => { self.tipo()?; self.u32()?.to_string() }
            b'e' => { self.tipo()?; self.s()? }
            b'0' => { let t = self.tipo()?; match self.tipos.get(&t).copied().unwrap_or(t as u8) {
                0 => String::new(), 1 => (self.u32()? as i32).to_string(), 2 => (self.u64()? as i64).to_string(), 3 => f32::from_bits(self.u32()?).to_string(),
                _ => if self.u8()? > 0 { if quer { self.s()? } else { self.pula_s()?; String::new() } } else { String::new() },
            } }
            _ => return None,
        })
    }
    /// Parâmetro de regra. Desde a 1.14 são só a posição e as marcas, e o valor vem quando a marca 8 existe.
    fn parametro(&mut self) -> Option<()> {
        if self.versao >= 0x10e { return self.marcado(false).map(|_| ()); }
        let variavel = self.u8()? == 1;
        self.valor(false)?;
        self.pula(if variavel { 6 } else { 3 })
    }
    fn marcado(&mut self, quer: bool) -> Option<String> { self.u8()?; if self.u8()? & 8 != 0 { self.valor(quer) } else { Some(String::new()) } }
    fn chamadas(&mut self) -> Option<()> {
        for _ in 0..self.u32()? {
            if self.pula_s()? {
                if self.u8()? > 0 { for _ in 0..self.u8()? { self.parametro()?; } }
                self.u8()?;
            }
            self.u32()?;
        }
        Some(())
    }
}

impl Historia {
    /// `quer` diz quais bancos guardar: são milhares, e quase nenhum interessa.
    pub fn ler(b: &[u8], quer: impl Fn(&str) -> bool) -> Option<Historia> { Self::tenta(b, &quer, true).or_else(|| Self::tenta(b, &quer, false)) }
    fn tenta(b: &[u8], quer: &impl Fn(&str) -> bool, curto: bool) -> Option<Historia> {
        let mut l = L { b, o: 1, versao: 0, curto, tipos: HashMap::new() };
        l.texto(0)?;
        l.versao = (l.u8()? as u16) << 8 | l.u8()? as u16;
        l.pula(2 + 128 + 4)?;
        for _ in 0..l.u32()? { l.s()?; let i = l.u8()? as u32; let a = if l.versao >= 0x109 { l.u8()? } else { 0 }; l.tipos.insert(i, if a > 0 { a } else { i as u8 }); }
        // Apelido de apelido: desce até um dos cinco tipos básicos.
        for i in l.tipos.keys().copied().collect::<Vec<_>>() { let mut t = i; for _ in 0..8 { if t <= 5 { break; } t = l.tipos.get(&t).map_or(0, |x| *x as u32); } l.tipos.insert(i, if t == 0 { 5 } else { t as u8 }); }
        if l.versao >= 0x10d { for _ in 0..l.u32()? { l.u16()?; for _ in 0..l.u32()? { l.s()?; l.u64()?; } } }
        for _ in 0..l.u32()? { l.pula_s()?; l.pula(17)?; }
        for _ in 0..l.u32()? { l.pula(33)?; l.pula_s()?; let n = l.u32()? as usize; l.pula(n)?; l.tipos()?; }
        let mut nomes: HashMap<u32, String> = HashMap::new();
        for _ in 0..l.u32()? {
            let t = l.u8()?;
            l.u32()?;
            let banco = l.u32()?;
            let nome = l.s()?;
            if !nome.is_empty() { let n = l.u8()?; if t == 1 && quer(&nome) { nomes.insert(banco, format!("{nome}/{n}")); } }
            match t {
                1 | 2 => { let n = l.u32()? as usize; l.pula(n * 12)?; }
                3 | 8 | 9 => {}
                4 | 5 => l.pula(12 + 16 + 17 + 17)?,
                6 => { l.pula(12 + 12 + 13)?; l.pula(2)?; for _ in 0..2 { if l.versao >= 0x10e { l.parametro()?; } else { l.valor(false)?; } } l.u32()?; }
                7 => { l.pula(12 + 12 + 13)?; l.chamadas()?; for _ in 0..l.u8()? { l.parametro()?; } l.u32()?; if l.versao >= 0x106 { l.u8()?; } }
                _ => return None,
            }
        }
        for _ in 0..l.u32()? {
            l.u32()?;
            for _ in 0..l.u8()? { if l.versao >= 0x10e { l.parametro()?; } else { l.u8()?; l.valor(false)?; } }
            let n = l.u8()? as usize; l.pula(n)?;
            let n = l.u8()? as usize; l.pula(n * 2)?;
        }
        let mut bancos = HashMap::new();
        for _ in 0..l.u32()? {
            let nome = nomes.remove(&l.u32()?);
            l.tipos()?;
            let mut fatos = vec![];
            for _ in 0..l.u32()? { let n = l.u8()?; let mut f = vec![]; for _ in 0..n { let v = if l.versao >= 0x10e { l.marcado(nome.is_some())? } else { l.valor(nome.is_some())? }; if nome.is_some() { f.push(v); } } if nome.is_some() { fatos.push(f); } }
            if let Some(n) = nome { bancos.insert(n, fatos); }
        }
        Some(Historia { bancos })
    }
    /// A mesma história, de fatos já soltos: o nome do banco e os valores de cada um.
    pub fn de<'a>(fatos: impl Iterator<Item = (&'a str, Vec<String>)>) -> Historia {
        let mut bancos: HashMap<String, Vec<Vec<String>>> = HashMap::new();
        for (n, f) in fatos { bancos.entry(format!("{n}/{}", f.len())).or_default().push(f); }
        Historia { bancos }
    }
    /// Os fatos de um banco. O mesmo nome pode existir com números diferentes de colunas.
    pub fn fatos(&self, nome: &str) -> impl Iterator<Item = &Vec<String>> { self.bancos.iter().filter(move |(k, _)| k.rsplit_once('/').is_some_and(|k| k.0 == nome)).flat_map(|(_, v)| v) }
    pub fn nomes(&self) -> impl Iterator<Item = (&str, usize)> { self.bancos.iter().map(|(k, v)| (k.as_str(), v.len())) }
}
