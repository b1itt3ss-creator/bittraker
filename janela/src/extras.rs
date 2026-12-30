//! O que cada ficha mostra além do comum. As fichas são listas de blocos, desenhadas todas do mesmo jeito.
use crate::frases::{chance, faixa, junta, mil, numero};
use crate::ler::{Bicho, Email, Peixe, Receita};
use crate::mundo::{Marca, Mundo};
use idioma::tr;
use std::collections::HashMap;

/// O que só o Abiotic Factor tem.
#[derive(Default)]
pub struct Abiotico {
    pub receitas: Vec<(String, Receita)>, /** De, para e o que gasta. */ pub melhorias: Vec<(String, String, Vec<(String, i64)>)>, /** Item, de quantos a quantos e a chance. */ pub saques: HashMap<String, Vec<(String, i64, i64, f64)>>, /** As listas em que cada item sai. */ pub do_saque: HashMap<String, Vec<(String, i64, i64, f64)>>, /** Os pontos que usam cada lista. */ pub saque_em: HashMap<String, Vec<usize>>, /** O que se faz com cada item. */ pub usos: HashMap<String, Vec<String>>,
    pub bichos: Vec<(String, Bicho)>, pub emails: Vec<(String, Email)>, pub peixes: Vec<Peixe>, pub zonas: HashMap<String, String>, /** Ingredientes que valem por vários. */ pub nomes: HashMap<String, String>,
}
/// Aonde um botão da ficha leva.
#[derive(Clone)]
pub enum Vai { Ponto(usize), Pontos(Vec<(f32, f32, usize)>), Missao(usize) }
#[derive(Clone, Default)]
pub struct Linha { /** Um item com figura, que abre a ficha dele. */ pub item: Option<usize>, pub nome: String, pub sub: String, /** Apagado, por já estar feito ou pego. */ pub feito: bool, /** Com a bolinha que diz se já foi. */ pub bola: bool, pub vai: Option<Vai> }
pub enum Bloco { Titulo(String), Texto(String), Suave(String), Efeitos(Vec<String>), Itens(Vec<Linha>), Linhas(Vec<Linha>), /** O diário da missão, fechado para não contar a história. */ Historia(&'static str, Vec<String>) }

pub fn linha(nome: impl Into<String>, sub: impl Into<String>) -> Linha { Linha { nome: nome.into(), sub: sub.into(), ..Linha::default() } }
impl Mundo {
    fn ab(&self) -> Option<&Abiotico> { self.abiotico.as_ref() }
    fn linha_item(&self, k: &str, sub: impl Into<String>) -> Linha {
        match self.num.get(k) { Some(&i) => Linha { item: Some(i), ..linha(self.itens[i].n.clone(), sub) }, None => linha(self.ab().and_then(|a| a.nomes.get(k)).map_or(k, String::as_str), sub) }
    }
    fn saque(&self, s: &str) -> Vec<Linha> {
        let mut l: Vec<_> = self.ab().and_then(|a| a.saques.get(s)).cloned().unwrap_or_default();
        l.sort_by(|a, b| b.3.total_cmp(&a.3));
        l.iter().take(14).map(|(i, a, b, c)| self.linha_item(i, junta(&[&chance(*c), &faixa(*a, *b)]))).collect()
    }
    fn lugar_de(m: &Marca) -> String { junta(&[&m.l, &m.r]) }
    fn receita(&self, r: &Receita, l: &mut Vec<Bloco>) {
        let sei = self.flag(Some(r.k));
        let bancadas: Vec<&str> = r.b.iter().filter_map(|b| self.num.get(b)).map(|&i| self.itens[i].n.as_str()).collect();
        l.push(Bloco::Texto(format!("{}{}", tr(if sei { "Você já sabe esta receita." } else { "Você ainda não sabe esta receita." }), if bancadas.is_empty() { String::new() } else { format!(" {} {}.", tr("Feita em:"), bancadas.join(", ")) })));
        l.push(Bloco::Itens(r.de.iter().map(|(i, q)| self.linha_item(i, format!("×{q}"))).collect()));
        let mut en: Vec<&(String, String, String)> = vec![];
        for e in &r.en { match en.iter_mut().find(|x| x.0 == e.0 && x.2 == e.2) { Some(x) => *x = e, None => en.push(e) } }
        if en.is_empty() { if !sei { l.push(Bloco::Texto(tr("Costuma surgir sozinha quando você pega os ingredientes.").into())); } return }
        l.push(Bloco::Titulo(tr("Quem ensina").into()));
        l.push(Bloco::Linhas(en.iter().take(8).map(|(t, id, n)| {
            let jeito = match t.as_str() { "npc" => "Conversa com", "email" => "E-mail:", "receita" => "Aprende junto com", "pericia" => "Perícia:", "peixe" => "Ao pescar", "compendio" => "Compêndio:", "mata" => "Ao derrotar", _ => "" };
            let m = self.marcas.iter().position(|m| m.extra.as_ref().is_some_and(|x| match t.as_str() { "npc" => x.cv == *id, "email" => x.em.contains(id), _ => false }));
            Linha { vai: m.map(Vai::Ponto), ..linha(format!("{} {}", tr(jeito), if n.is_empty() { id } else { n }).trim().to_string(), m.map_or(String::new(), |k| Self::lugar_de(&self.marcas[k]))) }
        }).collect()));
    }
    /// De onde mais vem um item, além dos pontos dele.
    pub fn tem_fonte(&self, i: usize) -> bool {
        let x = &self.itens[i];
        !x.como.is_empty() || self.ab().is_some_and(|a| a.do_saque.contains_key(&x.chave) || a.receitas.iter().any(|r| r.1.i == x.chave) || a.melhorias.iter().any(|m| m.1 == x.chave))
    }
    pub fn extra_item(&self, i: usize) -> Vec<Bloco> {
        let (x, mut l) = (&self.itens[i], vec![]);
        if self.perfil.jogo == "cyberpunk2077" {
            if !x.como.is_empty() { l.push(Bloco::Texto(x.como.clone())); }
            if let Some(p) = x.preco { l.push(Bloco::Texto(format!("{} €$ {}", tr("Preço:"), mil(p)))); }
        }
        let Some(a) = self.ab() else { return l };
        let t = |s: &str| Bloco::Titulo(tr(s).into());
        struct Fonte { n: String, l: String, c: f64, p: Vec<(f32, f32, usize)> }
        let mut fontes: Vec<Fonte> = vec![];
        let mut num: HashMap<(&str, &str), usize> = HashMap::new();
        let saques = a.do_saque.get(&x.chave).map_or(&[][..], Vec::as_slice);
        for (s, _, _, c) in saques { for &k in a.saque_em.get(s).into_iter().flatten() {
            let m = &self.marcas[k];
            let n = *num.entry((&m.n, &m.l)).or_insert_with(|| { fontes.push(Fonte { n: m.n.clone(), l: m.l.clone(), c: 0., p: vec![] }); fontes.len() - 1 });
            fontes[n].c = fontes[n].c.max(*c);
            fontes[n].p.extend(m.p.map(|p| (p.x, p.y, p.camada)));
        } }
        let vale = |f: &Fonte| f.c * f.p.len().min(20) as f64;
        fontes.sort_by(|a, b| vale(b).total_cmp(&vale(a)));
        if !fontes.is_empty() { l.push(t("Pode vir de")); l.push(Bloco::Linhas(fontes.into_iter().take(10).map(|f| Linha { vai: Some(Vai::Pontos(f.p.clone())), ..linha(f.n, format!("{}, {} {}{}", f.l, f.p.len(), tr(if f.p.len() > 1 { "lugares" } else { "lugar" }), if f.c < 100. { format!("{}{}", tr(", chance de "), chance(f.c)) } else { String::new() })) }).collect())); }
        let mut bichos: Vec<&str> = vec![];
        for (s, ..) in saques { for (_, b) in &a.bichos { if b.s.contains(s) && !bichos.contains(&b.n.as_str()) { bichos.push(&b.n); } } }
        if !bichos.is_empty() { l.push(t("Cai de")); l.push(Bloco::Texto(format!("{}.", bichos.join(", ")))); }
        for (_, r) in a.receitas.iter().filter(|r| r.1.i == x.chave).take(3) { l.push(Bloco::Titulo(format!("{}{}", tr("Como fazer"), if r.q > 1 { format!(" (×{})", r.q) } else { String::new() }))); self.receita(r, &mut l); }
        if let Some(u) = a.usos.get(&x.chave) { l.push(t("Usado para fazer")); l.push(Bloco::Itens(u.iter().take(24).map(|k| self.linha_item(k, "")).collect())); if u.len() > 24 { l.push(Bloco::Texto(format!("{} {}", tr("e mais"), u.len() - 24))); } }
        if let Some(m) = a.melhorias.iter().find(|m| m.1 == x.chave) { l.push(t("Melhoria de")); l.push(Bloco::Itens(std::iter::once(self.linha_item(&m.0, "")).chain(m.2.iter().map(|(k, q)| self.linha_item(k, format!("×{q}")))).collect())); }
        let para: Vec<Linha> = a.melhorias.iter().filter(|m| m.0 == x.chave).map(|m| self.linha_item(&m.1, m.2.iter().map(|(k, q)| format!("{} ×{q}", self.num.get(k).map_or(k.as_str(), |&i| self.itens[i].n.as_str()))).collect::<Vec<_>>().join(", "))).collect();
        if !para.is_empty() { l.push(t("Melhora para")); l.push(Bloco::Itens(para)); }
        for (k, n) in [(&x.cozido, "Cozido vira"), (&x.municao, "Munição")] { if !k.is_empty() { l.push(t(n)); l.push(Bloco::Itens(vec![self.linha_item(k, "")])); } }
        let d = self.saque(&x.desmonte);
        if !d.is_empty() { l.push(t("Desmontado rende")); l.push(Bloco::Itens(d)); }
        l
    }
    pub fn extra_ponto(&self, k: usize) -> Vec<Bloco> {
        let (Some(a), Some(x)) = (self.ab(), self.marcas[k].extra.as_deref()) else { return vec![] };
        let mut l = vec![];
        let t = |s: &str| Bloco::Titulo(tr(s).into());
        if !x.pr.is_empty() { l.push(Bloco::Itens(x.pr.iter().map(|i| self.linha_item(i, tr(if self.num.get(i).is_some_and(|&i| self.tem(i)) { "Você já teve este" } else { "Precisa deste" }))).collect())); }
        let s = self.saque(&x.saque);
        if !s.is_empty() { l.push(t("Pode ter")); l.push(Bloco::Itens(s)); }
        if !x.vd.is_empty() { l.push(Bloco::Itens(x.vd.iter().map(|i| self.linha_item(i, "")).collect())); }
        if !x.em.is_empty() { l.push(Bloco::Linhas(x.em.iter().map(|e| match a.emails.iter().find(|y| y.0 == *e) { Some((_, y)) => Linha { bola: true, feito: self.flag(Some(y.k)), ..linha(y.n.clone(), y.de.clone()) }, None => linha(e.clone(), "") }).collect())); }
        if !x.rc.is_empty() {
            let mut rs: Vec<&String> = vec![];
            for r in &x.rc { if !rs.contains(&r) { rs.push(r); } }
            l.push(t("Ensina"));
            l.push(Bloco::Itens(rs.iter().filter_map(|r| a.receitas.iter().find(|y| y.0 == **r)).map(|(_, r)| { let sei = self.flag(Some(r.k)); Linha { feito: sei, ..self.linha_item(&r.i, tr(if sei { "Você já sabe" } else { "Ainda não aprendeu" })) } }).collect()));
        }
        if !x.zn.is_empty() {
            let mut p: Vec<(&Peixe, f64)> = a.peixes.iter().filter_map(|p| Some((p, p.z.iter().find(|z| z.0 == x.zn)?.1))).collect();
            p.sort_by(|a, b| b.1.total_cmp(&a.1));
            l.push(t("O que dá para pescar"));
            l.push(Bloco::Itens(p.iter().take(10).map(|(p, _)| { let f = self.flag(Some(p.k)); Linha { feito: f, ..self.linha_item(&p.i, junta(&[if p.raro { tr("raro") } else { "" }, tr(if f { "já pescado" } else { "ainda não pescado" })])) } }).collect()));
        }
        for b in x.bi.iter().take(4) { if let Some((_, b)) = a.bichos.iter().find(|y| y.0 == *b) {
            let mut s = format!("{}: {} {}, {} {}.", b.n, tr("vida"), numero(b.v), tr("dano"), numero(b.dano));
            for (n, d) in [("Fraco contra", &b.fr), ("Resiste a", &b.re), ("Imune a", &b.im)] { if !d.is_empty() { s += &format!(" {} {}.", tr(n), d.iter().map(|d| dano(d)).collect::<Vec<_>>().join(", ")); } }
            l.push(Bloco::Texto(s));
        } }
        l
    }
    pub fn extra_missao(&self, q: usize) -> Vec<Bloco> {
        let (q, mut l) = (&self.missoes[q], vec![]);
        if !q.resumo.is_empty() { l.extend(q.resumo.lines().filter(|x| !x.is_empty()).map(|x| Bloco::Texto(x.into()))); }
        let Some(a) = self.ab() else { return l };
        let tudo = |i: &str| Bloco::Itens(vec![self.linha_item(i, tr("Tudo sobre o item"))]);
        match q.tipo {
            'r' => if let Some((_, r)) = a.receitas.iter().find(|r| r.0 == q.refe) { l.push(tudo(&r.i)); self.receita(r, &mut l); },
            'c' => {
                if !q.s.is_empty() { l.push(Bloco::Texto(q.s.clone())); }
                let mut bs: Vec<&str> = vec![];
                for (_, b) in &a.bichos { if b.c == q.refe && !bs.contains(&b.n.as_str()) { bs.push(&b.n); } }
                if let Some(m) = q.mata { l.push(Bloco::Texto(format!("{} {m}: {}.", tr("Completa ao derrotar"), bs.join(", ")))); }
                let es: Vec<&str> = a.emails.iter().filter(|e| e.1.cu.contains(&q.refe)).map(|e| e.1.n.as_str()).collect();
                if !es.is_empty() { l.push(Bloco::Texto(format!("{} {}.", tr("Vem com o e-mail:"), es.join("; ")))); }
                if q.p.is_empty() && es.is_empty() && q.mata.is_none() { l.push(Bloco::Texto(tr("Entra no compêndio ao encontrar ou examinar de perto, ou durante a história.").into())); }
            }
            'e' => if !q.s.is_empty() { l.push(Bloco::Texto(format!("{} {}", tr("De:"), q.s))); },
            'f' => if let Some(p) = q.refe.parse::<usize>().ok().and_then(|n| a.peixes.get(n)) {
                l.push(tudo(&p.i));
                l.push(Bloco::Titulo(tr("Onde vive").into()));
                l.push(Bloco::Linhas(p.z.iter().map(|z| { let m = self.marcas.iter().position(|m| m.extra.as_ref().is_some_and(|x| x.zn == z.0)); Linha { vai: m.map(Vai::Ponto), ..linha(a.zonas.get(&z.0).filter(|n| !n.is_empty()).unwrap_or(&z.0).clone(), m.map_or(String::new(), |k| Self::lugar_de(&self.marcas[k]))) } }).collect()));
                let mut h: Vec<(&str, f64)> = p.hora.iter().filter(|h| *h.1 > 1.).map(|(k, v)| (match k.as_str() { "DawnMultiplier" => "amanhecer", "NoonMultiplier" => "meio-dia", "DuskMultiplier" => "entardecer", _ => "meia-noite" }, *v)).collect();
                h.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
                if !h.is_empty() { l.push(Bloco::Texto(format!("{} {}.", tr("Melhor horário:"), h.iter().map(|h| tr(h.0)).collect::<Vec<_>>().join(", ")))); }
                if p.ob { l.push(Bloco::Texto(tr("Só morde com a isca certa.").into())); }
            },
            _ => {}
        }
        l
    }
    /// O que uma loja aceita em troca.
    pub fn extra_loja(&self, l: usize) -> Vec<Bloco> { let a = &self.lojas[l].aceita; if a.is_empty() { vec![] } else { vec![Bloco::Titulo(tr("Aceita em troca").into()), Bloco::Itens(a.iter().map(|(k, q)| self.linha_item(k, if *q > 1 { format!("×{q}") } else { String::new() })).collect())] } }
}
/// O nome de um tipo de dano: vale o mais específico que se conhece.
fn dano(d: &str) -> String {
    let nome = |k: &str| Some(tr(match k { "Holy" => "sagrado", "Bleeding" => "sangramento", "XRay" => "raios X", "Sharp" => "corte", "Blunt" => "pancada", "Bullet" => "bala", "Electric" => "eletricidade", "Fire" => "fogo", "Cold" => "frio", "Acid" => "ácido", "Explosive" => "explosão", "Radiation" => "radiação", "Laser" => "laser", "Psychic" => "psíquico", "Poison" => "veneno", _ => return None }).to_string());
    let k: Vec<&str> = d.split('.').skip(1).collect();
    let fim = k.last().copied().unwrap_or(d);
    nome(fim).or_else(|| nome(k.first()?)).unwrap_or_else(|| fim.into())
}
