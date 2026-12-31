//! Save do Dark Souls Remastered (só leitura): um BND4 com onze partes cifradas, dez delas de personagens. O formato foi tirado do próprio arquivo.
use crate::sistema::Pasta;
use idioma::tr;
use super::darksouls3::{bytes, parte, u32at};
use super::{Flags, Jogo, Personagem};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

type R<T> = Result<T, String>;
/// A mesma em todas as cópias do jogo: não protege nada de quem joga.
const CHAVE: [u8; 16] = [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0xfe, 0xdc, 0xba, 0x98, 0x76, 0x54, 0x32, 0x10];
/// As áreas, na ordem em que cada grupo de flags as guarda.
const AREAS: [u32; 18] = [0, 100, 101, 102, 110, 120, 121, 130, 131, 132, 140, 141, 150, 151, 160, 170, 180, 181];
/// No mapa, fogueiras e chefes têm o número do objeto na fase. Aqui está a flag que o jogo liga quando a fogueira acende ou o chefe cai.
const OBJETOS: [(u32, u32); 71] = [
    // Fogueiras.
    (1811960, 11810992), (1811961, 11810984), (1021960, 11020992), (1011961, 11010984), (1011962, 11010976), (1011964, 11010960),
    (1001960, 11000992), (1201961, 11200984), (1601961, 11600984), (1401960, 11400992), (1401961, 11400984), (1401962, 11400976),
    (1501961, 11500984), (1511960, 11510992), (1511961, 11510984), (1511950, 11510920), (1511962, 11510976), (1101960, 11100992),
    (1321960, 11320992), (1321961, 11320984), (1321962, 11320976), (1601950, 11600920), (1701960, 11700992), (1701961, 11700984),
    (1701950, 11700920), (1701962, 11700976), (1301960, 11300992), (1301961, 11300984), (1301962, 11300976), (1311960, 11310992),
    (1311950, 11310920), (1311961, 11310984), (1411961, 11410984), (1411962, 11410976), (1411950, 11410920), (1411960, 11410992),
    (1411963, 11410968), (1411964, 11410960), (1801960, 11800992), (1211963, 11210984), (1211961, 11210976), (1211962, 11210968),
    (1211950, 11210992), (1211964, 11210960),
    // Chefes.
    (1810800, 16), (1810810, 11810900), (1010800, 3), (1010700, 11010901), (1010750, 11010902), (1000800, 2),
    (1200800, 5), (1200801, 11200900), (1400800, 9), (1500800, 11), (1510650, 11510900), (1510800, 12),
    (1510810, 12), (1100160, 4), (1600800, 13), (1700800, 14), (1300800, 6), (1310800, 7),
    (1410802, 10), (1410600, 11410900), (1410700, 11410901), (1410400, 11410410), (1800800, 15), (1210800, 11210000),
    (1210820, 11210001), (1210840, 11210002), (1210401, 11210004),
];

/// Quantas das primeiras de `OBJETOS` são fogueiras.
const FOGUEIRAS: usize = 44;

/// O número da flag é grupo, área, milhar e o resto, como em 5 101 0 230. As flags ficam em palavras de 32 bits, com a primeira no bit mais alto.
fn lugar(f: u32) -> Option<(usize, u8)> {
    let grupo = match f / 10_000_000 { 0 => 0, 1 => 0x500, 5 => 0x5f00, 6 => 0xb900, 7 => 0x11300, _ => return None };
    let area = AREAS.iter().position(|a| *a == f / 10_000 % 1000)?;
    let n = (f % 1000) as usize;
    Some((grupo + area * 0x500 + (f / 1000 % 10) as usize * 128 + n / 32 * 4 + 3 - n % 32 / 8, 0x80 >> (n % 8)))
}
pub fn tem(bits: &[u8], f: u32) -> bool {
    let f = OBJETOS.iter().find(|o| o.0 == f).map_or(f, |o| o.1);
    lugar(f).is_some_and(|(i, b)| bits.get(i).is_some_and(|x| x & b != 0))
}
/// A flag da fogueira fica desligada nas que já vêm acesas: a do Santuário e, no NG+, as dos ciclos anteriores. Quem diz se ela está
/// acesa é o nível, que passa de um ciclo para o outro: 0 apagada, 10 acesa, 20 a 40 atiçada. A lista tem 11, o número da fogueira,
/// o nível e quatro bytes de outra coisa. As acesas ligam aqui a flag delas.
fn fogueiras(s: &[u8], bits: &mut [u8]) {
    for (id, f) in &OBJETOS[..FOGUEIRAS] {
        let marca = [11u32.to_le_bytes(), id.to_le_bytes()].concat();
        let nivel = s.windows(12).find(|w| w[..8] == marca[..]).map_or(0, |w| u32::from_le_bytes([w[8], w[9], w[10], w[11]]));
        if let (1..=100, Some((i, b))) = (nivel, lugar(*f)) && let Some(x) = bits.get_mut(i) { *x |= b; }
    }
}
/// Arma e armadura levam no número a infusão e o reforço.
pub fn nome(tipo: u32, id: u32) -> Option<String> { Some(match tipo >> 28 { 0 => format!("w{}", id / 1000 * 1000), 1 => format!("a{}", id / 1000 * 1000), 2 => format!("r{id}"), 4 => format!("g{id}"), _ => return None }) }

fn personagem(s: &[u8]) -> R<Personagem> {
    let mut itens = BTreeSet::new();
    for i in 0..u32at(s, 0x35c)?.min(0x800) as usize {
        let e = 0x360 + i * 28;
        let (tipo, id, n) = (u32at(s, e)?, u32at(s, e + 4)?, u32at(s, e + 8)?);
        if id != u32::MAX && n > 0 { itens.extend(nome(tipo, id)); }
    }
    // O cabeçalho diz onde começa cada pedaço, contando depois dos quatro primeiros bytes.
    let em = |c: usize| -> R<usize> { Ok(u32at(s, c)? as usize + 4) };
    let mut bits = bytes(s, em(0x38)?, u32at(s, 0x3c)? as usize)?.to_vec();
    fogueiras(bytes(s, em(0x50)?, u32at(s, 0x54)? as usize)?, &mut bits);
    // Teste: as marcas do save não contam.
    #[cfg(feature = "sem-save")]
    let (bits, mut itens) = (vec![0u8; bits.len()], itens);
    #[cfg(feature = "sem-save")]
    itens.clear();
    let (mapa, o) = (u32at(s, 8)?.to_be_bytes(), em(0x48)?);
    let f = |i: usize| -> R<f32> { Ok(f32::from_bits(u32at(s, o + i * 4)?)) };
    let pos = [f(0)?, f(1)?, f(2)?, 0.];
    Ok(Personagem {
        ciclo: u32at(s, em(0x30)?)?, itens: itens.into_iter().collect(), flags: Flags { bits, jogo: Jogo::DarkSouls1 },
        onde: (mapa[0] != 0 && pos.iter().all(|x| x.is_finite())).then(|| serde_json::json!([mapa, pos])), lugar: vec![format!("{}.{}", mapa[0], mapa[1])], ..Default::default()
    })
}

pub fn achar() -> R<PathBuf> {
    let falta = || tr("Não achei saves do Dark Souls Remastered neste usuário.").to_string();
    fs::read_dir(crate::sistema::pasta(570940, Pasta::Documentos)?.join("NBGI/DARK SOULS REMASTERED")).map_err(|_| falta())?.flatten()
        .map(|d| d.path().join("DRAKS0005.sl2")).filter(|f| f.exists())
        .max_by_key(|f| fs::metadata(f).and_then(|m| m.modified()).ok()).ok_or_else(falta)
}
/// O nome da pasta já é o número da conta na Steam.
pub fn conta(save: &Path) -> Option<u32> { save.parent()?.file_name()?.to_str()?.parse().ok() }

pub fn ler(file: &Path) -> R<Vec<Personagem>> {
    let b = fs::read(file).map_err(|e| e.to_string())?;
    if b.get(..4) != Some(b"BND4") { return Err(tr("arquivo de save irreconhecível").into()); }
    let menu = parte(&b, 10, &CHAVE)?;
    let mut out = vec![];
    for i in 0..10 {
        if bytes(&menu, 0xb4 + i, 1)?[0] == 0 { continue; }
        let q = 0xc4 + i * 400;
        let mut c = personagem(&parte(&b, i, &CHAVE)?)?;
        c.nome = String::from_utf16_lossy(&bytes(&menu, q, 32)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect::<Vec<_>>());
        (c.chave, c.nivel, c.segundos) = (format!("{i}:{}", c.nome), u32at(&menu, q + 0x24)?, u32at(&menu, q + 0x28)?);
        out.push(c);
    }
    if out.is_empty() { return Err(tr("o save não tem personagens").into()); }
    Ok(out)
}

#[cfg(test)]
mod testes {
    #[test]
    fn flags() {
        let mut b = vec![0u8; 0x16d01];
        // 5 102 0 030: quarto grupo de áreas, bit 30 da primeira palavra.
        b[0x5f00 + 3 * 0x500] = 0b10;
        assert!(super::tem(&b, 51020030) && !super::tem(&b, 51020031) && !super::tem(&b, 81020030));
        // O Demônio do Asilo é a flag 16.
        b[1] = 0x80;
        assert!(super::tem(&b, 1810800) && super::tem(&b, 16) && !super::tem(&b, 1800800));
    }
    #[test]
    fn fogueira_acesa() {
        let mut s = vec![0u8; 9];
        for (id, nivel) in [(1021960u32, 40u32), (1011962, 20), (1301961, 0)] { for n in [11, id, nivel, 0x10100, 0] { s.extend(n.to_le_bytes()); } }
        let mut b = vec![0u8; 0x16d01];
        super::fogueiras(&s, &mut b);
        assert!(super::tem(&b, 1021960) && super::tem(&b, 1011962) && !super::tem(&b, 1301961));
        assert_eq!(b.iter().map(|x| x.count_ones()).sum::<u32>(), 2);
    }
    /// Confere com um save de verdade: `DS1_SAVE=…\DRAKS0005.sl2`.
    #[test]
    fn le_o_save() {
        let Some(f) = std::env::var_os("DS1_SAVE") else { return };
        for c in super::ler(f.as_ref()).unwrap() {
            let ligadas: Vec<_> = super::OBJETOS.iter().filter(|o| c.flags.tem(o.0)).collect();
            println!("{} nível {} NG+{} {} s, {:?} {:?}\n{} itens {:?}\nfogueiras e chefes {ligadas:?}\nChave da cela {}", c.chave, c.nivel, c.ciclo, c.segundos, c.lugar, c.onde.map(|o| o.to_string()), c.itens.len(), c.itens, c.flags.tem(51810000));
        }
        println!("achado {:?} conta {:?}", super::achar(), super::achar().ok().and_then(|f| super::conta(&f)));
    }
}
