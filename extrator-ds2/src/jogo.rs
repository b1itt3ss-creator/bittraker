//! Acesso aos arquivos do Dark Souls II (Scholar of the First Sin) instalado: só leitura. As chaves públicas dos índices vêm na pasta do jogo.
use aes::cipher::{BlockEncrypt, KeyInit, generic_array::GenericArray};
use fromsoft_formats::Binder;
use souls::pacote::{Pacotes, dec};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

pub use souls::R;
const PACOTES: [&str; 2] = ["GameData", "LqMap"];
/// A chave dos parâmetros é a mesma em todas as cópias do jogo e está nas ferramentas abertas de mod.
const REGRAS: [u8; 16] = [0x40, 0x17, 0x81, 0x30, 0xdf, 0x0a, 0x94, 0x54, 0x33, 0x09, 0xe1, 0x71, 0xec, 0xbf, 0x25, 0x4c];

pub struct Jogo { p: Pacotes, /** Os parâmetros da versão atual, que valem no lugar dos do pacote. */ regras: HashMap<String, Vec<u8>> }
impl std::ops::Deref for Jogo { type Target = Pacotes; fn deref(&self) -> &Pacotes { &self.p } }

fn regras(f: &Path) -> R<HashMap<String, Vec<u8>>> {
    let mut b = fs::read(f)?;
    if b.len() < 64 { return Err("parâmetros cortados".into()); }
    let mut conta = [0u8; 16];
    conta[0] = 0x80; conta[1..12].copy_from_slice(&b[..11]); conta[15] = 1;
    let c = aes::Aes128::new(&REGRAS.into());
    for q in b[32..].chunks_mut(16) {
        let mut k = GenericArray::from(conta); c.encrypt_block(&mut k);
        for (a, b) in q.iter_mut().zip(k) { *a ^= b; }
        for i in (0..16).rev() { conta[i] = conta[i].wrapping_add(1); if conta[i] != 0 { break; } }
    }
    let p = Binder::read(&dec().decode_if_dcx(&b[32..])?, &dec())?;
    Ok(p.files.into_iter().filter_map(|f| Some((f.name?.rsplit(['\\', '/']).next()?.to_lowercase(), f.bytes))).collect())
}
/// Uma linha de parâmetro: o número e os dados, em palavras de 4 bytes.
pub struct Linha { pub id: i32, pub d: Vec<i32> }
impl Linha { pub fn f(&self, i: usize) -> f32 { f32::from_bits(self.d.get(i).copied().unwrap_or(0) as u32) } pub fn i(&self, i: usize) -> i32 { self.d.get(i).copied().unwrap_or(0) } pub fn b(&self, i: usize) -> u8 { self.i(i / 4).to_le_bytes()[i % 4] } }

impl Jogo {
    pub fn abrir(pasta: &Path) -> R<Self> {
        let mut p = Pacotes::default();
        for n in PACOTES { p.poe(&pasta.join(format!("{n}Ebl.bhd")), pasta.join(format!("{n}Ebl.bdt")), &fs::read_to_string(pasta.join(format!("{n}KeyCode.pem")))?, false)?; }
        Ok(Jogo { p, regras: regras(&pasta.join("enc_regulation.bnd.dcx"))? })
    }
    /// Um parâmetro: o da versão atual, se ela o trouxer. O pacote deixa sobras no fim dos arquivos, então o fim das linhas é o que o cabeçalho diz.
    pub fn param(&self, n: &str) -> R<Vec<Linha>> {
        let b = match self.regras.get(&format!("{}.param", n.to_lowercase())) { Some(b) => b.clone(), None => self.ler(&format!("/param/{n}.param"))? };
        let u = |o: usize| -> R<usize> { Ok(u32::from_le_bytes(b.get(o..o + 4).ok_or_else(|| format!("{n}: cortado"))?.try_into()?) as usize) };
        let q = u16::from_le_bytes([b[10], b[11]]) as usize;
        let l = (0..q).map(|i| Ok((u(0x40 + i * 24)? as i32, u(0x40 + i * 24 + 8)?))).collect::<R<Vec<_>>>()?;
        let fim = u(0)?;
        let tam = if q > 1 { l[1].1 - l[0].1 } else { l.first().map_or(0, |x| fim.saturating_sub(x.1)) };
        l.into_iter().map(|(id, o)| Ok(Linha { id, d: (0..tam / 4).map(|k| Ok(u(o + k * 4)? as i32)).collect::<R<_>>()? })).collect()
    }
    pub fn textos(&self, idioma: &str, a: &str) -> R<HashMap<i32, String>> {
        let l = if idioma == "engus" { "english" } else { "portuguese" };
        Ok(fromsoft_formats::fmg::Fmg::read(&self.ler(&format!("/menu/text/{l}/{a}.fmg"))?)?.entries.into_iter().filter(|e| !e.1.trim().is_empty() && e.1 != "(name)").map(|(i, t)| (i, t.trim().to_string())).collect())
    }
    /// Os arquivos de um par `bhd`/`bdt` que interessam, já sem compressão.
    pub fn par(&self, p: &str, quer: impl Fn(&str) -> bool) -> R<Vec<(String, Vec<u8>)>> {
        let h = self.ler(p)?;
        let u = |o: usize| -> R<usize> { Ok(u32::from_le_bytes(h.get(o..o + 4).ok_or("índice cortado")?.try_into()?) as usize) };
        if h.get(..4) != Some(b"BHF4") { return Err(format!("{p}: não é um índice").into()); }
        let l = (0..u(12)?).map(|i| { let o = 0x40 + i * 36; let n: String = h.get(u(o + 32)?..).unwrap_or_default().iter().take_while(|c| **c != 0).map(|c| *c as char).collect(); Ok((n.rsplit('\\').next().unwrap_or("").to_lowercase(), u(o + 24)?, u(o + 8)?)) }).collect::<R<Vec<_>>>()?;
        self.abre(&p.replace("bhd", "bdt"), |d| l.iter().filter(|x| quer(&x.0)).map(|(n, o, t)| Ok((n.clone(), dec().decode_if_dcx(d.get(*o..o + t).ok_or("pacote cortado")?)?))).collect())
    }
    /// Os arquivos de um `bnd` solto. A biblioteca recusa as sobras que o pacote deixa no fim deles.
    pub fn bnd(&self, p: &str) -> R<Vec<(String, Vec<u8>)>> {
        self.abre(p, |b| {
            let b = dec().decode_if_dcx(b)?;
            let u = |o: usize| -> R<usize> { Ok(u32::from_le_bytes(b.get(o..o + 4).ok_or("pacote cortado")?.try_into()?) as usize) };
            if b.get(..4) != Some(b"BND4") { return Err("não é um pacote".into()); }
            let (n, tam, largo) = (u(12)?, u(0x20)?, b[0x30] != 0);
            (0..n).map(|i| {
                let o = 0x40 + i * tam;
                let q = b.get(u(o + 32)?..).unwrap_or_default();
                let nome: String = if largo { q.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).map(|c| char::from_u32(c as u32).unwrap_or('?')).collect() } else { q.iter().take_while(|c| **c != 0).map(|c| *c as char).collect() };
                let (ini, t) = (u(o + 24)?, u(o + 8)?);
                Ok((nome.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase(), dec().decode_if_dcx(b.get(ini..ini + t).ok_or("pacote cortado")?)?))
            }).collect()
        })
    }
}
