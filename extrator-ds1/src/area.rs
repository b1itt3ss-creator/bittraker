//! As áreas do jogo e o que há em cada uma.
use crate::itens::{self, Itens};
use crate::jogo::{Jogo, R};
use crate::msb::{self, Tipo};
use crate::{cena, lugares, nav};
use serde_json::{Value, json};
use souls::{nav::Face, Fase, Fonte, Imagem, Lugar, Onde, Tesouro, mundo};
use std::collections::HashMap;

/// Na ordem em que se costuma passar por elas: a fase, os nomes no jogo e se é da expansão.
const AREAS: [(&str, &[i32], bool); 17] = [
    ("m18_01", &[1810], false), ("m10_02", &[1020], false), ("m10_01", &[1010, 1011], false), ("m10_00", &[1000], false), ("m12_00", &[1200, 1201], false), ("m14_00", &[1400, 1401], false), ("m15_00", &[1500], false), ("m15_01", &[1510], false), ("m11_00", &[1100], false),
    ("m13_02", &[1320, 1321], false), ("m16_00", &[1600, 1602], false), ("m17_00", &[1700, 1701], false), ("m13_00", &[1300], false), ("m13_01", &[1310], false), ("m14_01", &[1410, 1411], false), ("m18_00", &[1800], false), ("m12_01", &[1211, 1212, 1213, 1214], true),
];
/// As folhas de ícones: o primeiro número de cada uma, o pacote e a imagem. Cada folha tem 12 por 11 figuras.
const FOLHAS: [(u64, &str, &str); 9] = [(0, "menu_0", "Icon00"), (132, "menu_0", "Icon01"), (1000, "menu_3", "Icon10"), (1132, "menu_3", "Icon11"), (1264, "menu_3", "Icon12"), (2000, "menu_0", "Icon20"), (2132, "menu_3", "Icon21"), (3000, "menu_0", "Icon30"), (4000, "menu_0", "Icon40")];

pub struct Ds1 { j: Jogo, it: Itens, areas: Vec<souls::Area>, folhas: HashMap<u64, Imagem>, /** A pessoa ou bicho de cada barra de vida, por fase. */ chefes: Vec<Vec<(i32, String)>> }
/// As barras de vida que os eventos da fase mostram: `2003:11` diz se liga, de quem é e o texto.
fn barras(j: &Jogo, id: &str, it: &Itens) -> R<Vec<(i32, String)>> {
    let b = j.ler(&format!("event/{id}_00_00.emevd.dcx"))?;
    let u = |o: usize| crate::jogo::u32a(&b, o);
    let (n, instr, args) = (u(0x18)?, u(0x1c)?, u(0x44)?);
    let mut r: Vec<(i32, String)> = vec![];
    for k in 0..n {
        let o = instr + k * 24;
        if (u(o)?, u(o + 4)?, u(o + 8)?) != (2003, 11, 12) { continue; }
        let a = args + u(o + 12)?;
        let (quem, texto) = (u(a + 4)? as i32, (u(a + 8)? >> 16) as i32);
        let Some(nome) = it.texto(0, ('n', texto)) else { continue };
        // O mesmo chefe pode ter dois corpos; o de número maior é o da luta de verdade.
        match r.iter_mut().find(|c| c.1 == *nome) { Some(c) => c.0 = if c.0 / 10 == quem / 10 { c.0.min(quem) } else { c.0.max(quem) }, None => r.push((quem, nome.clone())) }
    }
    Ok(r)
}
impl Ds1 {
    pub fn abrir(j: Jogo, idioma: &str) -> R<Self> {
        let it = Itens::ler(&j, idioma)?;
        let areas = AREAS.iter().map(|(id, l, exp)| souls::Area { id: (*id).into(), nome: l.iter().filter_map(|l| it.texto(0, ('l', *l))).cloned().collect::<Vec<_>>().join(if l.len() > 2 { ", " } else { idioma::tr(" e ") }), ato: if *exp { "Artorias of the Abyss" } else { idioma::tr("Jogo base") }.into() }).collect();
        let chefes = AREAS.iter().map(|a| barras(&j, a.0, &it)).collect::<R<_>>()?;
        let mut folhas = HashMap::new();
        for p in ["menu_0", "menu_3"] {
            let b = j.ler(&format!("menu/{p}.tpf.dcx"))?;
            for t in fromsoft_formats::tpf::Package::view(&b)?.textures { if let Some(f) = FOLHAS.iter().find(|f| f.1 == p && f.2 == t.name) { let (w, h, c) = souls::cena::imagem(t.dds, 2048).ok_or("folha de ícones desconhecida")?; folhas.insert(f.0, Imagem::from_raw(w as u32, h as u32, c.concat()).ok_or("folha de ícones cortada")?); } }
        }
        Ok(Ds1 { j, it, areas, folhas, chefes })
    }
    fn msb(&self, i: usize) -> R<msb::Fase> {
        // O Jardim da Raiz Negra tem duas versões; a segunda traz o que leva à expansão.
        let id = &self.areas[i].id;
        let n = [1, 0].map(|v| format!("map/MapStudio/{id}_00_{v:02}.msb")).into_iter().find(|n| self.j.tem(n)).ok_or("fase não encontrada")?;
        msb::ler(&self.j.ler(&n)?)
    }
}
impl Fonte for Ds1 {
    fn areas(&self) -> &[souls::Area] { &self.areas }
    fn fase(&self, i: usize) -> R<Fase> {
        let m = self.msb(i)?;
        let mut f = Fase { faces: nav::ler(&self.j, &format!("{}_00_00", self.areas[i].id), &m)?, ..Default::default() };
        for t in &m.tesouros {
            let Some(p) = m.partes.get(t.parte) else { continue };
            let ganhos: Vec<_> = t.lotes.iter().flat_map(|l| self.it.do_lote(*l)).collect();
            // Os lotes 4000 a 4999 ficam em baús escondidos: devolvem um item único que se perdeu.
            if t.lotes.iter().any(|l| (4000..5000).contains(l)) { continue; }
            if !ganhos.is_empty() { f.tesouros.push(Tesouro { pos: mundo(p.pos), onde: Onde::bau(t.bau), ganhos }); }
        }
        let mut caem: Vec<Tesouro> = vec![];
        let mut poe = |grupo, n, pos, nome: String, nota: Option<&str>| if !f.lugares.iter().any(|l| l.marca == Some(n)) { f.lugares.push(Lugar { grupo, pos, marca: Some(n), nome, nota: nota.map(|n| n.into()) }) };
        for p in &m.partes {
            let pos = mundo(p.pos);
            // A fogueira da Depressão fica nesta fase só como figura: a de verdade é das ruínas de Nova Londo.
            let n = match (&p.tipo, p.ent) { (Tipo::Objeto, 1601961) => continue, (Tipo::Objeto, n) => n, (Tipo::Outro, 1201961) => 1601961, _ => 0 };
            if let Some(nome) = lugares::fogueira(n) { poe("fogueira", n, pos, nome.into(), None); }
            if p.tipo != Tipo::Inimigo { continue; }
            if let Some((g, nome, nota)) = lugares::pessoa(p.ent) { poe(g, p.ent, pos, nome, nota); }
            // O que só cai uma vez. O de quem conversa fica de fora: o tracker não manda matar ninguém.
            else if ![6010, 6310, 6420].contains(&p.npc) { let ganhos = self.it.do_inimigo(p.npc); if !ganhos.is_empty() { caem.push(Tesouro { pos, onde: Onde::Inimigo, ganhos }); } }
        }
        for (n, nome) in &self.chefes[i] { match m.partes.iter().find(|p| p.ent == *n) { Some(p) => poe("chefe", *n, mundo(p.pos), nome.clone(), None), None => eprintln!("{}: {nome} sem lugar", self.areas[i].id) } }
        f.tesouros.extend(caem);
        // A arena do Berço do Caos quase não tem navegação: um pedaço de chão embaixo de cada lugar assim.
        for l in &f.lugares {
            let perto = |q: &&Face| (q.p[0][0] - l.pos[0]).hypot(q.p[0][1] - l.pos[1]) < 10. && (q.p[0][2] - l.pos[2]).abs() < 4.;
            if f.faces.iter().filter(perto).map(|q| { let [a, b, c] = q.p; ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / 2. }).sum::<f32>() > 12. { continue; }
            let c = |x: f32, y: f32| [l.pos[0] + x, l.pos[1] + y, l.pos[2]];
            f.faces.extend([Face { p: [c(-8., -8.), c(8., -8.), c(8., 8.)] }, Face { p: [c(-8., -8.), c(8., 8.), c(-8., 8.)] }]);
        }
        f.vivos = m.partes.iter().filter(|p| p.tipo == Tipo::Inimigo).map(|p| mundo(p.pos)).chain(f.tesouros.iter().map(|t| t.pos)).chain(f.lugares.iter().map(|l| l.pos)).collect();
        Ok(f)
    }
    fn cena(&self, i: usize) -> R<souls::cena::Cena> { cena::montar(&self.j, &format!("{}_00_00", self.areas[i].id), &self.msb(i)?) }
    fn item(&self, c: &str) -> Value {
        let c = (c.chars().next().unwrap_or(' '), c[1..].parse().unwrap_or(0));
        let mut v = json!({ "n": self.it.texto(0, c), "g": itens::grupo(c), "i": self.it.icone(c) });
        for (k, q) in [("r", 1), ("d", 2)] { if let Some(t) = self.it.texto(q, c) { v[k] = t.as_str().into(); } }
        v
    }
    fn icone(&self, n: u64) -> R<Imagem> {
        let (o, _, _) = FOLHAS.iter().rev().find(|f| f.0 <= n).ok_or("sem folha")?;
        let (f, k) = (self.folhas.get(o).ok_or("sem folha")?, (n - o) as u32);
        let (x, y) = (k % 12 * 164, k / 12 * 184);
        if x + 164 > f.width() || y + 184 > f.height() { return Err("fora da folha".into()); }
        Ok(souls::recorta(f, x, y, 164, 184))
    }
}
