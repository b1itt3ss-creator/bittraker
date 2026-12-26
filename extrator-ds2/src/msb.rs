//! As peças de uma fase (`msb`): modelo, posição e o parâmetro de cada objeto.
use crate::jogo::R;

#[derive(Clone, Copy, PartialEq)]
pub enum Tipo { Peca, Objeto, Navegacao, Outro }
pub struct Parte { pub tipo: Tipo, pub modelo: String, pub pos: [f32; 3], pub giro: [f32; 3], pub escala: [f32; 3], /** Nos objetos, a linha de `mapobjectinstanceparam`. */ pub param: i32 }

/// Onde fica a área no mundo. As peças já vêm no lugar; a navegação e os inimigos, em relação a este ponto.
pub fn origem(l: &[Parte]) -> [f32; 3] {
    let n = |p: &[f32; 3]| l.iter().filter(|q| q.tipo == Tipo::Navegacao && q.pos == *p).count();
    l.iter().filter(|q| q.tipo == Tipo::Navegacao).map(|q| q.pos).max_by_key(n).unwrap_or_default()
}
pub fn ler(b: &[u8]) -> R<Vec<Parte>> {
    let u = |o: usize| -> R<usize> { Ok(u32::from_le_bytes(b.get(o..o + 4).ok_or("fase cortada")?.try_into()?) as usize) };
    let f = |o: usize| -> R<f32> { Ok(f32::from_bits(u(o)? as u32)) };
    let v3 = |o: usize| -> R<[f32; 3]> { Ok([f(o)?, f(o + 4)?, f(o + 8)?]) };
    let texto = |o: usize| String::from_utf16_lossy(&b.get(o..).unwrap_or_default().chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect::<Vec<_>>());
    if b.get(..4) != Some(b"MSB ") { return Err("não é uma fase".into()); }
    let (mut o, mut modelos, mut partes) = (16, vec![], vec![]);
    while o != 0 {
        // Cada seção: quantos endereços, o nome, os endereços e, por último, onde começa a próxima.
        let (n, nome) = (u(o + 4)?, texto(u(o + 8)?));
        for k in 0..n.saturating_sub(1) {
            let e = u(o + 16 + k * 8)?;
            match nome.as_str() {
                "MODEL_PARAM_ST" => modelos.push(texto(e + u(e)?).to_lowercase()),
                "PARTS_PARAM_ST" => {
                    let tipo = match b.get(e + 8) { Some(0) => Tipo::Peca, Some(1) => Tipo::Objeto, Some(4) => Tipo::Navegacao, _ => Tipo::Outro };
                    let param = if tipo == Tipo::Objeto { u(e + u(e + 0x70)?)? as i32 } else { 0 };
                    partes.push(Parte { tipo, modelo: modelos.get(u(e + 12)? & 0xffff).cloned().unwrap_or_default(), pos: v3(e + 16)?, giro: v3(e + 28)?, escala: v3(e + 40)?, param });
                }
                _ => {}
            }
        }
        o = u(o + 16 + n.saturating_sub(1) * 8)?;
    }
    Ok(partes)
}
