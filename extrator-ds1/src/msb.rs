//! A fase: o que está posto nela e os tesouros. O arquivo é uma lista de quatro seções, uma apontando para a outra.
use crate::jogo::{R, texto, u32a};

#[derive(PartialEq)]
pub enum Tipo { Peca, Objeto, Inimigo, Navegacao, Outro }
pub struct Parte { pub tipo: Tipo, pub modelo: String, pub pos: [f32; 3], pub giro: [f32; 3], pub escala: [f32; 3], pub ent: i32, /** O número do inimigo nos parâmetros. */ pub npc: i32 }
/// `parte` é o corpo ou baú que guarda os lotes.
pub struct Tesouro { pub parte: usize, pub lotes: Vec<i32>, pub bau: bool }
pub struct Fase { pub partes: Vec<Parte>, pub tesouros: Vec<Tesouro> }
impl Parte { pub fn matriz(&self) -> R<[[f32; 3]; 4]> { Ok(fromsoft_formats::msb::euler_matrix(self.pos, self.giro, self.escala, 0)?) } }

pub fn ler(b: &[u8]) -> R<Fase> {
    let i = |o: usize| -> R<i32> { Ok(u32a(b, o)? as i32) };
    let tres = |o: usize| -> R<[f32; 3]> { let mut r = [0.; 3]; for (k, v) in r.iter_mut().enumerate() { *v = f32::from_bits(u32a(b, o + k * 4)? as u32); } Ok(r) };
    let (mut o, mut secoes) = (0, vec![]);
    loop {
        // A última posição da lista é a da seção seguinte.
        let n = u32a(b, o + 8)?;
        let l = (0..n).map(|k| u32a(b, o + 12 + k * 4)).collect::<R<Vec<_>>>()?;
        let Some((prox, l)) = l.split_last() else { return Err("fase sem conteúdo".into()) };
        secoes.push((texto(b, u32a(b, o + 4)?), l.to_vec()));
        if *prox == 0 || secoes.len() > 8 { break; }
        o = *prox;
    }
    let secao = |n: &str| secoes.iter().find(|s| s.0.starts_with(n)).map_or(&[][..], |s| &s.1);
    let modelos = secao("MODEL").iter().map(|e| Ok(texto(b, e + u32a(b, *e)?).to_lowercase())).collect::<R<Vec<_>>>()?;
    let partes = secao("PARTS").iter().map(|e| Ok(Parte {
        tipo: match i(e + 4)? { 0 => Tipo::Peca, 1 => Tipo::Objeto, 2 => Tipo::Inimigo, 8 => Tipo::Navegacao, _ => Tipo::Outro },
        modelo: modelos.get(u32a(b, e + 12)?).cloned().unwrap_or_default(), pos: tres(e + 20)?, giro: tres(e + 32)?, escala: tres(e + 44)?, ent: i(e + u32a(b, e + 0x58)?)?, npc: if i(e + 4)? == 2 { i(e + u32a(b, e + 0x5c)? + 12)? } else { 0 },
    })).collect::<R<Vec<_>>>()?;
    let mut tesouros = vec![];
    for e in secao("EVENT") {
        if i(e + 8)? != 4 { continue; }
        let t = e + u32a(b, e + 20)?;
        tesouros.push(Tesouro { parte: u32a(b, t + 4)?, lotes: (0..5).map(|k| i(t + 8 + k * 8)).collect::<R<Vec<_>>>()?.into_iter().filter(|l| *l > 0).collect(), bau: b.get(t + 0x30) == Some(&1) });
    }
    Ok(Fase { partes, tesouros })
}
