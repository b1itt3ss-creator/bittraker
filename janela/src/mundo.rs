//! O mapa de um jogo: os pontos de `mundo.json`, o que já foi feito e o que os filtros deixam passar.
//! Posições em pontos do mapa, com o y para baixo.
use crate::perfil::{MEU, Perfil};
use serde::Deserialize;
use serde::de::{Deserializer, MapAccess, Visitor};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

#[derive(Deserialize)]
pub struct ItemCru { n: String, g: String, i: Option<u32>, #[serde(default)] r: String, #[serde(default)] d: String, #[serde(default)] v: Vec<Vec<i64>>, #[serde(default)] o: f64 }
pub struct Item { pub chave: String, pub n: String, pub g: usize, pub i: Option<u32>, pub r: String, pub d: String, /** Loja, preço, moeda e estoque. */ pub v: Vec<Vec<i64>>, /** Pontos onde ele está. */ pub m: Vec<usize>, o: f64, b: String, cod: String }
/// Os itens na ordem do arquivo.
struct EmOrdem(Vec<(String, ItemCru)>);
impl<'de> Deserialize<'de> for EmOrdem {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V;
        impl<'de> Visitor<'de> for V {
            type Value = EmOrdem;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("itens") }
            fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<EmOrdem, A::Error> { let mut l = vec![]; while let Some(e) = m.next_entry()? { l.push(e); } Ok(EmOrdem(l)) }
        }
        d.deserialize_map(V)
    }
}
#[derive(Deserialize)]
struct MarcaCrua {
    t: String, #[serde(default)] f: Vec<Option<i64>>, #[serde(default)] n: String, #[serde(default)] l: String, #[serde(default)] r: String, p: Option<Vec<f32>>, #[serde(default)] c: String, #[serde(default)] m: String,
    #[serde(default)] i: Vec<(String, u32, Option<i64>)>, #[serde(default)] como: String, #[serde(default)] q: String, #[serde(default)] d: String, ic: Option<i64>, x: Option<f32>, #[serde(default)] para: String, so: Option<[i64; 2]>, #[serde(default)] apx: bool,
}
#[derive(Deserialize)]
struct LojaCrua { n: String, p: Option<Vec<f32>>, #[serde(default)] l: String, #[serde(default)] r: String }
#[derive(Deserialize)]
struct Arquivo { #[serde(default)] lugares: HashMap<String, [f32; 4]>, itens: EmOrdem, marcas: Vec<MarcaCrua>, #[serde(default)] lojas: Vec<LojaCrua>, #[serde(default)] sem_lugar: Vec<Vec<Value>> }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Alvo { Ponto(usize), Item(usize) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lugar { pub x: f32, pub y: f32, pub camada: usize, pub alt: Option<f32> }
#[derive(Default)]
pub struct Marca {
    pub t: String, pub f: Vec<i64>, pub n: String, pub l: String, pub r: String, pub p: Option<Lugar>, /** Categorias, a principal primeiro. */ pub g: Vec<usize>, /** Item, quantos e o sinal de que foi pego. */ pub i: Vec<(usize, u32, Option<i64>)>,
    pub como: String, pub q: String, pub d: String, pub ic: Option<i64>, pub x: Option<f32>, pub para: String, so: Option<[i64; 2]>, pub apx: bool, /** A porta da masmorra em que está. */ pub entrada: Option<usize>, pub loja: Option<usize>, pub id: String, b: String,
}
pub struct Loja { pub n: String, pub l: String, /** Item, preço, moeda e estoque. */ pub v: Vec<(usize, i64, i64, i64)> }
pub struct Rotulo { pub n: String, pub x: f32, pub y: f32, pub camada: usize, peso: usize }
/// Onde o personagem está.
#[derive(Clone, PartialEq)]
pub struct Eu { pub x: f32, pub y: f32, pub camada: usize, pub alt: f32, pub ang: f32, pub vivo: bool }
#[derive(Default)]
pub struct Contas { pub cats: Vec<(usize, usize)>, pub feitos: usize, pub total: usize }
/// Pontos desenhados juntos num lugar.
#[derive(Clone)]
pub struct Monte { pub ms: Vec<usize>, pub x: f32, pub y: f32 }

pub struct Mundo {
    pub perfil: Perfil, pub itens: Vec<Item>, pub marcas: Vec<Marca>, pub lojas: Vec<Loja>, pub rotulos: Vec<Rotulo>, pub regioes: Vec<String>, /** O item que representa cada categoria. */ pub amostra: Vec<Option<usize>>,
    lugares: HashMap<String, [f32; 4]>, ordem: HashMap<i64, usize>, fixas: usize, viagens: Vec<usize>, bits: Vec<u8>, tenho: HashSet<String>, manual: HashSet<String>,
    pub ligados: HashSet<usize>, pub faltam: bool, pub nao_tenho: bool, pub agrupa: bool, pub fechados: HashSet<String>, pub camada: usize, pub regiao: String,
    vis: Option<Vec<usize>>, montes: Option<(i32, Vec<Monte>)>, contas: Option<Contas>,
}

/// Sem acento e em minúsculas, para a busca.
pub fn norm(t: &str) -> String {
    t.chars().flat_map(char::to_lowercase).filter(|c| !('\u{300}'..='\u{36f}').contains(c)).map(|c| match c { 'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a', 'é' | 'è' | 'ê' | 'ë' => 'e', 'í' | 'ì' | 'î' | 'ï' => 'i', 'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o', 'ú' | 'ù' | 'û' | 'ü' => 'u', 'ç' => 'c', 'ñ' => 'n', c => c }).collect()
}
fn cod(k: &str) -> String {
    let Some((c, i)) = k.split_once(':') else { return k.into() };
    let n: u32 = i.parse().unwrap_or(0);
    format!("{}{i}", match c { "1" if (200000..300000).contains(&n) || (2200000..2300000).contains(&n) => "a", "1" => "g", "2" => "w", "3" => "p", "4" => "t", _ => "c" })
}
fn lugar(p: &[f32]) -> Option<Lugar> { Some(Lugar { x: *p.first()?, y: *p.get(1)?, camada: *p.get(2)? as usize, alt: p.get(3).copied() }) }
fn longe(a: Lugar, b: Lugar) -> f32 { (a.x - b.x).hypot(a.y - b.y) }

impl Mundo {
    /// Lê e monta. Demora um pouco: fora da linha da janela.
    pub fn abrir(pasta: &Path, jogo: &str) -> Option<Mundo> {
        let perfil = Perfil::de(jogo)?;
        let a: Arquivo = serde_json::from_slice(&std::fs::read(pasta.join("mundo.json")).ok()?).ok()?;
        Some(Self::montar(perfil, a))
    }
    fn montar(perfil: Perfil, a: Arquivo) -> Mundo {
        // Os sinais vão numerados como o núcleo os conta: todos os do arquivo, em ordem.
        let mut fs: BTreeSet<i64> = BTreeSet::new();
        for m in &a.marcas { fs.extend(m.f.iter().flatten()); fs.extend(m.so.map(|s| s[0])); fs.extend(m.i.iter().filter_map(|i| i.2)); }
        fs.extend(a.sem_lugar.iter().filter_map(|x| x.get(2)?.as_i64()));
        let ordem = fs.into_iter().enumerate().map(|(i, f)| (f, i)).collect();
        let mut lojas: Vec<Loja> = a.lojas.iter().map(|l| Loja { n: l.n.clone(), l: l.l.clone(), v: vec![] }).collect();
        let outros = perfil.cats.len() - 1;
        let mut itens: Vec<Item> = a.itens.0.into_iter().map(|(k, i)| Item { b: norm(&i.n), cod: cod(&k), g: perfil.cat(&i.g).unwrap_or(outros), chave: k, n: i.n, i: i.i, r: i.r, d: i.d, v: i.v, m: vec![], o: i.o }).collect();
        let num: HashMap<String, usize> = itens.iter().enumerate().map(|(k, i)| (i.chave.clone(), k)).collect();
        for (k, i) in itens.iter().enumerate() { for v in &i.v { if let Some(l) = lojas.get_mut(v[0] as usize) { let x = |n: usize| v.get(n).copied().unwrap_or(0); l.v.push((k, x(1), x(2), x(3))); } } }
        let mut marcas: Vec<Marca> = vec![];
        let mut mapas: Vec<String> = vec![];
        for m in a.marcas {
            let mut i: Vec<_> = m.i.into_iter().filter_map(|(k, q, f)| Some((*num.get(&k)?, q, f))).collect();
            i.sort_by_key(|x| itens[x.0].g);
            let mut g: Vec<usize> = vec![];
            for x in &i { if !g.contains(&itens[x.0].g) { g.push(itens[x.0].g); } }
            if i.is_empty() {
                g.push(match m.t.as_str() { "chefe" => perfil.cat(&format!("chefe_{}", if m.c.is_empty() { "campo" } else { &m.c })), "local" => Some(perfil.local(m.ic.unwrap_or(0))), t => perfil.cat(t) }.unwrap_or(outros));
            }
            if m.como == "escaravelho" { g.extend(perfil.cat("escaravelho")); }
            mapas.push(m.m);
            marcas.push(Marca { t: m.t, f: m.f.into_iter().flatten().collect(), n: m.n, l: m.l, r: m.r, p: m.p.as_deref().and_then(lugar), g, i, como: m.como, q: m.q, d: m.d, ic: m.ic, x: m.x, para: m.para, so: m.so, apx: m.apx, ..Marca::default() });
        }
        for (k, l) in a.lojas.into_iter().enumerate() {
            if let Some(p) = l.p.as_deref().and_then(lugar).filter(|_| !lojas[k].v.is_empty()) { marcas.push(Marca { t: "loja".into(), n: l.n, l: l.l, r: l.r, p: Some(p), g: perfil.cat("loja").into_iter().collect(), loja: Some(k), ..Marca::default() }); }
        }
        for (k, m) in marcas.iter_mut().enumerate() {
            for x in &m.i { let l = &mut itens[x.0].m; if l.last() != Some(&k) { l.push(k); } }
            if let Some(x) = m.i.first() { m.n = if m.i.len() > 1 { idioma::tf!("{} e mais {}", itens[x.0].n, m.i.len() - 1) } else { itens[x.0].n.clone() }; }
            else if m.t == "guia" && !m.n.is_empty() { m.n = format!("{} {}", idioma::tr("Estátua-guia:"), m.n); }
            else if !m.para.is_empty() { m.n = format!("Portal: {}", m.para); }
            let um = idioma::tr(&perfil.cats[m.g[0]].um);
            if m.n.is_empty() { m.n = um.into(); }
            m.id = match (m.f.first(), m.p) { (Some(f), _) => f.to_string(), (None, Some(p)) => format!("{}{}_{}", m.t, p.x.round(), p.y.round()), _ => format!("{}{k}", m.t) };
            m.b = norm(&[m.n.as_str(), um, &m.i.iter().map(|x| itens[x.0].n.as_str()).collect::<Vec<_>>().join(" "), &m.l, &m.r, &m.q, &m.d].join(" "));
        }
        // A porta de cada masmorra: o que fica lá dentro aparece no mapa longe dela.
        let fundo: Vec<usize> = ["loc_catacumba", "loc_heroi", "loc_caverna", "loc_tunel"].iter().filter_map(|c| perfil.cat(c)).collect();
        let portas: Vec<usize> = (0..mapas.len()).filter(|&k| marcas[k].t == "local" && marcas[k].p.is_some() && fundo.contains(&marcas[k].g[0])).collect();
        for k in 0..mapas.len() {
            let (m, onde) = (&marcas[k], &mapas[k]);
            let Some(p) = m.p.filter(|_| m.t != "local" && ["m30", "m31", "m32", "m40", "m41", "m42", "m43"].iter().any(|x| onde.starts_with(x))) else { continue };
            let porta = portas.iter().copied().find(|&e| mapas[e].get(..9) == onde.get(..9)).or_else(|| portas.iter().copied().find(|&e| marcas[e].n == m.l && marcas[e].p.unwrap().camada == p.camada));
            if let Some(e) = porta.filter(|&e| longe(marcas[e].p.unwrap(), p) > 15.) { marcas[k].entrada = Some(e); }
        }
        // O nome da região no meio das graças dela que ficam a céu aberto.
        let mut por: HashMap<(String, usize), Vec<Lugar>> = HashMap::new();
        for k in 0..mapas.len() { let m = &marcas[k]; if let Some(p) = m.p.filter(|_| m.t == perfil.viagem && (mapas[k].starts_with("m6") || mapas[k].starts_with("m12"))) { por.entry((m.r.clone(), p.camada)).or_default().push(p); } }
        let mut rotulos: Vec<Rotulo> = por.into_iter().map(|((n, camada), l)| { let q = l.len() as f32; Rotulo { n, camada, x: l.iter().map(|p| p.x).sum::<f32>() / q, y: l.iter().map(|p| p.y).sum::<f32>() / q, peso: l.len() } }).collect();
        rotulos.sort_by(|a, b| b.peso.cmp(&a.peso).then(a.n.cmp(&b.n)));
        let mut amostra: Vec<Option<usize>> = vec![None; perfil.cats.len()];
        for m in &marcas { for x in &m.i { let a = &mut amostra[itens[x.0].g]; if a.is_none_or(|k| itens[x.0].o < itens[k].o) { *a = Some(x.0); } } }
        let mut regioes: Vec<String> = marcas.iter().map(|m| m.r.clone()).filter(|r| !r.is_empty()).collect::<HashSet<_>>().into_iter().collect();
        regioes.sort_by_key(|r| norm(r));
        Mundo { fixas: marcas.len(), viagens: (0..marcas.len()).filter(|&k| marcas[k].t == perfil.viagem && marcas[k].p.is_some()).collect(), ligados: (0..perfil.cats.len()).filter(|&k| !perfil.cats[k].off).collect(), fechados: ["Consumo".to_string()].into(), perfil, itens, marcas, lojas, rotulos, regioes, amostra, lugares: a.lugares, ordem,
            bits: vec![], tenho: HashSet::new(), manual: HashSet::new(), faltam: true, nao_tenho: false, agrupa: false, camada: 0, regiao: String::new(), vis: None, montes: None, contas: None }
    }
    // ---- progresso
    pub fn aplica(&mut self, d: &Value) {
        let l = |k: &str| d[k].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect();
        self.bits = d["flags"].as_str().unwrap_or("").as_bytes().to_vec();
        self.tenho = l("itens"); self.manual = l("manual");
        self.muda();
    }
    pub fn auto(&self, f: i64) -> bool { self.ordem.get(&f).is_some_and(|&i| self.bits.get(i) == Some(&b'1')) }
    pub fn flag(&self, f: Option<i64>) -> bool { f.is_some_and(|f| f > 0 && (self.auto(f) || (!self.manual.is_empty() && self.manual.contains(&f.to_string())))) }
    /// Leyndell tem duas versões, antes e depois de queimar: só vale a que existe agora.
    fn existe(&self, m: &Marca) -> bool { m.so.is_none_or(|s| self.auto(s[0]) == (s[1] != 0)) }
    pub fn feita(&self, k: usize) -> bool { let m = &self.marcas[k]; if !m.i.is_empty() { m.i.iter().all(|i| self.flag(i.2)) } else if !m.f.is_empty() { m.f.iter().all(|f| self.flag(Some(*f))) } else { self.manual.contains(&m.id) } }
    pub fn conta(&self, k: usize) -> bool { let m = &self.marcas[k]; !m.i.is_empty() || !m.f.is_empty() }
    pub fn tem(&self, item: usize) -> bool { self.tenho.contains(&self.itens[item].cod) }
    pub fn pego(&self, item: usize) -> bool { self.tem(item) || self.itens[item].m.iter().any(|&k| self.marcas[k].i.iter().any(|x| x.0 == item && self.flag(x.2))) }
    /// O que marcar à mão para este ponto; vazio quando o save já diz tudo ou não há o que marcar.
    pub fn a_mao(&self, k: usize) -> Vec<String> {
        let m = &self.marcas[k];
        if m.loja.is_some() || m.t == MEU { return vec![]; }
        if m.f.is_empty() { return vec![m.id.clone()]; }
        m.f.iter().filter(|f| !self.auto(**f)).map(|f| f.to_string()).collect()
    }
    /// O que mostrar no mapa para um passo da rota ou item de coleção.
    pub fn alvo(&self, p: &Value) -> Option<Alvo> {
        if p["onde_mapa"] == false { return None; }
        let item = |k: &str| self.itens.iter().position(|i| i.chave == k);
        if let Some(k) = p["chave_mapa"].as_str() { return item(k).map(Alvo::Item); }
        for c in p["auto_mapa"].as_array().into_iter().flatten() {
            if let Some(f) = c["flag"].as_i64() { if let Some(k) = self.marcas.iter().position(|m| m.f.contains(&f)) { return Some(Alvo::Ponto(k)); } }
            if let (Some(t), Some(n)) = (c["item"][0].as_str(), c["item"][1].as_i64()) { if let Some(k) = item(&format!("{}:{n}", match t { "w" => 2, "p" => 3, "t" => 4, "c" => 5, _ => 1 })) { return Some(Alvo::Item(k)); } }
        }
        let f = p["ponto"].as_i64()?;
        self.marcas.iter().position(|m| m.p.is_some() && m.f.contains(&f)).map(Alvo::Ponto)
    }
    /// O ponto do mapa ligado a um alvo: o primeiro que ainda falta.
    pub fn ponto_do(&self, a: Alvo) -> Option<usize> {
        let l: Vec<usize> = match a { Alvo::Ponto(k) => vec![k], Alvo::Item(i) => self.itens[i].m.clone() }.into_iter().filter(|&k| self.marcas[k].p.is_some()).collect();
        l.iter().copied().find(|&k| !self.feita(k)).or(l.first().copied())
    }
    // ---- pontos da própria pessoa
    pub fn usa_notas(&mut self, notas: &Value) {
        self.marcas.truncate(self.fixas);
        let meu = self.perfil.cat(MEU).unwrap_or(0);
        for n in notas.as_array().into_iter().flatten() {
            let p: Vec<f32> = n["p"].as_array().into_iter().flatten().filter_map(|x| x.as_f64().map(|x| x as f32)).collect();
            let t = |k: &str| n[k].as_str().unwrap_or("").to_string();
            self.marcas.push(Marca { t: MEU.into(), n: t("n"), d: t("d"), id: t("id"), p: lugar(&p), g: vec![meu], b: norm(&(t("n") + " " + &t("d"))), ..Marca::default() });
        }
        self.muda();
    }
    pub fn notas(&self) -> Value { self.marcas[self.fixas..].iter().map(|m| { let p = m.p.unwrap(); json!({ "id": m.id, "n": m.n, "d": m.d, "p": [p.x, p.y, p.camada] }) }).collect() }
    // ---- filtros
    /// Algo que muda o que aparece mudou.
    pub fn muda(&mut self) { self.vis = None; self.montes = None; self.contas = None; }
    fn passa(&self, k: usize) -> bool {
        let m = &self.marcas[k];
        m.p.is_some_and(|p| p.camada == self.camada) && m.g.iter().any(|g| self.ligados.contains(g)) && (self.regiao.is_empty() || m.r == self.regiao) && self.existe(m) && (!self.faltam || !self.feita(k)) && (!self.nao_tenho || m.i.is_empty() || m.i.iter().any(|i| !self.tem(i.0)))
    }
    /// Os grupos ficam em quadrados fixos no mapa, então não mudam ao arrastar.
    pub fn montes(&mut self, s: f32, sel: &[usize]) -> Vec<Monte> {
        let vis = match self.vis.take() { Some(v) => v, None => { self.montes = None; (0..self.marcas.len()).filter(|&k| self.passa(k) || sel.contains(&k) && self.marcas[k].p.is_some_and(|p| p.camada == self.camada)).collect() } };
        let meio = (s.log2() * 2.).round() as i32;
        let chave = if self.agrupa || s < 0.22 { meio } else { i32::MAX };
        if self.montes.as_ref().is_none_or(|m| m.0 != chave) {
            let lug = |k: usize| self.marcas[k].p.unwrap();
            let l = if chave == i32::MAX {
                let mut l: Vec<Monte> = vis.iter().map(|&k| Monte { ms: vec![k], x: lug(k).x, y: lug(k).y }).collect();
                l.sort_by(|a, b| a.y.total_cmp(&b.y));
                l
            } else {
                let n = meio as f32 / 2.;
                let e = n.exp2();
                let lado = (if n >= 1. { 20. } else if n >= 0. { 30. } else { 40. }) / e;
                let mut h: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
                for &k in &vis { let p = lug(k); h.entry(((p.x / lado).floor() as i32, (p.y / lado).floor() as i32)).or_default().push(k); }
                let mut g: Vec<_> = h.into_iter().collect();
                g.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then(a.0.cmp(&b.0)));
                let mut l: Vec<Monte> = vec![];
                for (_, ms) in g {
                    let q = ms.len() as f32;
                    let (x, y) = (ms.iter().map(|&k| lug(k).x).sum::<f32>() / q, ms.iter().map(|&k| lug(k).y).sum::<f32>() / q);
                    // Os menores entram no vizinho maior quando os círculos se tocariam na tela.
                    let v = if n < 1.4 { l.iter_mut().find(|o| (o.x - x).hypot(o.y - y) * e * 0.84 < raio(o.ms.len()) + raio(ms.len()) - 3.) } else { None };
                    match v { Some(v) => v.ms.extend(ms), None => l.push(Monte { ms, x, y }) }
                }
                l
            };
            self.montes = Some((chave, l));
        }
        self.vis = Some(vis);
        self.montes.as_ref().unwrap().1.clone()
    }
    pub fn contas(&mut self) -> &Contas {
        if self.contas.is_none() {
            let mut c = Contas { cats: vec![(0, 0); self.perfil.cats.len()], ..Contas::default() };
            let escaravelho = self.perfil.cat("escaravelho");
            for (k, m) in self.marcas.iter().enumerate() {
                if m.p.is_none_or(|p| p.camada != self.camada) || !self.existe(m) || (!self.regiao.is_empty() && m.r != self.regiao) { continue }
                let mut soma = |g: usize, f: bool| { c.cats[g].1 += 1; if f { c.cats[g].0 += 1; } };
                for i in &m.i { let f = self.flag(i.2); soma(self.itens[i.0].g, f); }
                if m.i.is_empty() { soma(m.g[0], self.feita(k)); }
                if m.como == "escaravelho" { if let Some(g) = escaravelho { soma(g, self.feita(k)); } }
                c.total += m.i.len(); c.feitos += m.i.iter().filter(|i| self.flag(i.2)).count();
            }
            self.contas = Some(c);
        }
        self.contas.as_ref().unwrap()
    }
    /// Categoria que o pino representa: a primeira ligada entre as do ponto.
    pub fn tipo(&self, k: usize) -> usize { let g = &self.marcas[k].g; g.iter().copied().find(|g| self.ligados.contains(g)).unwrap_or(g[0]) }
    /// O item desenhado no pino: o que falta, dentro das categorias ligadas.
    pub fn item_do_pino(&self, k: usize) -> Option<usize> {
        let l = &self.marcas[k].i;
        let on = |i: &&(usize, u32, Option<i64>)| self.ligados.contains(&self.itens[i.0].g);
        l.iter().find(|i| on(i) && !self.flag(i.2)).or_else(|| l.iter().find(on)).or(l.first()).map(|i| i.0)
    }
    /// O ponto de viagem mais perto e a distância até ele.
    pub fn viagem_perto(&self, k: usize) -> Option<(usize, f32)> {
        let m = &self.marcas[k];
        let p = m.p.filter(|_| m.t != self.perfil.viagem)?;
        self.viagens.iter().filter(|&&g| self.existe(&self.marcas[g])).filter_map(|&g| self.marcas[g].p.filter(|q| q.camada == p.camada).map(|q| (g, longe(p, q)))).min_by(|a, b| a.1.total_cmp(&b.1))
    }
    pub fn distancia(&self, a: usize, b: usize) -> f32 { match (self.marcas[a].p, self.marcas[b].p) { (Some(a), Some(b)) => longe(a, b), _ => 0. } }
    /// O que bate com todas as palavras: itens, e lugares, chefes e pessoas.
    pub fn busca(&self, q: &str) -> (Vec<usize>, Vec<usize>) {
        let q = norm(q); let q: Vec<&str> = q.split_whitespace().collect();
        let bate = |b: &str| q.iter().all(|x| b.contains(x));
        ((0..self.itens.len()).filter(|&k| bate(&self.itens[k].b)).take(24).collect(), (0..self.marcas.len()).filter(|&k| { let m = &self.marcas[k]; m.p.is_some() && m.i.is_empty() && bate(&m.b) && self.existe(m) }).take(24).collect())
    }
    /// Categorias que batem com a busca, pelo nome ou pelo grupo.
    pub fn busca_cats(&mut self, q: &str) -> Vec<usize> {
        let q = norm(q); let q: Vec<&str> = q.split_whitespace().collect();
        if q.is_empty() { return vec![]; }
        self.contas();
        let c = self.contas.as_ref().unwrap();
        let mut l: Vec<(bool, usize)> = vec![];
        for g in &self.perfil.grupos { for k in g.tem.clone().filter(|&k| c.cats[k].1 > 0) {
            let a = norm(idioma::tr(&self.perfil.cats[k].n));
            let b = format!("{a} {}", norm(idioma::tr(&g.n)));
            if q.iter().all(|x| b.contains(x)) { l.push((!q.iter().all(|x| a.contains(x)), k)); }
        } }
        l.sort_by_key(|x| x.0);
        l.into_iter().map(|x| x.1).collect()
    }
    /// Do lugar que o jogo informa para o mapa.
    pub fn onde(&self, o: &Value, vivo: bool) -> Option<Eu> {
        let n = |v: &Value, k: usize| v[k].as_f64().unwrap_or(0.);
        let (m, p) = (&o[0], &o[1]);
        let b = |k: usize| n(m, k) as i64;
        let (px, py, pz, ang) = (n(p, 0) as f32, n(p, 1) as f32, n(p, 2) as f32, n(p, 3) as f32);
        if b(0) == 60 || b(0) == 61 {
            let q = 2f32.powi((b(3) & 15).min(2) as i32);
            let t = |i: i64| (i as f32 * q + (q - 1.) / 2.) * 256.;
            return Some(Eu { x: t(b(1)) + px - 7040., y: 16512. - t(b(2)) - pz, camada: if b(0) == 61 { 2 } else { 0 }, alt: py, ang, vivo });
        }
        let l = self.lugares.get(&format!("{}_{}_{}", b(0), b(1), b(2))).or_else(|| self.lugares.get(&format!("{}_{}_0", b(0), b(1))))?;
        Some(Eu { x: l[0] + px, y: l[1] - pz, camada: l[2] as usize, alt: py + l[3], ang, vivo })
    }
    // ---- o que a pessoa deixou escolhido
    pub fn escolhas(&self) -> Value {
        json!({ "ligados": self.ligados.iter().map(|&k| &self.perfil.cats[k].id).collect::<BTreeSet<_>>(), "faltam": self.faltam, "naoTenho": self.nao_tenho, "agrupa": self.agrupa, "fechados": self.fechados.iter().collect::<BTreeSet<_>>(), "camada": self.camada })
    }
    pub fn lembra(&mut self, v: &Value) {
        let Some(l) = v["ligados"].as_array() else { return };
        self.ligados = l.iter().filter_map(|x| self.perfil.cat(x.as_str()?)).collect();
        self.fechados = v["fechados"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect();
        self.faltam = v["faltam"] == true; self.nao_tenho = v["naoTenho"] == true; self.agrupa = v["agrupa"] == true;
        self.camada = (v["camada"].as_u64().unwrap_or(0) as usize).min(self.perfil.cam.len() - 1);
        self.muda();
    }
}
pub fn raio(n: usize) -> f32 { if n > 1 { (13. + (n as f32).log2() * 1.7).min(24.) } else { 16. } }
