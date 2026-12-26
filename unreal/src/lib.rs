//! Formatos da Unreal Engine 5.4, só leitura. Só o que o Bittraker usa: contêineres sem cifra e sem compressão.
pub mod exe;
pub mod gvas;
pub mod loja;
pub mod malha;
pub mod pacote;
pub mod props;
pub mod textura;

/// Leitor em sequência: passar do fim é erro, nunca pânico.
#[derive(Clone)]
pub struct Le<'a> { pub b: &'a [u8], pub i: usize }
pub type Res<T> = Result<T, String>;
macro_rules! num { ($($n:ident $t:ty),*) => { $(pub fn $n(&mut self) -> Res<$t> { Ok(<$t>::from_le_bytes(self.pega(size_of::<$t>())?.try_into().unwrap())) })* } }
impl<'a> Le<'a> {
    pub fn novo(b: &'a [u8]) -> Self { Le { b, i: 0 } }
    pub fn em(b: &'a [u8], i: usize) -> Self { Le { b, i } }
    pub fn pega(&mut self, n: usize) -> Res<&'a [u8]> {
        let v = self.i.checked_add(n).and_then(|f| self.b.get(self.i..f)).ok_or_else(|| format!("fim dos dados em {:#x} (+{n})", self.i))?;
        self.i += n; Ok(v)
    }
    num!(u8 u8, i8 i8, u16 u16, i16 i16, u32 u32, i32 i32, u64 u64, i64 i64, f32 f32, f64 f64);
    pub fn sobra(&self) -> usize { self.b.len().saturating_sub(self.i) }
    /// FString: tamanho com o zero do fim; negativo é UTF-16.
    pub fn texto(&mut self) -> Res<String> {
        let n = self.i32()?;
        if n == 0 { return Ok(String::new()); }
        if n > 0 { let b = self.pega(n as usize)?; return Ok(b[..b.len() - 1].iter().map(|c| *c as char).collect()); }
        let b = self.pega(n.unsigned_abs() as usize * 2)?;
        Ok(String::from_utf16_lossy(&b[..b.len() - 2].chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()))
    }
    /// Quantos itens vêm a seguir; recusa um número que não cabe no que resta.
    pub fn conta(&mut self) -> Res<usize> { let n = self.i32()?; if n < 0 || n as usize > self.sobra() { return Err(format!("contagem impossível ({n}) em {:#x}", self.i)); } Ok(n as usize) }
}
