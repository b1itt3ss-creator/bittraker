//! Nomes, descrições e números de ícone dos itens, e o que cada lote de tesouro entrega.
use crate::jogo::{Jogo, R, u32a};
use souls::Ganho;
use std::collections::HashMap;

/// O tipo (`w` arma, `a` armadura, `r` anel, `g` o resto) e o número.
pub type Chave = (char, i32);
pub struct Itens { textos: [HashMap<Chave, String>; 3], icones: HashMap<Chave, u16>, lotes: HashMap<i32, (Vec<(Chave, u32)>, i32)>, /** Os lotes de cada inimigo. */ caem: HashMap<i32, Vec<i32>> }
/// As tabelas de texto, o tipo e o que elas dizem: 0 nome, 1 descrição curta, 2 longa. `l` são lugares e `n`, quem aparece na barra de vida.
const TEXTOS: [(&str, char, usize); 14] = [
    ("weapon_name_", 'w', 0), ("weapon_description_", 'w', 1), ("weapon_long_desc_", 'w', 2), ("armor_name_", 'a', 0), ("armor_long_desc_", 'a', 2), ("accessory_name_", 'r', 0), ("accessory_description_", 'r', 1), ("accessory_long_desc_", 'r', 2),
    ("item_name_", 'g', 0), ("item_description_", 'g', 1), ("item_long_desc_", 'g', 2), ("magic_long_desc_", 'g', 2), ("place_name_", 'l', 0), ("npc_name_", 'n', 0),
];
pub fn nome((t, i): Chave) -> String { format!("{t}{i}") }
impl Itens {
    pub fn ler(j: &Jogo, idioma: &str) -> R<Self> {
        let mut s = Itens { textos: Default::default(), icones: HashMap::new(), lotes: HashMap::new(), caem: HashMap::new() };
        for (n, l) in j.textos(idioma, "item")? { if let Some((_, t, q)) = TEXTOS.iter().find(|t| n.trim_end_matches(".fmg") == t.0) { s.textos[*q].extend(l.into_iter().map(|(i, x)| ((*t, i), x))); } }
        for (n, linhas) in j.params()? {
            let (t, o) = match n.as_str() { "equipparamweapon" => ('w', 0xba), "equipparamprotector" => ('a', 0xa2), "equipparamaccessory" => ('r', 0x22), "equipparamgoods" => ('g', 0x2c), "itemlotparam" | "npcparam" => (' ', 0), _ => continue };
            for (id, d) in linhas {
                if t != ' ' { s.icones.insert((t, id), u16::from_le_bytes([d[o], d[o + 1]])); continue; }
                let i = |o: usize| u32a(&d, o).map_or(0, |v| v as i32);
                if n == "npcparam" { s.caem.insert(id, (0..6).map(|k| i(0x2c + k * 4)).filter(|l| *l > 0).collect()); continue; }
                let itens = (0..8).filter_map(|k| { let t = match i(0x20 + k * 4) { 0 => 'w', 0x1000_0000 => 'a', 0x2000_0000 => 'r', 0x4000_0000 => 'g', _ => return None }; (i(k * 4) > 0).then(|| ((t, i(k * 4)), d[0x8a + k].max(1) as u32)) }).collect();
                s.lotes.insert(id, (itens, i(0x80)));
            }
        }
        Ok(s)
    }
    /// Um lote continua nos números seguintes enquanto houver.
    pub fn do_lote(&self, lote: i32) -> Vec<Ganho> {
        (0..8).map_while(|k| self.lotes.get(&(lote + k))).flat_map(|l| l.0.iter().filter(|i| self.texto(0, i.0).is_some()).map(|i| Ganho { item: nome(i.0), qtd: i.1, marca: if l.1 > 0 { l.1 } else { lote } })).collect()
    }
    /// O que um inimigo entrega uma vez só: o resto do que cai dele não tem marca.
    pub fn do_inimigo(&self, npc: i32) -> Vec<Ganho> { self.caem.get(&npc).into_iter().flatten().flat_map(|l| self.do_lote(*l)).filter(|g| !self.lotes.contains_key(&g.marca)).collect() }
    /// Arma infundida ou reforçada usa os dados da comum.
    fn da<T>(m: &HashMap<Chave, T>, c: Chave) -> Option<&T> { m.get(&c).or_else(|| if c.0 == 'w' { m.get(&('w', c.1 / 1000 * 1000)) } else { None }) }
    /// 0 é o nome; 1, a descrição curta; 2, a longa.
    pub fn texto(&self, qual: usize, c: Chave) -> Option<&String> { Self::da(&self.textos[qual], c) }
    pub fn icone(&self, c: Chave) -> Option<u16> { Self::da(&self.icones, c).copied() }
}
/// A categoria de um item na página. Os números do jogo já vêm agrupados.
pub fn grupo((t, i): Chave) -> &'static str {
    match (t, i) {
        ('w', 1_300_000..1_400_000) => "catalisador", ('w', 1_400_000..1_600_000 | 9_000_000 | 9_001_000 | 9_002_000 | 9_003_000) => "escudo", ('w', 2_000_000..3_000_000) => "municao", ('w', _) => "arma", ('a', _) => "armadura", ('r', _) => "anel",
        (_, 3000..4000) => "feitico", (_, 4000..5000) => "piromancia", (_, 5000..6000) => "milagre", (_, 9000..) => "gesto",
        (_, 800..=813) => "braseiro", (_, 1000..=1130) => "titanita", (_, 390..=396) => "guardia", (_, 500 | 501) => "humanidade", (_, 400..=409 | 700..=711) => "alma",
        (_, 109 | 111 | 114 | 373..=375 | 377 | 378) => "pacto", (_, 384 | 2001..=2607) => "chave", _ => "consumivel",
    }
}
