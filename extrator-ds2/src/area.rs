//! As áreas do jogo e o que há em cada uma.
use crate::itens::{self, Itens};
use crate::jogo::{Jogo, R};
use crate::{cena, msb, nav};
use serde_json::{Value, json};
use souls::{Fase, Fonte, Lugar, Onde, Tesouro, mundo};
use std::collections::HashMap;

struct Def { id: &'static str, /** Número para `ato`. */ ato: usize, /** Os nomes no jogo, quando a área junta mais de um. */ lugares: &'static [i32] }
fn ato(n: usize) -> &'static str { [idioma::tr("Jogo base"), "Crown of the Sunken King", "Crown of the Old Iron King", "Crown of the Ivory King"][n] }
const fn a(id: &'static str, ato: usize, lugares: &'static [i32]) -> Def { Def { id, ato, lugares } }
/// Na ordem em que se costuma passar por elas.
const AREAS: [Def; 26] = [
    a("m10_02", 0, &[10020000]), a("m10_04", 0, &[10040000]), a("m10_29", 0, &[10290000]), a("m10_10", 0, &[10100000]), a("m10_31", 0, &[10310000]), a("m10_30", 0, &[10300000]), a("m10_18", 0, &[10180000]), a("m10_16", 0, &[10160000]), a("m10_23", 0, &[10230000]),
    a("m10_17", 0, &[10170000]), a("m10_19", 0, &[10190000]), a("m10_32", 0, &[10320000]), a("m10_33", 0, &[10330000]), a("m10_14", 0, &[10140000]), a("m10_34", 0, &[10340000]), a("m10_25", 0, &[10250000]),
    a("m20_21", 0, &[20210000]), a("m20_11", 0, &[20110000]), a("m20_24", 0, &[20240000]), a("m10_15", 0, &[10150000]), a("m10_27", 0, &[10270000]),
    a("m20_10", 0, &[20100000]), a("m40_03", 0, &[40030000]), a("m50_35", 1, &[50350000]), a("m50_36", 2, &[50360000]), a("m50_37", 3, &[50370000]),
];
fn icone(n: u64) -> String { format!("/menu/tex/icon/ic_{n:010}.tpf") }
/// A linha de `mapobjectinstanceparam`: [0] o parâmetro do tipo, [5] o tipo e [9] o lote de itens.
const FOGUEIRA: i32 = 100;
const NEVOA: i32 = 110;
const BAUS: [i32; 3] = [120, 121, 123];

struct Chefe { fase: String, /** Quem ele é na lista de inimigos. */ quem: i32, luta: i32, nome: String }
/// O jogo dá a dois corredores o nome do lugar de onde se vem.
fn nome(d: &Def, nomes: &HashMap<i32, String>) -> String {
    let n = d.lugares.iter().filter_map(|l| nomes.get(l)).cloned().collect::<Vec<_>>().join(idioma::tr(" e "));
    match d.id { "m10_29" => format!("{n}: {}", idioma::tr("rotunda")), "m10_30" => format!("{n}: {}", idioma::tr("passagem para o cais")), _ => n }
}

pub struct Ds2 { j: Jogo, it: Itens, areas: Vec<souls::Area>, fogueiras: HashMap<i32, String>, chefes: Vec<Chefe>, /** Cada porta de névoa e a luta que ela fecha. */ nevoas: HashMap<i32, i32> }
impl Ds2 {
    pub fn abrir(j: Jogo, idioma: &str) -> R<Self> {
        let it = Itens::ler(&j, idioma)?;
        let nomes = j.textos(idioma, "mapname")?;
        // As expansões podem faltar.
        let areas = AREAS.iter().filter(|a| j.tem(&format!("/map/{0}_00_00/{0}_00_00.msb", a.id))).map(|a| souls::Area { id: a.id.into(), nome: nome(a, &nomes), ato: ato(a.ato).into() }).collect();
        let quem = j.textos(idioma, "talk/charaname")?;
        let mut chefes: Vec<Chefe> = vec![];
        for l in j.param("bossbattleparam")? {
            let luta = l.i(4);
            // O número da luta começa pela fase: 110… é m10_10.
            let fase = format!("m{}0_{:02}", luta / 100_000_000, luta / 1_000_000 % 100);
            let mut n: Vec<&str> = (11..14).filter_map(|k| quem.get(&l.i(k))).map(|n| n.as_str()).collect();
            n.dedup();
            if l.i(2) != 0 && !n.is_empty() && !chefes.iter().any(|c| c.luta == luta) { chefes.push(Chefe { fase, quem: l.i(2), luta, nome: n.join(idioma::tr(" e ")) }); }
        }
        Ok(Ds2 { areas, fogueiras: j.textos(idioma, "bonfirename")?, chefes, nevoas: j.param("mapobjectwhitedoorparam")?.iter().map(|l| (l.id, l.i(6))).collect(), it, j })
    }
    /// O número do ícone. Os anéis reforçados e algumas almas usam o de outro item.
    fn figura(&self, i: i32) -> i32 { [self.it.figuras.get(&i).copied().unwrap_or(i), i].into_iter().find(|n| self.j.tem(&icone(*n as u64))).unwrap_or(i / 10000 * 10000) }
    fn msb(&self, i: usize) -> R<Vec<msb::Parte>> { msb::ler(&self.j.ler(&format!("/map/{0}_00_00/{0}_00_00.msb", self.areas[i].id))?) }
}
impl Fonte for Ds2 {
    fn areas(&self) -> &[souls::Area] { &self.areas }
    fn fase(&self, i: usize) -> R<Fase> {
        let id = &self.areas[i].id;
        let par = |n: &str| self.j.param(&format!("{n}_{id}_00_00"));
        let (partes, objetos) = (self.msb(i)?, par("mapobjectinstanceparam")?.into_iter().map(|l| (l.id, l.d)).collect::<HashMap<_, _>>());
        let o = msb::origem(&partes);
        let onde: HashMap<i32, [f32; 3]> = par("generatorlocation")?.iter().map(|l| (l.id, mundo([l.f(0) + o[0], l.f(1) + o[1], l.f(2) + o[2]]))).collect();
        let registro: HashMap<i32, i32> = par("generatorregistparam")?.iter().map(|l| (l.id, l.i(0))).collect();
        let gera: Vec<([f32; 3], i32)> = par("generatorparam")?.iter().filter_map(|l| Some((*onde.get(&l.id)?, *registro.get(&l.i(2))?))).collect();
        let mut f = Fase { faces: nav::ler(&self.j, &format!("{id}_00_00"), o)?, vivos: gera.iter().map(|g| g.0).collect(), ..Default::default() };
        let mut nevoas = HashMap::new();
        for p in &partes {
            let Some(d) = objetos.get(&p.param).filter(|d| p.tipo == msb::Tipo::Objeto && d.len() > 9) else { continue };
            let pos = mundo(p.pos);
            let ganhos = self.it.do_lote(d[9]);
            match d[5] {
                FOGUEIRA => if let Some(n) = self.fogueiras.get(&d[0]) { f.lugares.push(Lugar { grupo: "fogueira", pos, marca: Some(d[0]), nome: n.clone(), nota: None }); },
                NEVOA => { nevoas.insert(self.nevoas.get(&d[0]).copied().unwrap_or(0), pos); }
                _ => {}
            }
            if !ganhos.is_empty() { f.tesouros.push(Tesouro { pos, onde: Onde::bau(BAUS.contains(&d[5])), ganhos }); f.vivos.push(pos); }
        }
        f.vivos.extend(f.lugares.iter().map(|l| l.pos));
        for c in self.chefes.iter().filter(|c| c.fase == *id) {
            // Os que só surgem no meio da luta não têm lugar: vale a porta de névoa dela.
            let Some(pos) = gera.iter().find(|g| g.1 == c.quem).map(|g| g.0).or_else(|| nevoas.get(&c.luta).copied()).or_else(|| gera.iter().find(|g| g.1 / 1000 == c.quem / 1000).map(|g| g.0)) else { eprintln!("{id}: {} sem lugar", c.nome); continue };
            f.lugares.push(Lugar { grupo: "chefe", pos, marca: Some(c.luta), nome: c.nome.clone(), nota: None });
        }
        Ok(f)
    }
    fn cena(&self, i: usize) -> R<souls::cena::Cena> { cena::montar(&self.j, &format!("{}_00_00", self.areas[i].id), &self.msb(i)?) }
    fn item(&self, c: &str) -> Value {
        let c: i32 = c.parse().unwrap_or(0);
        let mut v = json!({ "n": self.it.texto(0, c), "g": itens::grupo(c), "i": self.figura(c) });
        for (k, q) in [("r", 1), ("d", 2)] { if let Some(t) = self.it.texto(q, c) { v[k] = t.as_str().into(); } }
        v
    }
    fn icone(&self, n: u64) -> R<souls::Imagem> { souls::figura(&self.j.ler(&icone(n))?, 256) }
}
