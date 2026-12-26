//! O que cada tesouro guarda, com o nome, o ícone e a descrição do jogo no idioma pedido.
use crate::jogo::{Jogo, R};
use aes::cipher::{BlockDecrypt, KeyInit, generic_array::GenericArray};
use fromsoft_formats::{Binder, fmg::Fmg, param::Param};
use souls::Ganho;
use std::collections::HashMap;

/// A chave dos parâmetros é a mesma em todas as cópias do jogo e está nas ferramentas abertas de mod.
const PARAMETROS: &[u8; 32] = b"ds3#jn/8_7(rsY9pg55GFN7VFL#+3n/)";

pub fn parametros(j: &Jogo) -> R<Vec<(String, Vec<u8>)>> {
    let mut b = std::fs::read(j.pasta.join("Data0.bdt"))?;
    let c = aes::Aes256::new(PARAMETROS.into());
    let mut ant: [u8; 16] = b[..16].try_into()?;
    for q in b[16..].chunks_exact_mut(16) { let cifrado: [u8; 16] = (&*q).try_into()?; c.decrypt_block(GenericArray::from_mut_slice(q)); for i in 0..16 { q[i] ^= ant[i]; } ant = cifrado; }
    let p = Binder::read(&souls::pacote::dec().decode_if_dcx(&b[16..])?, &souls::pacote::dec())?;
    Ok(p.files.into_iter().filter_map(|f| Some((f.name?.rsplit('\\').next()?.trim_end_matches(".param").to_string(), f.bytes))).collect())
}
pub fn textos(j: &Jogo, idioma: &str, a: &str) -> R<Vec<(String, Vec<(i32, String)>)>> {
    j.binder(&format!("/msg/{idioma}/{a}.msgbnd.dcx"))?.files.iter().map(|f| Ok((f.name.as_deref().and_then(|n| n.rsplit('\\').next()).unwrap_or("").trim_end_matches(".fmg").to_string(), Fmg::read(&f.bytes)?.entries.into_iter().filter(|e| !e.1.trim().is_empty()).collect()))).collect()
}

/// `w` arma, `a` armadura, `r` anel, `g` o resto.
pub type Chave = (char, i32);
pub fn nome(c: Chave) -> String { format!("{}{}", c.0, c.1) }
pub fn chave(n: &str) -> Chave { (n.chars().next().unwrap_or('g'), n.get(1..).and_then(|n| n.parse().ok()).unwrap_or(0)) }
struct Lote { itens: Vec<(Chave, u8)>, marca: i32 }
/// Cada arquivo de texto do jogo, o tipo de item que ele descreve e o que ele traz: nome, descrição curta ou longa.
const TEXTOS: [(&str, char, u8); 12] = [("アイテム名", 'g', 0), ("武器名", 'w', 0), ("防具名", 'a', 0), ("アクセサリ名", 'r', 0), ("地名", 'l', 0), ("アイテム説明", 'g', 1), ("アクセサリ説明", 'r', 1), ("アイテムうんちく", 'g', 2), ("武器うんちく", 'w', 2), ("防具うんちく", 'a', 2), ("アクセサリうんちく", 'r', 2), ("魔法うんちく", 'g', 2)];

#[derive(Default)]
pub struct Itens { lotes: HashMap<i32, Lote>, textos: [HashMap<Chave, String>; 3], icones: HashMap<Chave, u16>, /** O objeto de cada fogueira, a marca de acesa e o nome. */ pub fogueiras: HashMap<i32, (i32, String)> }
impl Itens {
    pub fn ler(j: &Jogo, idioma: &str) -> R<Self> {
        let (mut s, mut fogos) = (Itens::default(), vec![]);
        for (n, b) in parametros(j)? {
            // Onde cada tabela guarda o número do ícone.
            let icone = match n.as_str() { "EquipParamWeapon" => ('w', 186), "EquipParamProtector" => ('a', 162), "EquipParamAccessory" => ('r', 34), "EquipParamGoods" => ('g', 44), "ItemLotParam" | "BonfireWarpParam" => (' ', 0), _ => continue };
            for r in &Param::read(&b)?.rows {
                let i = |o: usize| r.data.get(o..o + 4).map_or(0, |b| i32::from_le_bytes(b.try_into().unwrap()));
                if n == "BonfireWarpParam" { fogos.push((i(4), i(0), i(8))); }
                else if n == "ItemLotParam" {
                    let itens = (0..8).filter_map(|k| { let t = match i(0x20 + k * 4) as u32 { 0 => 'w', 0x1000_0000 => 'a', 0x2000_0000 => 'r', 0x4000_0000 => 'g', _ => return None }; (i(k * 4) > 0).then(|| ((t, i(k * 4)), r.data.get(0x8a + k).copied().unwrap_or(1).max(1))) }).collect();
                    s.lotes.insert(r.id as i32, Lote { itens, marca: i(0x80) });
                } else { s.icones.insert((icone.0, r.id as i32), i(icone.1) as u16); }
            }
        }
        for a in ["item_dlc1", "item_dlc2"] { for (n, l) in textos(j, idioma, a).unwrap_or_default() {
            let n = n.trim_end_matches("_dlc1").trim_end_matches("_dlc2");
            if let Some((_, t, q)) = TEXTOS.iter().find(|t| t.0 == n) { for (i, x) in l { s.textos[*q as usize].insert((*t, i), x.trim().replace('\n', " ")); } }
        } }
        let mut menu = HashMap::new();
        for a in ["menu_dlc1", "menu_dlc2"] { for (n, l) in textos(j, idioma, a).unwrap_or_default() { if n.starts_with("FDP_メニューテキスト") { menu.extend(l); } } }
        s.fogueiras = fogos.into_iter().filter_map(|(o, m, t)| Some((o, (m, menu.get(&t)?.clone())))).collect();
        Ok(s)
    }
    /// Um lote continua nos números seguintes enquanto houver.
    pub fn do_lote(&self, lote: i32) -> Vec<Ganho> {
        (0..8).map_while(|k| self.lotes.get(&(lote + k))).flat_map(|l| l.itens.iter().filter(|i| self.texto(0, i.0).is_some()).map(|i| Ganho { item: nome(i.0), qtd: i.1 as u32, marca: if l.marca > 0 { l.marca } else { lote } })).collect()
    }
    /// Arma com infusão ou reforço usa os dados da arma comum.
    fn da<'a, T>(m: &'a HashMap<Chave, T>, c: Chave) -> Option<&'a T> { m.get(&c).or_else(|| if c.0 == 'w' { m.get(&('w', c.1 / 10000 * 10000)) } else { None }) }
    /// 0 é o nome; 1, a descrição curta; 2, a longa.
    pub fn texto(&self, qual: usize, c: Chave) -> Option<&String> { Self::da(&self.textos[qual], c) }
    pub fn icone(&self, c: Chave) -> Option<u16> { Self::da(&self.icones, c).copied() }
    pub fn lugar(&self, i: i32) -> Option<&String> { self.textos[0].get(&('l', i)) }
}
/// A categoria de um item na página. Os números do jogo já vêm agrupados.
/// O Escudo de porta gigante (16120000) é um par e fica entre as armas duplas.
pub fn grupo((t, i): Chave) -> &'static str {
    match (t, i) {
        ('w', ..1_000_000) => "municao", ('w', 13_100_000..13_500_000) => "catalisador", ('w', 16_120_000 | 20_000_000..23_000_000) => "escudo", ('w', _) => "arma", ('a', _) => "armadura", ('r', _) => "anel",
        (_, 1_000_000..2_000_000) => "feitico", (_, 2_000_000..3_000_000) => "piromancia", (_, 3_000_000..) => "milagre",
        (_, 1000..1100) => "titanita", (_, 1100..1300) => "joia", (_, 400..=451) => "alma", (_, 500) => "brasa", (_, 2141) => "estus", (_, 2143) => "osso", (_, 2103..=2106) => "carvao", (_, 2107..=2117 | 2146..=2155) => "cinza",
        (_, 2119..=2137 | 2140) => "tomo", (_, 366..=369 | 372..=377) => "pacto", (_, 378 | 379 | 390 | 650 | 2000..=2299) => "chave", _ => "consumivel",
    }
}
