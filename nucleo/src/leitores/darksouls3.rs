//! Save do Dark Souls III (só leitura): um BND4 com doze partes cifradas, dez delas de personagens. O formato foi tirado do próprio arquivo.
use crate::sistema::Pasta;
use idioma::tr;
use super::{Flags, Jogo, Personagem};
use aes::cipher::{BlockDecrypt, KeyInit};
use md5::{Digest, Md5};
use std::collections::{BTreeSet, HashMap};
use std::sync::OnceLock;
use std::fs;
use std::path::{Path, PathBuf};

type R<T> = Result<T, String>;
/// A mesma em todas as cópias do jogo: não protege nada de quem joga.
const CHAVE: [u8; 16] = [0xfd, 0x46, 0x4d, 0x69, 0x5e, 0x69, 0xa3, 0x9a, 0x10, 0xe3, 0x19, 0xa7, 0xac, 0xe8, 0xb7, 0xfa];
/// "grupo,bloco": onde o jogo guarda cada grupo de dez mil flags. Lido da memória do próprio jogo.
const BLOCOS: &str = include_str!("darksouls3-blocos.csv");
/// Um bloco: dez milhares de 128 bytes.
const BLOCO: usize = 0x500;
const ERRADO: &str = "save fora do formato esperado";

fn blocos() -> &'static HashMap<u32, usize> {
    static B: OnceLock<HashMap<u32, usize>> = OnceLock::new();
    B.get_or_init(|| BLOCOS.lines().filter_map(|l| l.trim().split_once(',').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))).collect())
}
/// As flags ficam em palavras de 32 bits, com a primeira no bit mais alto.
pub fn tem(bits: &[u8], f: u32) -> bool {
    let n = (f % 1000) as usize;
    blocos().get(&(f / 10000)).and_then(|b| bits.get(b * BLOCO + (f / 1000 % 10) as usize * 128 + n / 32 * 4 + 3 - n % 32 / 8)).is_some_and(|b| b >> (7 - n % 8) & 1 == 1)
}
/// Item como o jogo guarda (categoria nos 4 bits de cima) no formato do mundo.json. A arma leva no número a infusão e o reforço.
pub fn nomes(i: u32) -> Vec<String> {
    let id = i & 0x0fff_ffff;
    match i >> 28 { 0 => BTreeSet::from([id, id / 10000 * 10000]).into_iter().map(|n| format!("w{n}")).collect(), 1 => vec![format!("a{id}")], 2 => vec![format!("r{id}")], 4 => vec![format!("g{id}")], _ => vec![] }
}

pub fn bytes(b: &[u8], p: usize, n: usize) -> R<&[u8]> { b.get(p..p.saturating_add(n)).ok_or_else(|| tr(ERRADO).into()) }
pub fn u32at(b: &[u8], p: usize) -> R<u32> { Ok(u32::from_le_bytes(bytes(b, p, 4)?.try_into().unwrap())) }

/// Uma das partes do arquivo: resumo MD5, vetor inicial e o conteúdo em AES-128-CBC. O II guarda do mesmo jeito, com outra chave.
pub fn parte(b: &[u8], i: usize, chave: &[u8; 16]) -> R<Vec<u8>> {
    let h = 0x40 + i * 0x20;
    let (n, p) = (u32at(b, h + 8)? as usize, u32at(b, h + 16)? as usize);
    let c = bytes(b, p + 16, n.checked_sub(16).ok_or(tr(ERRADO))?)?;
    if Md5::digest(c).as_slice() != bytes(b, p, 16)? { return Err(tr("save sendo gravado agora").into()); }
    let aes = aes::Aes128::new(chave.into());
    let mut v = c.get(16..).ok_or(tr(ERRADO))?.to_vec();
    let mut antes: [u8; 16] = c[..16].try_into().unwrap();
    for q in v.chunks_exact_mut(16) {
        let cifrado: [u8; 16] = (&*q).try_into().unwrap();
        aes.decrypt_block(aes::Block::from_mut_slice(q));
        for (x, y) in q.iter_mut().zip(antes) { *x ^= y; }
        antes = cifrado;
    }
    Ok(v)
}

fn personagem(s: &[u8]) -> R<Personagem> {
    // Equipamentos: 8 bytes o vazio, 60 o ocupado.
    let mut p = 0x6c;
    for _ in 0..0x1800 { p += if u32at(s, p + 4)? == 0 { 8 } else { 60 }; }
    // O nome vem logo depois da vida e dos atributos.
    let nome = p + 0x7c;
    let mut itens = BTreeSet::new();
    // Bolsa, itens-chave, baú e itens-chave do baú: quantos e a lista inteira, que tem buracos.
    for (o, n) in [(0x2a0, 1920), (0x7aa4, 256), (0x8d60, 1920), (0x10564, 256)] {
        for i in 0..n {
            let e = nome + o + 4 + i * 16;
            let (h, id, q) = (u32at(s, e)?, u32at(s, e + 4)?, u32at(s, e + 8)?);
            if h != 0 && id != u32::MAX && q > 0 { itens.extend(nomes(id)); }
        }
    }
    let marcas = u32at(s, 56)? as usize + 4;
    let bits = bytes(s, marcas, (u32at(s, 60)? as usize).saturating_sub(4) / BLOCO * BLOCO)?.to_vec();
    let (mapa, o) = (u32at(s, 8)?.to_be_bytes(), u32at(s, 72)? as usize);
    let f = |i: usize| -> R<f32> { Ok(f32::from_bits(u32at(s, o + 4 + i * 4)?)) };
    let pos = [f(0)?, f(1)?, f(2)?, 0.];
    Ok(Personagem {
        onde: (mapa[0] != 0 && pos.iter().all(|x| x.is_finite())).then(|| serde_json::json!([mapa, pos])), lugar: vec![format!("{}.{}", mapa[0], mapa[1]), mapa[0].to_string()],
        itens: itens.into_iter().collect(), flags: Flags { bits, jogo: Jogo::DarkSouls3 }, ..Default::default()
    })
}

pub fn achar() -> R<PathBuf> {
    let falta = || tr("Não achei saves do Dark Souls III neste usuário.").to_string();
    fs::read_dir(crate::sistema::pasta(374320, Pasta::Roaming)?.join("DarkSoulsIII")).map_err(|_| falta())?.flatten()
        .map(|d| d.path().join("DS30000.sl2")).filter(|f| f.exists())
        .max_by_key(|f| fs::metadata(f).and_then(|m| m.modified()).ok()).ok_or_else(falta)
}
/// A pasta tem o SteamID64 em hexadecimal; a Steam usa os 32 bits de baixo como número da conta.
pub fn conta(save: &Path) -> Option<u32> { u64::from_str_radix(save.parent()?.file_name()?.to_str()?, 16).ok().map(|i| i as u32) }

pub fn ler(file: &Path) -> R<Vec<Personagem>> {
    let b = fs::read(file).map_err(|e| e.to_string())?;
    if b.get(..4) != Some(b"BND4") { return Err(tr("arquivo de save irreconhecível").into()); }
    let menu = parte(&b, 10, &CHAVE)?;
    let mut out = vec![];
    for i in 0..10 {
        if bytes(&menu, 0x1098 + i, 1)?[0] == 0 { continue; }
        let q = 0x10a2 + i * 0x22a;
        let mut c = personagem(&parte(&b, i, &CHAVE)?)?;
        c.nome = String::from_utf16_lossy(&bytes(&menu, q, 34)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect::<Vec<_>>());
        (c.chave, c.nivel, c.segundos) = (format!("{i}:{}", c.nome), u32at(&menu, q + 0x22)?, u32at(&menu, q + 0x26)?);
        out.push(c);
    }
    if out.is_empty() { return Err(tr("o save não tem personagens").into()); }
    Ok(out)
}

#[cfg(test)]
mod testes {
    /// Confere com um save de verdade: `DS3_SAVE=…\DS30000.sl2`.
    #[test]
    fn le_o_save() {
        let Some(f) = std::env::var_os("DS3_SAVE") else { return };
        for c in super::ler(f.as_ref()).unwrap() { println!("{} nível {} {} s, {:?} {:?}\n{:?}\nfogueira {}", c.chave, c.nivel, c.segundos, c.lugar, c.onde.map(|o| o.to_string()), c.itens, c.flags.tem(14000001)); }
    }
}
