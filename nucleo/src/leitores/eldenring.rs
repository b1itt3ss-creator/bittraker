//! Save do Elden Ring (só leitura). Estrutura conforme o ER-Save-Editor, de ClayAmore.
use crate::sistema::Pasta;
use idioma::tr;
use super::{Jogo, Personagem};
use md5::{Digest, Md5};
use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;
use std::fs;
use std::path::{Path, PathBuf};

type R<T> = Result<T, String>;
/// "grupo,bloco": onde o jogo guarda cada grupo de mil flags. Lido da memória do próprio jogo pelo overlay (ver overlay/src/eldenring.rs).
const BLOCOS: &str = include_str!("eldenring-blocos.csv");
static NOVOS: OnceLock<HashMap<u32, u32>> = OnceLock::new();
fn blocos() -> &'static HashMap<u32, u32> {
    let le = |t: &str| t.lines().filter_map(|l| l.trim().split_once(',').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))).collect::<HashMap<u32, u32>>();
    // Depois de uma atualização do jogo vale a tabela que o overlay gravou.
    NOVOS.get_or_init(|| std::env::current_exe().ok().and_then(|e| fs::read_to_string(e.parent()?.join("dados/eldenring-blocos.csv")).ok()).map(|t| le(&t)).filter(|m| m.len() > 1000).unwrap_or_else(|| le(BLOCOS)))
}
/// Todas as flags do jogo, na ordem em que ele as guarda.
#[derive(Default, Clone, PartialEq)]
pub struct Flags { pub bits: Vec<u8>, /** Cada jogo guarda de um jeito. */ pub jogo: Jogo }
impl Flags {
    pub fn tem(&self, f: u32) -> bool {
        match self.jogo { Jogo::DarkSouls3 => return super::darksouls3::tem(&self.bits, f), Jogo::DarkSouls2 => return super::darksouls2::tem(&self.bits, f), Jogo::DarkSouls1 => return super::darksouls1::tem(&self.bits, f), Jogo::EldenRing => {} }
        blocos().get(&(f / 1000)).and_then(|b| self.bits.get(*b as usize * 125 + (f % 1000 / 8) as usize)).is_some_and(|b| b >> (7 - f % 8) & 1 == 1)
    }
}
/// Cinza melhorada é a mesma cinza: o último algarismo do milhar é o nível.
fn bem(i: u32) -> String { if matches!(i, 200000..300000 | 2200000..2300000) { format!("a{}", i / 1000 * 1000) } else { format!("g{i}") } }
/// Item como o jogo guarda na memória (categoria nos 4 bits de cima) no formato do jogo.json.
pub fn nome_vivo(i: u32) -> Option<String> {
    let id = i & 0x0fff_ffff;
    Some(match i >> 28 { 0 => format!("w{}", id / 10000 * 10000), 1 => format!("p{id}"), 2 => format!("t{id}"), 4 => bem(id), 8 => format!("c{id}"), _ => return None })
}
/// O que os passos pedem para levar.
pub fn mochila(quantos: impl Fn(u32) -> u32) -> BTreeMap<&'static str, u32> { [("chaves", 8000), ("coracoes", 10060)].map(|(n, i)| (n, quantos(i))).into() }
const ERRADO: &str = "save fora do formato esperado";

fn bytes(b: &[u8], p: usize, n: usize) -> R<&[u8]> { b.get(p..p + n).ok_or_else(|| tr(ERRADO).into()) }
fn u32at(b: &[u8], p: usize) -> R<u32> { Ok(u32::from_le_bytes(bytes(b, p, 4)?.try_into().unwrap())) }
fn u64at(b: &[u8], p: usize) -> R<u64> { Ok(u64::from_le_bytes(bytes(b, p, 8)?.try_into().unwrap())) }
fn utf16(b: &[u8]) -> String {
    let v: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&c| c != 0).collect();
    String::from_utf16_lossy(&v)
}

struct Inventory { goods: BTreeMap<u32, u32>, talismans: BTreeMap<u32, u32>, weapons: BTreeMap<u32, u32>, armor: Vec<u32>, gems: Vec<u32> }

fn inventory(s: &[u8], p: &mut usize, lens: [usize; 2], ga: &HashMap<u32, u32>, inv: &mut Inventory) -> R<()> {
    for len in lens {
        if u32at(s, *p)? as usize > len { return Err(tr("inventário fora do formato esperado").into()); }
        *p += 4;
        for _ in 0..len {
            let (h, q) = (u32at(s, *p)?, u32at(s, *p + 4)?);
            *p += 12;
            match h >> 28 {
                0xb => *inv.goods.entry(h & 0x0fff_ffff).or_default() += q,
                0xa => *inv.talismans.entry(h & 0x0fff_ffff).or_default() += 1,
                8 => if let Some(id) = ga.get(&h) { *inv.weapons.entry(id / 10000 * 10000).or_default() += 1 },
                9 => inv.armor.extend(ga.get(&h).map(|id| id & 0x0fff_ffff)),
                0xc => inv.gems.extend(ga.get(&h).map(|id| id & 0x0fff_ffff)),
                _ => {}
            }
        }
    }
    *p += 8;
    Ok(())
}

fn slot(s: &[u8]) -> R<Personagem> {
    let mut p = 0x20;
    let mut ga = HashMap::new();
    for _ in 0..0x1400 {
        let (h, id) = (u32at(s, p)?, u32at(s, p + 4)?);
        p += 8;
        if id != 0 { match id >> 28 { 0 => p += 13, 1 => p += 8, _ => {} } }
        ga.insert(h, id);
    }
    p += 0x1B0 + 0xd0 + 0x58 + 0x74 + 0x58;
    let mut inv = Inventory { goods: BTreeMap::new(), talismans: BTreeMap::new(), weapons: BTreeMap::new(), armor: vec![], gems: vec![] };
    inventory(s, &mut p, [0xa80, 0x180], &ga, &mut inv)?;
    p += 0x74 + 0x8c + 0x18;
    let projectiles = u32at(s, p)? as usize;
    if projectiles > 4000 { return Err(tr(ERRADO).into()); }
    p += 4 + projectiles * 8 + 0x9c + 8 + 4 + 0x12f;
    inventory(s, &mut p, [0x780, 0x80], &ga, &mut inv)?;
    p += 0x100;
    let regions = u32at(s, p)? as usize;
    if regions > 4000 { return Err(tr(ERRADO).into()); }
    p += 4 + regions * 4 + 0x28 + 1 + 0x40 + 12 + 0x1008;
    // Máscaras que o próprio jogo usa nas conquistas de itens lendários: um bit por item.
    let (tw, tt) = (u32at(s, p + 4)?.count_ones(), u32at(s, p + 0x24)?.count_ones());
    p += 0x34 + 8 + 0x1b58 * 16 + 0x408 + 0x1d;
    let ev = bytes(s, p, 0x1bf99f)?;
    let ng = (0..8usize).filter(|i| ev[(50 + i) >> 3] >> (7 - ((50 + i) & 7)) & 1 == 1).last().unwrap_or(0) as u32;
    p += 0x1bf99f + 1;
    // Cinco trechos de tamanho variável e, depois deles, onde o personagem estava.
    let map = bytes(s, 4, 4)?;
    let onde = (|| -> R<[f32; 4]> {
        for _ in 0..5 { let n = u32at(s, p)? as usize; if n > 0x100000 { return Err(tr(ERRADO).into()); } p += 4 + n; }
        let f = |i: usize| -> R<f32> { Ok(f32::from_bits(u32at(s, p + i * 4)?)) };
        if bytes(s, p + 12, 4)? != map { return Err(tr(ERRADO).into()); }
        Ok([f(0)?, f(1)?, f(2)?, 0.])
    })().ok();
    Ok(Personagem {
        ciclo: ng, onde: onde.map(|p| serde_json::json!([[map[3], map[2], map[1], map[0]], p])), lugar: vec![format!("{}.{}", map[3], map[2]), map[3].to_string()], flags: Flags { bits: ev.to_vec(), jogo: Jogo::EldenRing },
        mochila: mochila(|i| inv.goods.get(&i).copied().unwrap_or(0)),
        itens: inv.weapons.keys().map(|i| format!("w{i}")).chain(inv.talismans.keys().map(|i| format!("t{i}"))).chain(inv.goods.keys().map(|&i| bem(i)))
            .chain(inv.armor.iter().map(|i| format!("p{i}"))).chain(inv.gems.iter().map(|i| format!("c{i}"))).collect(),
        contadores: [("w", tw), ("t", tt)].into(), ..Default::default()
    })
}

pub fn achar() -> R<PathBuf> {
    let root = crate::sistema::pasta(1245620, Pasta::Roaming)?.join("EldenRing");
    fs::read_dir(&root).map_err(|_| tr("Não achei saves do Elden Ring neste usuário.").to_string())?.flatten()
        .map(|d| d.path().join("ER0000.sl2")).filter(|f| f.exists())
        .max_by_key(|f| fs::metadata(f).and_then(|m| m.modified()).ok())
        .ok_or_else(|| tr("Não achei saves do Elden Ring neste usuário.").into())
}

/// A pasta do save tem o SteamID64; a Steam usa os 32 bits de baixo como número da conta.
pub fn conta(save: &Path) -> Option<u32> { save.parent()?.file_name()?.to_str()?.parse::<u64>().ok().map(|i| i as u32) }

pub fn ler(file: &Path) -> R<Vec<Personagem>> {
    let b = fs::read(file).map_err(|e| e.to_string())?;
    if b.get(..4) != Some(b"BND4") { return Err(tr("arquivo de save irreconhecível").into()); }
    let menu = u32at(&b, 0x40 + 10 * 0x20 + 16)? as usize + 16;
    let mut out = Vec::new();
    for i in 0..10 {
        if bytes(&b, menu + 0x1954 + i, 1)?[0] == 0 { continue; }
        let h = 0x40 + i * 0x20;
        let (size, off) = (u64at(&b, h + 8)? as usize, u32at(&b, h + 16)? as usize);
        let body = bytes(&b, off + 16, size.checked_sub(16).ok_or(tr(ERRADO))?)?;
        if Md5::digest(body).as_slice() != bytes(&b, off, 16)? { return Err(tr("save sendo gravado agora").into()); }
        let q = menu + 0x195E + i * 0x24C;
        let mut c = slot(body)?;
        c.nome = utf16(bytes(&b, q, 32)?); c.chave = format!("{i}:{}", c.nome); c.nivel = u32at(&b, q + 0x22)?; c.segundos = u32at(&b, q + 0x26)?;
        out.push(c);
    }
    if out.is_empty() { return Err(tr("o save não tem personagens").into()); }
    Ok(out)
}

