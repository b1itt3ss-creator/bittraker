//! As áreas do jogo e o que há em cada uma.
use crate::itens::{self, Itens};
use crate::jogo::{Jogo, R};
use crate::{cena, msb, nav};
use serde_json::{Value, json};
use souls::{Fase, Fonte, Lugar, Tesouro, mundo};

struct Def { id: &'static str, /** Número para `ato`. */ ato: usize, /** Os nomes no jogo. A fase inteira é uma folha só, mesmo quando ele a divide em dois lugares. */ lugares: &'static [i32] }
fn ato(n: usize) -> &'static str { [idioma::tr("Jogo base"), "Ashes of Ariandel", "The Ringed City", idioma::tr("Arenas entre jogadores")][n] }
const fn a(id: &'static str, ato: usize, lugares: &'static [i32]) -> Def { Def { id, ato, lugares } }
/// Na ordem em que se passa por elas. As fases que não estão aqui são sobras: vêm sem navegação e com modelos faltando.
const AREAS: [Def; 20] = [
    a("m40_00", 0, &[4000, 4005]), a("m30_00", 0, &[3000, 3015]), a("m31_00", 0, &[3100]), a("m33_00", 0, &[3300, 3305]), a("m35_00", 0, &[3500]), a("m38_00", 0, &[3800, 3805]),
    a("m37_00", 0, &[3700, 3705]), a("m39_00", 0, &[3900, 3905]), a("m30_01", 0, &[3010]), a("m34_01", 0, &[3040]), a("m32_00", 0, &[3200]), a("m41_00", 0, &[4100]),
    a("m45_00", 1, &[4500]), a("m50_00", 2, &[5000]), a("m51_00", 2, &[5100]), a("m51_01", 2, &[5110]), a("m46_00", 3, &[4600]), a("m47_00", 3, &[4700]), a("m53_00", 3, &[5300]), a("m54_00", 3, &[5400]),
];
fn nome(d: &Def, i: &Itens) -> String {
    let n = d.lugares.iter().filter_map(|l| i.lugar(*l)).map(|n| n.trim()).collect::<Vec<_>>().join(idioma::tr(" e "));
    // O jogo dá o mesmo nome às duas metades da Cidade Anelada.
    if d.id == "m51_01" { format!("{n}: {}", idioma::tr("fim do mundo")) } else { n }
}

pub struct Ds3 { j: Jogo, it: Itens, areas: Vec<souls::Area> }
impl Ds3 {
    pub fn abrir(j: Jogo, idioma: &str) -> R<Self> {
        let it = Itens::ler(&j, idioma)?;
        // As expansões podem faltar.
        let areas = AREAS.iter().filter(|a| j.tem(&format!("/map/mapstudio/{}_00_00.msb.dcx", a.id))).map(|a| souls::Area { id: a.id.into(), nome: nome(a, &it), ato: ato(a.ato).into() }).collect();
        Ok(Ds3 { j, it, areas })
    }
    fn msb(&self, i: usize) -> R<msb::Fase> { msb::ler(&self.j.ler(&format!("/map/mapstudio/{}_00_00.msb.dcx", self.areas[i].id))?) }
}
impl Fonte for Ds3 {
    fn areas(&self) -> &[souls::Area] { &self.areas }
    fn fase(&self, i: usize) -> R<Fase> {
        let f = self.msb(i)?;
        Ok(Fase {
            faces: nav::ler(&self.j, &format!("{}_00_00", self.areas[i].id))?,
            vivos: f.partes.iter().filter(|q| q.tipo == msb::Tipo::Inimigo || q.tipo == msb::Tipo::Objeto && q.ent > 0).chain(f.tesouros.iter().filter_map(|t| f.partes.get(t.parte?))).map(|q| mundo(q.pos)).collect(),
            // Lote que o jogo não tem é baú morto.
            tesouros: f.tesouros.iter().filter_map(|t| Some(Tesouro { pos: mundo(f.partes.get(t.parte?)?.pos), onde: souls::Onde::bau(t.bau), ganhos: self.it.do_lote(t.lote) })).collect(),
            lugares: f.partes.iter().filter_map(|q| { let (m, n) = self.it.fogueiras.get(&q.ent)?; Some(Lugar { grupo: "fogueira", pos: mundo(q.pos), marca: Some(*m), nome: n.trim().into(), nota: None }) }).collect(),
        })
    }
    fn cena(&self, i: usize) -> R<souls::cena::Cena> { cena::montar(&self.j, &format!("{}_00_00", self.areas[i].id), &self.msb(i)?) }
    fn item(&self, c: &str) -> Value {
        let c = itens::chave(c);
        let mut v = json!({ "n": self.it.texto(0, c), "g": itens::grupo(c), "i": self.it.icone(c) });
        for (k, q) in [("r", 1), ("d", 2)] { if let Some(t) = self.it.texto(q, c) { v[k] = t.as_str().into(); } }
        v
    }
    fn icone(&self, n: u64) -> R<souls::Imagem> { souls::figura(&self.j.ler(&format!("/menu/knowledge/menu_knowledge_{n:05}.tpf.dcx"))?, 256) }
}
