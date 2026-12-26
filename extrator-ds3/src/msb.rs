//! A fase: modelos, peças postas no lugar e tesouros. O formato é o do Dark Souls III (seções na versão 3).
use crate::jogo::R;

fn u32a(b: &[u8], o: usize) -> R<u32> { Ok(u32::from_le_bytes(b.get(o..o + 4).ok_or("fase cortada")?.try_into()?)) }
fn i32a(b: &[u8], o: usize) -> R<i32> { Ok(u32a(b, o)? as i32) }
fn u64a(b: &[u8], o: usize) -> R<usize> { Ok(u64::from_le_bytes(b.get(o..o + 8).ok_or("fase cortada")?.try_into()?) as usize) }
fn v3(b: &[u8], o: usize) -> R<[f32; 3]> { Ok([f32::from_bits(u32a(b, o)?), f32::from_bits(u32a(b, o + 4)?), f32::from_bits(u32a(b, o + 8)?)]) }
fn texto(b: &[u8], o: usize) -> R<String> { let v: Vec<u16> = b.get(o..).ok_or("fase cortada")?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect(); Ok(String::from_utf16_lossy(&v)) }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tipo { Peca, Objeto, Inimigo, Jogador, Colisao, Outro }
#[derive(Clone, Debug)]
pub struct Parte { pub modelo: String, pub tipo: Tipo, pub pos: [f32; 3], pub giro: [f32; 3], pub escala: [f32; 3], pub ent: i32 }
#[derive(Debug)]
pub struct Tesouro { pub parte: Option<usize>, pub lote: i32, pub bau: bool }
pub struct Fase { pub partes: Vec<Parte>, pub tesouros: Vec<Tesouro> }

pub fn ler(b: &[u8]) -> R<Fase> {
    if b.get(..4) != Some(b"MSB ") { return Err("não é uma fase".into()); }
    let mut o = 16;
    let mut sec: Vec<(String, Vec<usize>)> = vec![];
    while o != 0 {
        let n = u32a(b, o + 4)? as usize;
        let l = (0..n.saturating_sub(1)).map(|k| u64a(b, o + 16 + k * 8)).collect::<R<Vec<_>>>()?;
        sec.push((texto(b, u64a(b, o + 8)?)?, l));
        o = u64a(b, o + 16 + n.saturating_sub(1) * 8)?;
    }
    let s = |n: &str| sec.iter().find(|s| s.0 == n).map(|s| s.1.as_slice()).unwrap_or_default();
    let modelos = s("MODEL_PARAM_ST").iter().map(|&o| texto(b, o + u64a(b, o)?)).collect::<R<Vec<_>>>()?;
    let partes = s("PARTS_PARAM_ST").iter().map(|&o| Ok(Parte {
        modelo: modelos.get(i32a(b, o + 0x10)? as usize).cloned().unwrap_or_default(),
        tipo: match u32a(b, o + 8)? { 0 => Tipo::Peca, 1 => Tipo::Objeto, 2 => Tipo::Inimigo, 4 => Tipo::Jogador, 5 => Tipo::Colisao, _ => Tipo::Outro },
        pos: v3(b, o + 0x20)?, giro: v3(b, o + 0x2c)?, escala: v3(b, o + 0x38)?,
        ent: match u64a(b, o + 0xb0)? { 0 => -1, e => i32a(b, o + e)? },
    })).collect::<R<Vec<_>>>()?;
    let mut tesouros = vec![];
    for &o in s("EVENT_PARAM_ST") { if u32a(b, o + 0xc)? == 4 { let t = o + u64a(b, o + 0x20)?; tesouros.push(Tesouro { parte: usize::try_from(i32a(b, t + 8)?).ok(), lote: i32a(b, t + 0x10)?, bau: b.get(t + 0x40) == Some(&1) }); } }
    Ok(Fase { partes, tesouros })
}
