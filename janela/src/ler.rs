//! Lê o `mundo.json` que o extrator deixou e monta o mapa: cada jogo guarda os pontos do seu jeito.
use crate::extras::Abiotico;
use crate::mundo::*;
use crate::perfil::{Camada, Perfil};
use serde::Deserialize;
use serde::de::{Deserializer, MapAccess, Visitor};
use serde_json::Value;
use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;

/// Um `null` vale o mesmo que não ter o campo.
fn nulo<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(d: D) -> Result<T, D::Error> { Ok(Option::<T>::deserialize(d)?.unwrap_or_default()) }
#[derive(Deserialize, Default)]
#[serde(default)]
struct ItemCru { n: String, g: String, i: Value, r: Value, d: String, v: Vec<Vec<i64>>, o: f64, s: Value, tp: String, ef: Vec<String>, q: Value, e: Vec<f32>, c: Vec<f32>, m: String, a: Vec<(String, Value)>, fl: String, ds: String, mu: String, cz: String, ids: Vec<String>, como: String, fab: String, pr: Option<f64> }
/// Pares na ordem do arquivo.
struct EmOrdem<T>(Vec<(String, T)>);
impl<T> Default for EmOrdem<T> { fn default() -> Self { EmOrdem(vec![]) } }
impl<'de, T: Deserialize<'de>> Deserialize<'de> for EmOrdem<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for V<T> {
            type Value = EmOrdem<T>;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str("itens") }
            fn visit_map<A: MapAccess<'de>>(self, mut m: A) -> Result<EmOrdem<T>, A::Error> { let mut l = vec![]; while let Some(e) = m.next_entry()? { l.push(e); } Ok(EmOrdem(l)) }
        }
        d.deserialize_map(V(std::marker::PhantomData))
    }
}
#[derive(Deserialize, Default)]
#[serde(default)]
struct MarcaCrua {
    t: String, g: Vec<String>, f: Vec<Option<i64>>, #[serde(deserialize_with = "nulo")] n: String, l: String, r: String, p: Option<Vec<Option<f32>>>, c: String, m: String, #[serde(deserialize_with = "nulo")] i: Vec<Vec<Value>>, como: String, #[serde(deserialize_with = "nulo")] q: String, d: String,
    ic: Option<i64>, x: Option<f32>, para: String, so: Value, ap: Option<i64>, apx: bool, #[serde(alias = "vai")] ate: Option<Vec<Option<f32>>>, b: usize, mi: Value, key: String, nota: String, loja: Option<usize>, tp: String, da: String, metro: bool,
    cv: String, cq: String, cu: Vec<String>, em: Vec<String>, rc: Vec<String>, pr: Vec<String>, bi: Vec<String>, vd: Vec<String>, zn: String, lj: String, cp: String, s: String,
}
#[derive(Deserialize)]
struct LojaCrua { n: String, p: Option<Vec<Option<f32>>>, #[serde(default)] l: String, #[serde(default)] r: String }
#[derive(Deserialize, Default)]
#[serde(default)]
struct MissaoCrua { id: String, n: String, #[serde(deserialize_with = "nulo")] c: String, cid: String, f: Option<i64>, pai: Option<String>, premios: Vec<(String, i64)>, passos: Vec<(String, String)>, d: String, r: String, s: String }
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Receita { pub i: String, pub q: i64, pub de: Vec<(String, i64)>, pub b: Vec<String>, pub c: String, pub k: i64, /** Quem ensina: de que jeito, quem e o nome. */ pub en: Vec<(String, String, String)> }
#[derive(Deserialize)]
pub struct Bicho { pub n: String, pub v: f64, pub dano: f64, pub s: Vec<String>, pub c: String, pub fr: Vec<String>, pub re: Vec<String>, pub im: Vec<String> }
#[derive(Deserialize)]
pub struct Email { pub n: String, pub de: String, pub cu: Vec<String>, pub k: i64 }
#[derive(Deserialize)]
struct Verbete { n: String, s: String, t: Vec<String>, m: Option<i64>, k: i64 }
#[derive(Deserialize)]
pub struct Peixe { id: String, pub i: String, pub raro: bool, pub z: Vec<(String, f64)>, pub ob: bool, pub hora: HashMap<String, f64>, pub k: i64 }
#[derive(Deserialize)]
struct Bolso { id: String, n: String, k: i64 }
#[derive(Deserialize)]
struct Balcao { v: Vec<(String, i64, i64, Option<(String, Option<String>)>)>, a: Vec<(String, i64)> }
#[derive(Deserialize)]
pub struct TantoFaz { pub n: String, l: Vec<String> }
#[derive(Deserialize, Default)]
#[serde(default)]
struct Arquivo {
    lugares: HashMap<String, Value>, camadas: Vec<Camada>, itens: EmOrdem<ItemCru>, marcas: Vec<MarcaCrua>, lojas: Value, sem_lugar: Vec<Vec<Value>>, missoes: Vec<MissaoCrua>, chaves: Vec<String>, todas: bool, objetos: HashMap<String, String>, fechos: HashMap<String, Vec<Option<String>>>, lados: Value,
    receitas: EmOrdem<Receita>, melhorias: Vec<(String, String, Vec<(String, i64)>)>, saques: HashMap<String, Vec<(String, i64, i64, f64)>>, bichos: EmOrdem<Bicho>, emails: EmOrdem<Email>, compendio: EmOrdem<Verbete>, peixes: Vec<Peixe>, zonas: HashMap<String, String>, mapas: Vec<Bolso>, tanto_faz: HashMap<String, TantoFaz>,
}

/// A chave de um item do Elden Ring no inventário do save.
fn cod(k: &str) -> String {
    let Some((c, i)) = k.split_once(':') else { return k.into() };
    let n: u32 = i.parse().unwrap_or(0);
    format!("{}{i}", match c { "1" if (200000..300000).contains(&n) || (2200000..2300000).contains(&n) => "a", "1" => "g", "2" => "w", "3" => "p", "4" => "t", _ => "c" })
}
pub fn lugar(p: &[Option<f32>]) -> Option<Lugar> { let v = |k: usize| p.get(k).copied().flatten(); Some(Lugar { x: v(0)?, y: v(1)?, camada: v(2).unwrap_or(0.) as usize, alt: v(3), andar: v(4).map(|a| a as i32) }) }
/// Compara nomes sem acento, com os números pelo valor.
pub fn natural(a: &str, b: &str) -> Ordering {
    let (a, b) = (norm(a), norm(b));
    let (mut a, mut b) = (a.trim_start_matches(|c: char| !c.is_alphanumeric()), b.trim_start_matches(|c: char| !c.is_alphanumeric()));
    loop {
        let (Some(x), Some(y)) = (a.chars().next(), b.chars().next()) else { return a.len().cmp(&b.len()) };
        if x.is_ascii_digit() && y.is_ascii_digit() {
            let n = |t: &str| t.find(|c: char| !c.is_ascii_digit()).unwrap_or(t.len());
            let (i, j) = (n(a), n(b));
            let r = a[..i].parse::<u64>().unwrap_or(u64::MAX).cmp(&b[..j].parse::<u64>().unwrap_or(u64::MAX));
            if r != Ordering::Equal { return r; }
            (a, b) = (&a[i..], &b[j..]);
        } else {
            if x != y { return x.cmp(&y); }
            (a, b) = (&a[x.len_utf8()..], &b[y.len_utf8()..]);
        }
    }
}
fn junta(l: &[&str], entre: &str) -> String { l.iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(entre) }
fn sem_repetir<T: PartialEq>(l: impl IntoIterator<Item = T>) -> Vec<T> { let mut r = vec![]; for x in l { if !r.contains(&x) { r.push(x); } } r }
fn trios(l: &[f32]) -> Vec<(f32, f32, usize)> { l.chunks_exact(3).map(|c| (c[0], c[1], c[2] as usize)).collect() }

/// Lê e monta. Demora um pouco: fora da linha da janela.
pub fn abrir(pasta: &Path, jogo: &str) -> Option<Mundo> {
    let perfil = Perfil::de(jogo)?;
    let a: Arquivo = match serde_json::from_slice(&std::fs::read(pasta.join("mundo.json")).ok()?) { Ok(a) => a, Err(e) => { eprintln!("mundo.json de {jogo}: {e}"); return None } };
    let mut m = montar(perfil, a);
    m.andares = std::fs::read(pasta.join("andares.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    Some(m)
}
fn montar(mut perfil: Perfil, mut a: Arquivo) -> Mundo {
    // Os sinais vão numerados como o núcleo os conta: todos os do arquivo, em ordem.
    let mut fs: BTreeSet<i64> = BTreeSet::new();
    for m in &a.marcas { fs.extend(m.f.iter().flatten()); fs.extend(m.so[0].as_i64()); fs.extend(m.i.iter().filter_map(|i| i.get(2)?.as_i64())); }
    // O zero também conta: o Abiotic Factor tem missões com ele, e pular um deslocaria todos os outros.
    fs.extend(a.missoes.iter().filter_map(|q| q.f));
    fs.extend(a.sem_lugar.iter().filter_map(|x| x.get(2)?.as_i64()));
    if a.todas { fs.extend(1..=a.chaves.len() as i64); }
    let ordem = fs.into_iter().enumerate().map(|(i, f)| (f, i)).collect();
    let jogo = perfil.jogo.clone();
    if perfil.adapta {
        for (k, c) in a.camadas.iter_mut().enumerate() {
            c.b = [0., 0., (c.w / 256.).ceil() - 1., (c.h / 256.).ceil() - 1.];
            c.escala = match jogo.as_str() { "baldursgate3" => 10., "abioticfactor" => 100. / c.passo, _ => 1. / c.passo };
            c.pasta = k.to_string();
        }
        perfil.cam = std::mem::take(&mut a.camadas);
    }
    let outros = perfil.cats.len() - 1;
    // ---- itens
    let itens_crus = std::mem::take(&mut a.itens.0);
    let mut por_nome: Vec<usize> = (0..itens_crus.len()).collect();
    if perfil.adapta { por_nome.sort_by(|&x, &y| natural(&itens_crus[x].1.n, &itens_crus[y].1.n)); }
    let mut posto = vec![0usize; itens_crus.len()];
    for (p, k) in por_nome.into_iter().enumerate() { posto[k] = p; }
    let mut itens: Vec<Item> = itens_crus.into_iter().enumerate().map(|(k, (chave, i))| {
        let texto = |v: &Value| match v { Value::String(s) => Some(s.clone()), Value::Number(n) => Some(n.to_string()), _ => None };
        let mut x = Item { b: norm(&i.n), g: perfil.cat(&i.g).unwrap_or(outros), i: texto(&i.i), r: i.r.as_str().unwrap_or("").into(), d: i.d, tipo: i.tp, ef: i.ef, o: posto[k] as f64, ..Item::default() };
        match jogo.as_str() {
            "eldenring" => {
                x.ids = vec![cod(&chave)]; x.o = i.o; x.s = i.s.as_i64().unwrap_or(0); x.e = trios(&i.e); x.c = trios(&i.c); x.chance = i.q.as_f64().unwrap_or(0.);
                x.tipo = tipo_do_er(&chave, x.s).into();
                x.v = i.v.iter().map(|v| Oferta { loja: v[0] as usize, a: v.get(1).copied().unwrap_or(0), b: v.get(2).copied().unwrap_or(0), c: v.get(3).copied().unwrap_or(0), ..Oferta::default() }).collect();
            }
            "baldursgate3" => {
                x.ids = [chave.clone(), i.m].into_iter().filter(|x| !x.is_empty()).collect(); x.o -= i.r.as_f64().unwrap_or(0.) * 1e4;
                x.v = i.v.iter().map(|v| Oferta { loja: v[0] as usize, a: v.get(1).copied().unwrap_or(0), ..Oferta::default() }).collect();
            }
            "cyberpunk2077" => { x.ids = i.ids; x.r = junta(&[&i.fab, i.q.as_str().unwrap_or("")], ", "); x.como = i.como; x.preco = i.pr.filter(|p| *p > 0.).map(|p| p as usize); }
            "abioticfactor" => {
                x.ids = vec![chave.to_lowercase()]; x.r = std::mem::replace(&mut x.d, i.fl); x.desmonte = i.ds; x.municao = i.mu; x.cozido = i.cz;
                x.ef = i.a.iter().map(|(n, v)| format!("{n}: {}", v.as_f64().map_or_else(|| v.as_str().unwrap_or("").to_string(), crate::frases::numero))).collect();
            }
            _ => x.ids = vec![chave.clone()],
        }
        x.n = i.n; x.chave = chave;
        x
    }).collect();
    let num: HashMap<String, usize> = itens.iter().enumerate().map(|(k, i)| (i.chave.clone(), k)).collect();
    for (o, k) in &a.objetos { if let Some(&k) = num.get(k) { itens[k].ids.push(o.clone()); } }
    // ---- missões
    let mut missoes: Vec<Missao> = a.missoes.iter().map(|q| Missao { id: q.id.clone(), n: q.n.clone(), c: q.c.clone(), cid: q.cid.clone(), f: q.f.unwrap_or(0), premios: q.premios.iter().filter_map(|(i, c)| Some((*num.get(i)?, *c != 0))).collect(), passos: q.passos.iter().map(|p| p.1.clone()).collect(), resumo: if q.r.is_empty() { q.d.clone() } else { q.r.clone() }, s: q.s.clone(), tipo: 'q', ..Missao::default() }).collect();
    let mut pais: Vec<Option<String>> = a.missoes.iter().map(|q| q.pai.clone()).collect();
    if jogo == "abioticfactor" { diario(&a, &itens, &num, &mut missoes); pais.resize(missoes.len(), None); }
    let do_id: HashMap<String, usize> = missoes.iter().enumerate().map(|(k, q)| (q.id.clone(), k)).collect();
    for (k, p) in pais.iter().enumerate() { if let Some(&p) = p.as_ref().and_then(|p| do_id.get(p)) { missoes[k].pai = Some(p); missoes[p].subs.push(k); } }
    for (k, q) in missoes.iter().enumerate() { for (i, c) in &q.premios { itens[*i].pm.push((k, *c)); } }
    // ---- lojas
    let balcoes: Vec<(String, Balcao)> = if jogo == "abioticfactor" { serde_json::from_value::<EmOrdem<Balcao>>(a.lojas.take()).map(|l| l.0).unwrap_or_default() } else { vec![] };
    let lojas_cruas: Vec<LojaCrua> = serde_json::from_value(a.lojas.take()).unwrap_or_default();
    let mut lojas: Vec<Loja> = if balcoes.is_empty() { lojas_cruas.iter().map(|l| Loja { n: l.n.clone(), l: l.l.clone(), ..Loja::default() }).collect() }
        else { balcoes.iter().map(|(k, b)| Loja { n: a.marcas.iter().find(|m| m.lj == *k && !m.n.is_empty()).map_or(k.clone(), |m| m.n.clone()), aceita: b.a.iter().map(|(i, q)| (i.clone(), *q)).collect(), ..Loja::default() }).collect() };
    for (n, (_, b)) in balcoes.iter().enumerate() { for (i, q, est, dep) in &b.v { if let Some(&k) = num.get(i) { itens[k].v.push(Oferta { loja: n, a: *q, b: *est, c: 0, dep: dep.as_ref().and_then(|d| d.1.clone()).unwrap_or_default() }); } } }
    for (k, i) in itens.iter().enumerate() { for v in &i.v { if let Some(l) = lojas.get_mut(v.loja) { l.v.push((k, v.clone())); } } }
    // ---- pontos
    let chave_de = |f: i64| a.chaves.get((f - 1) as usize).cloned();
    let mut marcas: Vec<Marca> = Vec::with_capacity(a.marcas.len());
    let mut mapas: Vec<String> = vec![];
    for (k, m) in a.marcas.into_iter().enumerate() {
        let mut i: Vec<(usize, u32, Option<i64>)> = m.i.iter().filter_map(|x| Some((*num.get(x.first()?.as_str()?)?, x.get(1).and_then(Value::as_u64).unwrap_or(1) as u32, x.get(2).and_then(Value::as_i64)))).collect();
        // Nos jogos que dão as categorias prontas, elas ficam na ordem do arquivo; os itens, sempre pela categoria.
        let na_ordem = sem_repetir(i.iter().map(|x| itens[x.0].g));
        i.sort_by_key(|x| itens[x.0].g);
        let p = m.p.as_deref().and_then(lugar);
        let folha = p.and_then(|p| perfil.cam.get(p.camada));
        let cats = |g: &[String]| -> Vec<usize> { g.iter().filter_map(|g| perfil.cat(g)).collect() };
        let dos_itens = if perfil.adapta { na_ordem } else { sem_repetir(i.iter().map(|x| itens[x.0].g)) };
        let mut x = Marca { f: m.f.iter().flatten().copied().collect(), p, ic: m.ic, x: m.x, apx: m.apx, ap: m.ap, so: m.so[0].as_i64().map(|s| (s, m.so[1].as_i64().unwrap_or(0) != 0)), ate: m.ate.as_deref().and_then(lugar).map(|l| Lugar { andar: l.alt.map(|a| a as i32), alt: None, ..l }), ..Marca::default() };
        let mut nome = m.n;
        match jogo.as_str() {
            "eldenring" => {
                x.g = dos_itens;
                if i.is_empty() { x.g.push(match m.t.as_str() { "chefe" => perfil.cat(&format!("chefe_{}", if m.c.is_empty() { "campo" } else { &m.c })), "local" => Some(perfil.local(m.ic.unwrap_or(0))), t => perfil.cat(t) }.unwrap_or(outros)); }
                if m.como == "escaravelho" { x.g.extend(perfil.cat("escaravelho")); }
                (x.t, x.l, x.r, x.como, x.q, x.d, x.para) = (m.t, m.l, m.r, m.como, m.q, m.d, m.para);
            }
            "baldursgate3" => {
                x.t = m.g.first().cloned().unwrap_or_default();
                (x.l, x.r) = match folha { Some(c) => (c.n.clone(), m.l), None => (m.l, String::new()) };
                if x.r == x.l { x.r.clear(); }
                (x.como, x.q) = (m.como, m.q);
                if !i.is_empty() {
                    for y in &mut i { if y.2.is_none() { y.2 = x.f.first().copied(); } }
                    if x.f.is_empty() { x.f = sem_repetir(i.iter().filter_map(|y| y.2).filter(|f| *f > 0)); }
                    if x.como == "bau" { x.q = nome.clone(); }
                } else if ["bau", "chefe", "enterrado", "recipiente"].contains(&x.t.as_str()) { x.como.clear(); }
                x.g = sem_repetir(cats(&m.g).into_iter().chain(dos_itens));
                let tranca = if m.g.iter().any(|g| g == "trancado") { match a.fechos.get(&m.key) { Some(l) => format!("{} {}.", idioma::tr("Trancado. Abre com:"), l.iter().flatten().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(idioma::tr(", que fica em "))), None => idioma::tr("Trancado: arrombe ou quebre.").into() } } else { String::new() };
                let perigo = if m.g.iter().any(|g| g == "armadilha") && x.t != "armadilha" { idioma::tr("Tem armadilha.") } else { "" };
                x.d = junta(&[&m.d.replace('\n', " "), &m.nota, &tranca, perigo], " ");
                if let Some(q) = m.mi.as_u64().map(|q| q as usize).filter(|q| *q < missoes.len()) { x.mi = Some(q); missoes[q].p.push(k); }
                x.loja = m.loja;
            }
            "cyberpunk2077" => {
                let mut g = m.g;
                if m.metro && !g.is_empty() { g[0] = "metro".into(); }
                if g.first().is_some_and(|g| g == "achado") { g.remove(0); }
                x.t = g.first().cloned().unwrap_or_default();
                match m.l.split_once(", ") { Some((b, r)) => (x.l, x.r) = (b.into(), r.split(", ").next().unwrap_or("").into()), None => x.r = m.l }
                x.d = junta(&[&m.tp, &m.d], ". ");
                x.g = sem_repetir(dos_itens.into_iter().chain(cats(&g)));
                if !i.is_empty() { x.como = if m.da.is_empty() { "chao" } else { "missao" }.into(); x.q = m.da; }
                if let Some(q) = m.mi.as_u64().map(|q| q as usize).filter(|q| *q < missoes.len()) { x.quest = missoes[q].id.clone(); x.mi = Some(q); if x.t != "objetivo" { missoes[q].p.push(k); } }
            }
            "abioticfactor" => {
                x.t = m.g.first().cloned().unwrap_or("item".into());
                x.l = folha.map_or(String::new(), |c| c.n.clone());
                x.r = if m.l == x.l { String::new() } else { m.l };
                x.d = m.d;
                if !i.is_empty() { x.como = "chao".into(); }
                x.g = sem_repetir(cats(&m.g).into_iter().chain(dos_itens));
                x.so = m.so.as_i64().map(|s| (s, false));
                if !m.lj.is_empty() { x.loja = balcoes.iter().position(|b| b.0 == m.lj); x.t = "loja".into(); }
                let mut liga = |id: &str| { let q = do_id.get(id).copied(); if let Some(q) = q { let p = &mut missoes[q].p; if p.len() < 80 { p.push(k); } } q };
                let mut dq = None;
                let missao = m.mi.as_str().unwrap_or("");
                if !missao.is_empty() { dq = dq.or(liga(missao)); }
                if !m.cp.is_empty() { let q = liga(&format!("c:{}", m.cp)); dq = dq.or(q); }
                for c in &m.cu { let q = liga(&format!("c:{c}")); dq = dq.or(q); }
                for e in &m.em { let q = liga(&format!("e:{e}")); dq = dq.or(q); if let Some((_, e)) = a.emails.0.iter().find(|x| x.0 == *e) { for c in &e.cu { liga(&format!("c:{c}")); } } }
                for r in &m.rc { let q = liga(&format!("r:{r}")); dq = dq.or(q); }
                if m.g.iter().any(|g| g == "mapa") { for b in &a.mapas { if x.f.contains(&b.k) { let q = liga(&format!("m:{}", b.id)); dq = dq.or(q); } } }
                x.quest = missao.into();
                x.mi = dq.filter(|_| ["missao", "compendio", "mapa"].contains(&x.t.as_str()));
                if [&m.cv, &m.cq, &m.zn, &m.s].iter().any(|x| !x.is_empty()) || [&m.em, &m.rc, &m.pr, &m.bi, &m.vd].iter().any(|x| !x.is_empty()) { x.extra = Some(Box::new(Extra { cv: m.cv, cq: m.cq, zn: m.zn, saque: m.s, em: m.em, rc: m.rc, pr: m.pr, bi: m.bi, vd: m.vd })); }
            }
            _ => {
                x.l = folha.map_or(String::new(), |c| c.n.clone());
                x.q = m.q;
                if i.is_empty() {
                    x.d = m.t; x.t = m.g.first().cloned().unwrap_or_default(); x.g = cats(&m.g);
                    if perfil.pessoas.contains(&x.t) { x.quem = x.f.first().copied(); x.f.clear(); }
                } else {
                    x.t = "item".into(); x.g = dos_itens;
                    x.como = ["chao", "bau", "inimigo"][m.b.min(2)].into();
                    if jogo == "darksouls3" { x.d = ciclo(&i, &itens, folha.map_or("", |c| &c.id)).into(); }
                    x.nota = if x.q.is_empty() { String::new() } else { format!("{} {}", idioma::tr(", perto da fogueira"), x.q) };
                    if !x.d.is_empty() { x.nota = format!("{}. {}", x.nota, x.d); }
                }
            }
        }
        if x.g.is_empty() { x.g.push(outros); }
        if let Some(y) = i.first() { nome = if i.len() > 1 { idioma::tf!("{} e mais {}", itens[y.0].n, i.len() - 1) } else { itens[y.0].n.clone() }; }
        else if x.t == "guia" && !nome.is_empty() { nome = format!("{} {}", idioma::tr("Estátua-guia:"), nome); }
        else if !x.para.is_empty() { nome = format!("Portal: {}", x.para); }
        (x.n, x.i) = (nome, i);
        mapas.push(m.m);
        marcas.push(x);
    }
    if jogo == "eldenring" { for (k, l) in lojas_cruas.into_iter().enumerate() {
        if let Some(p) = l.p.as_deref().and_then(lugar).filter(|_| !lojas[k].v.is_empty()) { marcas.push(Marca { t: "loja".into(), n: l.n, l: l.l, r: l.r, p: Some(Lugar { alt: p.alt.or(Some(0.)), ..p }), g: perfil.cat("loja").into_iter().collect(), loja: Some(k), ..Marca::default() }); }
    } }
    if jogo == "abioticfactor" { for (n, l) in lojas.iter_mut().enumerate() { l.l = sem_repetir(marcas.iter().filter(|m| m.loja == Some(n)).map(|m| m.l.clone())).join(", "); } }
    for (k, m) in marcas.iter_mut().enumerate() {
        for x in &m.i { let l = &mut itens[x.0].m; if l.last() != Some(&k) { l.push(k); } }
        let um = idioma::tr(&perfil.cats[m.g[0]].um);
        if m.n.is_empty() { m.n = um.into(); }
        m.id = match (m.f.first(), m.p) { (Some(f), _) => chave_de(*f).unwrap_or(f.to_string()), (None, Some(p)) => format!("{}{}_{}", m.t, (p.x + 0.5).floor(), (p.y + 0.5).floor()), _ => format!("{}{k}", m.t) };
        m.b = norm(&[m.n.as_str(), um, &m.i.iter().map(|x| itens[x.0].n.as_str()).collect::<Vec<_>>().join(" "), &m.l, &m.r, &m.q, &m.d].join(" "));
    }
    if jogo == "eldenring" { portas(&perfil, &mut marcas, &mapas); }
    let mut rotulos = rotulos(&perfil, &marcas, &mapas);
    rotulos.sort_by(|a, b| b.peso.cmp(&a.peso).then(a.n.cmp(&b.n)));
    let mut amostra: Vec<Option<usize>> = vec![None; perfil.cats.len()];
    for m in &marcas { for x in &m.i { let a = &mut amostra[itens[x.0].g]; if a.is_none_or(|k| itens[x.0].o < itens[k].o) { *a = Some(x.0); } } }
    let mut regioes: Vec<String> = marcas.iter().map(|m| m.r.clone()).filter(|r| !r.is_empty()).collect::<HashSet<_>>().into_iter().collect();
    regioes.sort_by(|a, b| natural(a, b));
    let mut por_folha = vec![vec![]; perfil.cam.len()];
    for (k, m) in marcas.iter().enumerate() { if let Some(p) = m.p { if let Some(l) = por_folha.get_mut(p.camada) { l.push(k); } } }
    let abiotico = (jogo == "abioticfactor").then(|| {
        let mut b = Abiotico { receitas: a.receitas.0, melhorias: a.melhorias, saques: a.saques, bichos: a.bichos.0, emails: a.emails.0, peixes: a.peixes, zonas: a.zonas, nomes: a.tanto_faz.iter().map(|(k, t)| (k.clone(), t.n.clone())).collect(), ..Abiotico::default() };
        for (s, l) in &b.saques { for (i, q, r, c) in l { b.do_saque.entry(i.clone()).or_default().push((s.clone(), *q, *r, *c)); } }
        for l in b.do_saque.values_mut() { l.sort_by(|a, b| a.0.cmp(&b.0)); }
        for (_, r) in &b.receitas { for (i, _) in &r.de { for x in a.tanto_faz.get(i).map_or(std::slice::from_ref(i), |t| &t.l) { let l = b.usos.entry(x.clone()).or_default(); if !l.contains(&r.i) { l.push(r.i.clone()); } } } }
        for (k, m) in marcas.iter().enumerate() { if let Some(e) = m.extra.as_ref().filter(|e| !e.saque.is_empty()) { b.saque_em.entry(e.saque.clone()).or_default().push(k); } }
        b
    });
    let lugares = a.lugares.into_iter().filter_map(|(k, v)| serde_json::from_value(v).ok().map(|v| (k, v))).collect();
    let (viagens, ligados, andar) = ((0..marcas.len()).filter(|&k| marcas[k].t == perfil.viagem && marcas[k].p.is_some()).collect(), (0..perfil.cats.len()).filter(|&k| !perfil.cats[k].off).collect(), perfil.andar_padrao);
    let mut m = Mundo::vazio(perfil, itens, marcas, lojas);
    (m.viagens, m.ligados, m.andar, m.rotulos, m.regioes, m.amostra, m.lugares, m.ordem) = (viagens, ligados, andar, rotulos, regioes, amostra, lugares, ordem);
    (m.chaves, m.lados, m.por_folha, m.abiotico, m.num, m.missoes) = (a.chaves, a.lados, por_folha, abiotico, num, missoes);
    m
}
/// Os anéis reforçados do jogo base estão no chão, mas só aparecem nos ciclos seguintes. Os das expansões aparecem desde o primeiro.
fn ciclo(i: &[(usize, u32, Option<i64>)], itens: &[Item], folha: &str) -> &'static str {
    match i.iter().filter(|x| itens[x.0].chave.starts_with('r')).find_map(|x| itens[x.0].n.rsplit_once('+')?.1.parse::<u8>().ok().filter(|n| *n < 10)) { None => "", Some(3) if folha >= "m45" => "", Some(1) => idioma::tr("Só aparece a partir do NG+."), Some(2) => idioma::tr("Só aparece a partir do NG++."), _ => idioma::tr("Só aparece em ciclos de NG+ mais adiante.") }
}
/// A porta de cada masmorra: o que fica lá dentro aparece no mapa longe dela.
fn portas(perfil: &Perfil, marcas: &mut [Marca], mapas: &[String]) {
    let fundo: Vec<usize> = ["loc_catacumba", "loc_heroi", "loc_caverna", "loc_tunel"].iter().filter_map(|c| perfil.cat(c)).collect();
    let portas: Vec<usize> = (0..mapas.len()).filter(|&k| marcas[k].t == "local" && marcas[k].p.is_some() && fundo.contains(&marcas[k].g[0])).collect();
    for k in 0..mapas.len() {
        let (m, onde) = (&marcas[k], &mapas[k]);
        let Some(p) = m.p.filter(|_| m.t != "local" && ["m30", "m31", "m32", "m40", "m41", "m42", "m43"].iter().any(|x| onde.starts_with(x))) else { continue };
        let porta = portas.iter().copied().find(|&e| mapas[e].get(..9) == onde.get(..9)).or_else(|| portas.iter().copied().find(|&e| marcas[e].n == m.l && marcas[e].p.unwrap().camada == p.camada));
        if let Some(e) = porta.filter(|&e| longe(marcas[e].p.unwrap(), p) > 15.) { marcas[k].entrada = Some(e); }
    }
}
/// Os nomes que aparecem com o mapa afastado: cada lugar no meio dos pontos dele.
fn rotulos(perfil: &Perfil, marcas: &[Marca], mapas: &[String]) -> Vec<Rotulo> {
    let mut por: HashMap<(&str, usize), (Vec<Lugar>, usize)> = HashMap::new();
    let minimo = match perfil.jogo.as_str() { "eldenring" => 0, "baldursgate3" => 5, "abioticfactor" => 20, "cyberpunk2077" => 60,
        // Nos Dark Souls, o nome das fogueiras diz que parte da área é aquela.
        _ => return marcas.iter().filter(|m| m.t == perfil.viagem).filter_map(|m| m.p.map(|p| Rotulo { n: m.n.clone(), x: p.x, y: p.y, camada: p.camada, peso: 1 })).collect() };
    for (k, m) in marcas.iter().enumerate() {
        let Some(p) = m.p else { continue };
        let n = match perfil.jogo.as_str() {
            "eldenring" if m.t == perfil.viagem && mapas.get(k).is_some_and(|x| x.starts_with("m6") || x.starts_with("m12")) => &m.r,
            "eldenring" => continue,
            "cyberpunk2077" if !m.l.is_empty() => &m.l,
            _ => &m.r,
        };
        if !n.is_empty() { por.entry((n, p.camada)).or_default().0.push(p); }
    }
    por.into_iter().filter(|(_, l)| l.0.len() > minimo).map(|((n, camada), (l, _))| { let q = l.len() as f32; Rotulo { n: n.into(), camada, x: l.iter().map(|p| p.x).sum::<f32>() / q, y: l.iter().map(|p| p.y).sum::<f32>() / q, peso: l.len() } }).collect()
}
/// O diário do Abiotic Factor: missões, compêndio, e-mails, receitas, peixes e mapas na mesma lista.
fn diario(a: &Arquivo, itens: &[Item], num: &HashMap<String, usize>, d: &mut Vec<Missao>) {
    let t = idioma::tr;
    for (k, c) in &a.compendio.0 {
        let tag = c.t.iter().find_map(|x| Some(match x.as_str() { "Entity" => "Compêndio: criaturas", "IS" => "Compêndio: espécimes", "People" => "Compêndio: pessoas", "Location" => "Compêndio: lugares", "Theories" => "Compêndio: teorias", _ => return None })).unwrap_or("Compêndio: espécimes");
        d.push(Missao { id: format!("c:{k}"), tipo: 'c', n: c.n.clone(), s: c.s.clone(), c: t(tag).into(), f: c.k, mata: c.m.filter(|m| *m > 0), refe: k.clone(), ..Missao::default() });
    }
    for (k, e) in &a.emails.0 { d.push(Missao { id: format!("e:{k}"), tipo: 'e', n: if e.n.is_empty() { k.clone() } else { e.n.clone() }, s: e.de.clone(), c: t("E-mails").into(), f: e.k, refe: k.clone(), ..Missao::default() }); }
    for (k, r) in &a.receitas.0 {
        let Some(&i) = num.get(&r.i) else { continue };
        let c = match r.c.as_str() { "sopa" => "Receitas: sopas", "bebida" => "Receitas: bebidas", "quimica" => "Receitas: química", "Food" => "Receitas: comida", "Weapon" => "Receitas: armas", "Gear" => "Receitas: equipamento", "Defense" => "Receitas: defesa", "Tools" => "Receitas: ferramentas", "Health" => "Receitas: saúde", "Resource" => "Receitas: materiais", "Farming" => "Receitas: plantio", "Travel" => "Receitas: transporte", "Electricity" => "Receitas: energia", _ => "Receitas: construção" };
        d.push(Missao { id: format!("r:{k}"), tipo: 'r', n: if r.q > 1 { format!("{} ×{}", itens[i].n, r.q) } else { itens[i].n.clone() }, c: t(c).into(), f: r.k, refe: k.clone(), img: Some(i), ..Missao::default() });
    }
    for (n, p) in a.peixes.iter().enumerate() {
        let Some(&i) = num.get(&p.i) else { continue };
        d.push(Missao { id: format!("f:{}", p.id), tipo: 'f', n: format!("{}{}", itens[i].n, if p.raro { t(" (raro)") } else { "" }), s: p.z.iter().take(2).filter_map(|z| a.zonas.get(&z.0).cloned()).collect::<Vec<_>>().join(", "), c: t("Peixes").into(), f: p.k, refe: n.to_string(), img: Some(i), ..Missao::default() });
    }
    for m in &a.mapas { d.push(Missao { id: format!("m:{}", m.id), tipo: 'm', n: m.n.clone(), c: t("Mapas de bolso").into(), f: m.k, refe: m.id.clone(), ..Missao::default() }); }
}
fn tipo_do_er(chave: &str, s: i64) -> &'static str {
    let t = match (&chave[..1], s) {
        ("3", 0) => "Cabeça", ("3", 1) => "Peito", ("3", 2) => "Braços", ("3", 3) => "Pernas",
        ("2", 1) => "Adaga", ("2", 3) => "Espada reta", ("2", 5) => "Espada grande", ("2", 7) => "Espada colossal", ("2", 9) => "Espada curva", ("2", 11) => "Espada curva grande", ("2", 13) => "Katana", ("2", 14) => "Lâminas-gêmeas", ("2", 15) => "Espada de estocada", ("2", 16) => "Espada de estocada pesada",
        ("2", 17) => "Machado", ("2", 19) => "Machado grande", ("2", 21) => "Martelo", ("2", 23) => "Martelo grande", ("2", 24) => "Mangual", ("2", 25) => "Lança", ("2", 28) => "Lança grande", ("2", 29) => "Alabarda", ("2", 31) => "Foice", ("2", 35) => "Punho", ("2", 37) => "Garra", ("2", 39) => "Chicote", ("2", 41) => "Arma colossal",
        ("2", 50) => "Arco leve", ("2", 51) => "Arco", ("2", 53) => "Arco grande", ("2", 55) => "Besta", ("2", 56) => "Balista", ("2", 57) => "Cajado", ("2", 61) => "Selo sagrado", ("2", 65) => "Escudo pequeno", ("2", 67) => "Escudo médio", ("2", 69) => "Escudo grande", ("2", 81) => "Flecha", ("2", 83) => "Flecha grande", ("2", 85) => "Seta", ("2", 86) => "Seta de balista", ("2", 87) => "Tocha",
        ("2", 88) => "Artes marciais", ("2", 89) => "Frasco de perfume", ("2", 90) => "Escudo de estocada", ("2", 91) => "Lâmina de arremesso", ("2", 92) => "Espada de mão invertida", ("2", 93) => "Espada grande leve", ("2", 94) => "Katana grande", ("2", 95) => "Garra de fera", _ => return "",
    };
    idioma::tr(t)
}

#[cfg(test)]
mod testes {
    use serde_json::Value;
    /// Abre os mapas de verdade: `BITTRAKER_DADOS` é a pasta `dados` de um Bittraker já usado.
    #[test]
    #[ignore = "precisa dos dados extraídos dos jogos"]
    fn todos_os_jogos() {
        let dados = std::path::PathBuf::from(std::env::var("BITTRAKER_DADOS").unwrap());
        for jogo in ["eldenring", "baldursgate3", "abioticfactor", "cyberpunk2077", "darksouls3", "darksouls2", "darksouls1"] {
            let t = std::time::Instant::now();
            let Some(mut m) = super::abrir(&dados.join(jogo), jogo) else { panic!("{jogo} não abriu") };
            let leu = t.elapsed();
            let regras: Value = serde_json::from_slice(&std::fs::read(format!("../jogos/{jogo}/jogo.json")).unwrap()).unwrap();
            let passos: Vec<&Value> = regras["fases"].as_array().unwrap().iter().flat_map(|f| f["passos"].as_array().unwrap()).collect();
            let sem: Vec<_> = passos.iter().filter(|p| p["alvo"].is_string() && m.alvo(p).is_none()).map(|p| p["alvo"].to_string()).collect();
            let com = passos.iter().filter(|p| m.alvo(p).is_some()).count();
            m.contas();
            println!("{jogo}: {:?}, {} pontos, {} itens, {} missões, {} folhas, {} rótulos, {} regiões, passos com lugar {com}/{}, sem alvo {sem:?}", leu, m.marcas.len(), m.itens.len(), m.missoes.len(), m.perfil.cam.len(), m.rotulos.len(), m.regioes.len(), passos.len());
        }
    }
}
