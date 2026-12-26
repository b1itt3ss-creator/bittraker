//! O que cada tesouro guarda, com o nome, o ícone e a descrição do jogo no idioma pedido.
use crate::jogo::{Jogo, R};
use souls::Ganho;
use std::collections::HashMap;

pub struct Itens { /** O número da figura de cada item. */ pub figuras: HashMap<i32, i32>, lotes: HashMap<i32, Vec<(i32, u32)>>, /** Nome, descrição curta e longa. */ textos: [HashMap<i32, String>; 3] }
impl Itens {
    pub fn ler(j: &Jogo, idioma: &str) -> R<Self> {
        // Até dez itens por lote: as quantidades vêm a partir do byte 4, os itens a partir do 44. O 10 é "nada".
        let lotes = j.param("itemlotparam2_other")?.iter().map(|l| (l.id, (0..10).filter(|k| l.i(11 + k) > 20).map(|k| (l.i(11 + k), l.b(4 + k).max(1) as u32)).collect())).collect();
        let junta = |a: &str| -> R<_> { Ok(j.textos(idioma, a)?.into_iter().filter(|t| t.1 != "no text" && t.1 != "(No text)").map(|(i, t)| (i, t.split_whitespace().collect::<Vec<_>>().join(" "))).collect()) };
        Ok(Itens { figuras: j.param("itemparam")?.iter().map(|l| (l.id, l.i(0))).collect(), lotes, textos: [junta("itemname")?, junta("simpleexplanation")?, junta("detailedexplanation")?] })
    }
    /// Um lote continua nos números seguintes enquanto houver.
    pub fn do_lote(&self, lote: i32) -> Vec<Ganho> {
        (0..10).map_while(|k| self.lotes.get(&(lote + k))).flatten().filter(|i| self.textos[0].contains_key(&i.0)).map(|(i, n)| Ganho { item: i.to_string(), qtd: *n, marca: lote }).collect()
    }
    /// 0 é o nome; 1, a descrição curta; 2, a longa.
    pub fn texto(&self, qual: usize, i: i32) -> Option<&String> { self.textos[qual].get(&i) }
}
/// A categoria de um item na página. Os números do jogo já vêm agrupados.
pub fn grupo(i: i32) -> &'static str {
    match i {
        3_800_000..4_160_000 | 5_400_000..5_420_000 => "catalisador", 11_000_000..12_000_000 => "escudo", ..12_000_000 => "arma", 20_000_000..30_000_000 => "armadura",
        31_000_000..32_000_000 => "feitico", 32_000_000..33_000_000 => "milagre", 33_000_000..34_000_000 => "piromancia", 34_000_000..36_000_000 => "sortilegio", 40_000_000..42_000_000 => "anel", 50_000_000..54_000_000 => "chave",
        60_151_000 => "efigie", 60_525_000 => "estus", 60_526_000 => "osso", 60_536_000 | 60_537_000 => "abre", 60_625_000..60_760_000 | 64_000_000..65_000_000 => "alma", 60_760_000..60_970_000 => "municao",
        60_970_000..61_060_000 => "titanita", 61_060_000..62_000_000 => "pedra", 62_070_000..62_170_000 => "pacto", 63_000_000..64_000_000 => "gesto", _ => "consumivel",
    }
}
