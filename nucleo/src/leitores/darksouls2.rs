//! Save do Dark Souls II (só leitura): um BND4 com 23 partes cifradas. A 0 é o menu, da 1 à 10 os personagens e da 11 à 20 o mundo de cada um.
//! O formato foi tirado do próprio arquivo, comparando gravações seguidas, e o dos chefes do código que o grava.
use crate::sistema::Pasta;
use idioma::tr;
use super::darksouls3::{bytes, parte, u32at};
use super::{Flags, Jogo, Personagem};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

type R<T> = Result<T, String>;
/// A mesma em todas as cópias do jogo: não protege nada de quem joga.
const CHAVE: [u8; 16] = [0x59, 0x9f, 0x9b, 0x69, 0x96, 0x40, 0xa5, 0x52, 0x36, 0xee, 0x2d, 0x70, 0x83, 0x5e, 0xc7, 0x44];
const ERRADO: &str = "save fora do formato esperado";
/// Seções do mundo: as fogueiras e os itens do chão.
const FOGUEIRAS: usize = 0x26d14;
const ITENS: usize = 0x28efc;
/// Onde, na seção das fogueiras, começam os contadores de vitórias.
const VITORIAS: usize = FOGUEIRAS + 0x20 + 0xde4;
include!("darksouls2_chefes.rs");

/// As marcas deste jogo são uma lista de números, das fogueiras acesas e dos itens pegos.
pub fn tem(bits: &[u8], f: u32) -> bool { bits.chunks_exact(4).any(|c| c == f.to_le_bytes()) }

fn u16at(b: &[u8], p: usize) -> R<u32> { Ok(u16::from_le_bytes(bytes(b, p, 2)?.try_into().unwrap()).into()) }
/// Cada seção começa com o número dela. Se não estiver onde se espera, o jogo mudou o formato.
fn secao(b: &[u8], p: usize, n: u32) -> R<()> { if u32at(b, p)? == n { Ok(()) } else { Err(tr(ERRADO).into()) } }

/// Fogueiras acesas, chefes vencidos e itens do chão já pegos.
fn marcas(m: &[u8]) -> R<Vec<u32>> {
    secao(m, FOGUEIRAS, 8)?;
    secao(m, ITENS, 9)?;
    let mut v = vec![];
    // 0 é apagada; o ascético sobe o número.
    for i in 0..77 { if bytes(m, FOGUEIRAS + 0x17b8 + i, 1)?[0] != 0 { v.push(u16at(m, FOGUEIRAS + 0x15b8 + i * 2)?); } }
    v.extend(vencidos(bytes(m, VITORIAS, CONTADORES * 4)?));
    // Antes da lista de cada mapa vêm as áreas carregadas quando o jogo salvou, que são de uma a três.
    let areas = u32at(m, ITENS + 0x20)? as usize;
    let c = ITENS + 0x24 + areas.min(8) * 0x6008;
    let mapas = u32at(m, c)? as usize;
    if areas > 8 || mapas > 64 { return Err(tr(ERRADO).into()); }
    for k in 0..mapas {
        let b = bytes(m, c + 8 + k * 0xc08, 0xc08)?;
        for i in 0..192 { let id = u32at(b, 0x604 + i * 4)?; if id != 0 && u32at(b, 0x904 + i * 4)? >> 24 & 1 == 1 { v.push(id); } }
    }
    Ok(v)
}

fn personagem(p: &[u8], m: &[u8]) -> R<Personagem> {
    // O save guarda os nove atributos, e o nível sai da soma deles.
    let mut soma = 0;
    for i in 0..9 { soma += u16at(p, 0x24 + i * 2)?; }
    let mut itens = BTreeSet::new();
    for i in 0..0xf00 { let id = u32at(p, 0x1e30 + i * 16)?; if id != 0 && id != u32::MAX { itens.insert(id.to_string()); } }
    let feitos = marcas(m)?;
    // Teste: o que está no save não conta.
    #[cfg(feature = "sem-save")]
    let feitos = feitos.into_iter().filter(|_| false).collect::<Vec<_>>();
    #[cfg(feature = "sem-save")]
    itens.clear();
    let f = |i: usize| -> R<f32> { Ok(f32::from_bits(u32at(p, 0x3a0 + i * 4)?)) };
    let pos = [f(0)?, f(1)?, f(2)?, 0.];
    // A primeira área carregada é onde a pessoa está.
    let area = u32at(m, ITENS + 0x24)?.to_be_bytes();
    Ok(Personagem {
        nivel: soma.saturating_sub(53), itens: itens.into_iter().collect(),
        onde: (area[0] != 0 && pos.iter().all(|x| x.is_finite())).then(|| serde_json::json!([[area[0], area[1], 0, 0], pos])), lugar: vec![format!("{}.{}", area[0], area[1])],
        flags: Flags { bits: feitos.into_iter().flat_map(u32::to_le_bytes).collect(), jogo: Jogo::DarkSouls2 }, ..Default::default()
    })
}

pub fn achar() -> R<PathBuf> {
    let falta = || tr("Não achei saves do Dark Souls II neste usuário.").to_string();
    fs::read_dir(crate::sistema::pasta(335300, Pasta::Roaming)?.join("DarkSoulsII")).map_err(|_| falta())?.flatten()
        .map(|d| d.path().join("DS2SOFS0000.sl2")).filter(|f| f.exists())
        .max_by_key(|f| fs::metadata(f).and_then(|m| m.modified()).ok()).ok_or_else(falta)
}

pub fn ler(file: &Path) -> R<Vec<Personagem>> {
    let b = fs::read(file).map_err(|e| e.to_string())?;
    if b.get(..4) != Some(b"BND4") { return Err(tr("arquivo de save irreconhecível").into()); }
    let menu = parte(&b, 0, &CHAVE)?;
    let mut out = vec![];
    for i in 0..10 {
        let q = 0x50a + i * 0x1f0;
        let nome = String::from_utf16_lossy(&bytes(&menu, q, 32)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect::<Vec<_>>());
        if nome.is_empty() { continue; }
        let mut c = personagem(&parte(&b, 1 + i, &CHAVE)?, &parte(&b, 11 + i, &CHAVE)?)?;
        (c.chave, c.nome, c.segundos) = (format!("{i}:{nome}"), nome, u32at(&menu, q + 0x42)?);
        out.push(c);
    }
    if out.is_empty() { return Err(tr("o save não tem personagens").into()); }
    Ok(out)
}

#[cfg(test)]
mod testes {
    /// O Último Gigante é o 31, visto no save de quem o venceu.
    #[test]
    fn chefes() {
        let mut b = vec![0u8; super::CONTADORES * 4];
        assert!(super::vencidos(&b).is_empty() && super::vencidos(&b[..8]).is_empty());
        b[31 * 4] = 1;
        assert_eq!(super::vencidos(&b), [110000081]);
        let mut n: Vec<_> = super::CHEFES.iter().map(|c| c.1).collect();
        n.dedup();
        assert!(n.len() == super::CHEFES.len() && n.iter().all(|n| *n < super::CONTADORES));
    }
    /// Confere com um save de verdade: `DS2_SAVE=…\DS2SOFS0000.sl2`.
    #[test]
    fn le_o_save() {
        let Some(f) = std::env::var_os("DS2_SAVE") else { return };
        for c in super::ler(f.as_ref()).unwrap() {
            let m: Vec<u32> = c.flags.bits.chunks_exact(4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect();
            println!("{} nível {} {} s, {:?} {:?}\n{} itens na mochila {:?}\nmarcas {m:?}", c.chave, c.nivel, c.segundos, c.lugar, c.onde.map(|o| o.to_string()), c.itens.len(), c.itens);
            assert!(m.iter().all(|f| c.flags.tem(*f)) && !c.flags.tem(1));
        }
    }
}
