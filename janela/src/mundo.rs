//! O mapa de um jogo: os pontos de `mundo.json`, o que já foi feito e o que os filtros deixam passar.
//! Posições em pontos do mapa, com o y para baixo.
use crate::extras::Abiotico;
use crate::perfil::{MEU, Perfil};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

/// Um item à venda. O sentido de `a`, `b` e `c` muda por jogo: preço, moeda e estoque; o ato; ou a troca e quantos por dia.
#[derive(Clone, Default)]
pub struct Oferta { pub loja: usize, pub a: i64, pub b: i64, pub c: i64, /** O que precisa acontecer antes. */ pub dep: String }
#[derive(Default)]
pub struct Item {
    pub chave: String, pub n: String, pub g: usize, /** Nome da figura. */ pub i: Option<String>, pub r: String, pub d: String, pub tipo: String, pub ef: Vec<String>, pub o: f64, /** Como o save chama este item. */ pub ids: Vec<String>, pub s: i64, pub v: Vec<Oferta>, /** Pontos onde ele está. */ pub m: Vec<usize>,
    /** Onde cai de inimigos e onde se colhe. */ pub e: Vec<(f32, f32, usize)>, pub c: Vec<(f32, f32, usize)>, pub chance: f64, pub como: String, pub preco: Option<usize>, pub desmonte: String, pub municao: String, pub cozido: String, /** Missões que o dão, e se é garantido. */ pub pm: Vec<(usize, bool)>, pub b: String,
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Alvo { Ponto(usize), Item(usize) }
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Lugar { pub x: f32, pub y: f32, pub camada: usize, pub alt: Option<f32>, pub andar: Option<i32> }
/// O que só o Abiotic Factor tem num ponto.
#[derive(Default)]
pub struct Extra { pub cv: String, /** Conquista que se faz aqui. */ pub cq: String, pub zn: String, pub saque: String, pub em: Vec<String>, pub rc: Vec<String>, pub pr: Vec<String>, pub bi: Vec<String>, pub vd: Vec<String> }
#[derive(Default)]
pub struct Marca {
    pub t: String, pub f: Vec<i64>, pub n: String, pub l: String, pub r: String, pub p: Option<Lugar>, /** Categorias, a principal primeiro. */ pub g: Vec<usize>, /** Item, quantos e o sinal de que foi pego. */ pub i: Vec<(usize, u32, Option<i64>)>,
    pub como: String, pub q: String, pub d: String, pub nota: String, pub ic: Option<i64>, pub x: Option<f32>, pub para: String, /** Só existe com este sinal assim. */ pub so: Option<(i64, bool)>, /** Só aparece depois deste sinal. */ pub ap: Option<i64>, pub apx: bool, /** A porta da masmorra em que está. */ pub entrada: Option<usize>, /** Aonde o portal leva. */ pub ate: Option<Lugar>, pub loja: Option<usize>, /** Missão ligada. */ pub mi: Option<usize>, pub quest: String, /** O sinal de quem é gente. */ pub quem: Option<i64>, pub extra: Option<Box<Extra>>, pub id: String, pub b: String,
}
#[derive(Default)]
pub struct Loja { pub n: String, pub l: String, pub v: Vec<(usize, Oferta)>, pub aceita: Vec<(String, i64)> }
/// Uma missão, ou uma entrada do diário do Abiotic Factor: `tipo` diz de quê.
#[derive(Default)]
pub struct Missao { pub id: String, pub n: String, pub c: String, pub cid: String, pub f: i64, pub premios: Vec<(usize, bool)>, pub passos: Vec<String>, pub resumo: String, pub s: String, pub tipo: char, pub pai: Option<usize>, pub subs: Vec<usize>, pub p: Vec<usize>, /** Quantos é preciso derrotar. */ pub mata: Option<i64>, pub refe: String, pub img: Option<usize> }
pub struct Rotulo { pub n: String, pub x: f32, pub y: f32, pub camada: usize, pub peso: usize }
/// Onde o personagem está.
#[derive(Clone, PartialEq)]
pub struct Eu { pub x: f32, pub y: f32, pub camada: usize, pub alt: f32, pub andar: Option<i32>, pub ang: f32, pub vivo: bool }
#[derive(Default)]
pub struct Contas { pub cats: Vec<(usize, usize)>, pub feitos: usize, pub total: usize }
/// Pontos desenhados juntos num lugar.
#[derive(Clone)]
pub struct Monte { pub ms: Vec<usize>, pub x: f32, pub y: f32 }

pub struct Mundo {
    pub perfil: Perfil, pub itens: Vec<Item>, pub marcas: Vec<Marca>, pub lojas: Vec<Loja>, pub missoes: Vec<Missao>, pub rotulos: Vec<Rotulo>, pub regioes: Vec<String>, /** O item que representa cada categoria. */ pub amostra: Vec<Option<usize>>, pub abiotico: Option<Abiotico>, pub num: HashMap<String, usize>, pub chaves: Vec<String>, pub lados: Value,
    pub lugares: HashMap<String, [f32; 4]>, pub ordem: HashMap<i64, usize>, pub fixas: usize, pub viagens: Vec<usize>, /** Os pontos de cada folha. */ pub por_folha: Vec<Vec<usize>>, /** Azulejos que cada andar de cada folha tem, no nível mais fino. */ pub andares: Vec<BTreeMap<i32, Vec<[i32; 2]>>>, tem: HashMap<(usize, i32, i32), HashSet<(i32, i32)>>,
    bits: Vec<u8>, tenho: HashSet<String>, manual: HashSet<String>, /** Passos da rota já feitos: valem pelas missões de mesmo nome. */ pub cumpridas: HashSet<String>, pub eu: Option<Eu>,
    pub ligados: HashSet<usize>, pub faltam: bool, pub nao_tenho: bool, pub agrupa: bool, pub fechados: HashSet<String>, pub camada: usize, /** O andar à vista; nenhum mostra todos. */ pub andar: Option<i32>, pub regiao: String,
    vis: Option<Vec<usize>>, montes: Option<(i32, Vec<Monte>)>, contas: Option<Contas>,
}

/// Sem acento e em minúsculas, para a busca.
pub fn norm(t: &str) -> String {
    t.chars().flat_map(char::to_lowercase).filter(|c| !('\u{300}'..='\u{36f}').contains(c)).map(|c| match c { 'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a', 'é' | 'è' | 'ê' | 'ë' => 'e', 'í' | 'ì' | 'î' | 'ï' => 'i', 'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o', 'ú' | 'ù' | 'û' | 'ü' => 'u', 'ç' => 'c', 'ñ' => 'n', c => c }).collect()
}
pub fn longe(a: Lugar, b: Lugar) -> f32 { (a.x - b.x).hypot(a.y - b.y) }

impl Mundo {
    pub fn abrir(pasta: &Path, jogo: &str) -> Option<Mundo> { crate::ler::abrir(pasta, jogo) }
    /// O que todo mapa tem ao abrir, antes dos detalhes.
    pub fn vazio(perfil: Perfil, itens: Vec<Item>, marcas: Vec<Marca>, lojas: Vec<Loja>) -> Mundo {
        Mundo { fixas: marcas.len(), fechados: ["Consumo".to_string()].into(), perfil, itens, marcas, lojas, missoes: vec![], rotulos: vec![], regioes: vec![], amostra: vec![], abiotico: None, num: HashMap::new(), chaves: vec![], lados: Value::Null, lugares: HashMap::new(), ordem: HashMap::new(), viagens: vec![], por_folha: vec![], andares: vec![], tem: HashMap::new(),
            bits: vec![], tenho: HashSet::new(), manual: HashSet::new(), cumpridas: HashSet::new(), eu: None, ligados: HashSet::new(), faltam: true, nao_tenho: false, agrupa: false, camada: 0, andar: None, regiao: String::new(), vis: None, montes: None, contas: None }
    }
    /// Se o andar tem desenho neste azulejo. Só tem onde há construção.
    pub fn tem_andar(&mut self, z: i32, x: i32, y: i32, andar: i32) -> bool {
        let c = self.camada;
        let Some(l) = self.andares.get(c).and_then(|a| a.get(&andar)) else { return false };
        self.tem.entry((c, andar, z)).or_insert_with(|| l.iter().map(|p| (p[0] >> z, p[1] >> z)).collect()).contains(&(x, y))
    }
    /// Os andares da folha à vista, de baixo para cima.
    pub fn andares_daqui(&self) -> Vec<i32> { self.andares.get(self.camada).map_or(vec![], |a| a.keys().copied().collect()) }
    // ---- progresso
    pub fn aplica(&mut self, d: &Value) {
        let l = |k: &str| d[k].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect();
        self.bits = d["flags"].as_str().unwrap_or("").as_bytes().to_vec();
        self.tenho = l("itens"); self.manual = l("manual");
        self.muda();
    }
    /// Qual das duas versões dos lugares que mudam vale agora.
    pub fn versao(&self) -> Option<bool> { self.marcas.iter().find(|m| m.so.is_some() && self.existe(m)).and_then(|m| m.so).map(|s| s.1) }
    pub fn auto(&self, f: i64) -> bool { self.ordem.get(&f).is_some_and(|&i| self.bits.get(i) == Some(&b'1')) }
    /// Como um sinal se chama quando é a pessoa que marca.
    fn chave_mao(&self, f: i64) -> String { self.chaves.get((f - 1).max(0) as usize).cloned().unwrap_or_else(|| f.to_string()) }
    pub fn flag(&self, f: Option<i64>) -> bool { f.is_some_and(|f| f > 0 && (self.auto(f) || (!self.manual.is_empty() && self.manual.contains(&self.chave_mao(f))))) }
    /// Leyndell tem duas versões, antes e depois de queimar: só vale a que existe agora.
    pub fn existe(&self, m: &Marca) -> bool { m.so.is_none_or(|s| self.auto(s.0) == s.1) && m.ap.is_none_or(|f| self.auto(f)) }
    pub fn feita(&self, k: usize) -> bool { let m = &self.marcas[k]; if !m.i.is_empty() { m.i.iter().all(|i| self.flag(i.2)) } else if !m.f.is_empty() { m.f.iter().all(|f| self.flag(Some(*f))) } else { self.manual.contains(&m.id) } }
    pub fn conta(&self, k: usize) -> bool { let m = &self.marcas[k]; !m.i.is_empty() || !m.f.is_empty() }
    pub fn tem(&self, item: usize) -> bool { self.itens[item].ids.iter().any(|i| self.tenho.contains(i)) }
    pub fn pego(&self, item: usize) -> bool { self.tem(item) || self.itens[item].m.iter().any(|&k| self.marcas[k].i.iter().any(|x| x.0 == item && self.flag(x.2))) }
    pub fn missao_feita(&self, k: usize) -> bool { let q = &self.missoes[k]; self.flag(Some(q.f)) || self.perfil.jogo == "abioticfactor" && q.tipo == 'q' && self.cumpridas.contains(&q.id) }
    /// As missões que se mostram, na ordem das abas. O Baldur's Gate guarda algumas que não são para a pessoa ver.
    pub fn missoes_visiveis(&self) -> Vec<usize> {
        let todas = 0..self.missoes.len();
        if self.perfil.inteiro { return todas.collect(); }
        let mut l: Vec<usize> = todas.filter(|&k| { let q = &self.missoes[k]; !q.id.starts_with("HIDDEN") && !q.id.contains('|') && !q.n.contains('|') && (!q.id.starts_with("ORI_Avatar_") || self.missao_feita(k)) }).collect();
        l.sort_by_key(|&k| match self.missoes[k].cid.as_str() { "MainQuest" => 0, "Companions" => 1, _ => 2 });
        l
    }
    /// O que marcar à mão para este ponto; vazio quando o save já diz tudo ou não há o que marcar.
    pub fn a_mao(&self, k: usize) -> Vec<String> {
        let m = &self.marcas[k];
        if m.loja.is_some() || m.t == MEU { return vec![]; }
        if m.f.is_empty() { return vec![m.id.clone()]; }
        m.f.iter().filter(|f| !self.auto(**f)).map(|f| self.chave_mao(*f)).collect()
    }
    /// O que mostrar no mapa para um passo da rota ou item de coleção.
    pub fn alvo(&self, p: &Value) -> Option<Alvo> {
        if p["onde_mapa"] == false { return None; }
        let item = |k: &str| self.num.get(k).copied();
        if let Some(a) = p["alvo"].as_str() { return self.destino(a, p).map(Alvo::Ponto); }
        if let Some(t) = p["onde_mapa"][0].as_str() {
            let (x, y) = (p["onde_mapa"][1].as_f64()? as f32, p["onde_mapa"][2].as_f64()? as f32);
            let achou = self.perfil.cam.iter().position(|c| c.tex == t).and_then(|c| self.por_folha[c].iter().copied().find(|&k| self.marcas[k].p.is_some_and(|q| (q.x - x).hypot(q.y - y) < 3.)));
            if achou.is_some() { return achou.map(Alvo::Ponto); }
        }
        if let Some(k) = p["chave_mapa"].as_str() { return item(k).map(Alvo::Item); }
        let sinal = |v: &Value| self.chaves.iter().position(|c| Some(c.as_str()) == v.as_str()).map(|k| k as i64 + 1);
        if p["sinal"].is_string() && self.perfil.jogo == "baldursgate3" { let f = sinal(&p["sinal"])?; return self.marcas.iter().position(|m| m.f.contains(&f)).map(Alvo::Ponto); }
        for c in p["auto_mapa"].as_array().into_iter().flatten() {
            if self.perfil.jogo == "baldursgate3" { if let Some(k) = sinal(&c["sinal"]).and_then(|f| self.marcas.iter().position(|m| m.p.is_some() && m.f.contains(&f))) { return Some(Alvo::Ponto(k)); } }
            if let Some(f) = c["flag"].as_i64() { if let Some(k) = self.marcas.iter().position(|m| m.f.contains(&f)) { return Some(Alvo::Ponto(k)); } }
            if let (Some(t), Some(n)) = (c["item"][0].as_str(), c["item"][1].as_i64()) { if let Some(k) = item(&format!("{}:{n}", match t { "w" => 2, "p" => 3, "t" => 4, "c" => 5, _ => 1 })) { return Some(Alvo::Item(k)); } }
        }
        let f = p["ponto"].as_i64()?;
        self.marcas.iter().position(|m| m.p.is_some() && m.f.contains(&f)).map(Alvo::Ponto)
    }
    /// Destino de um passo, escrito como `q:` missão, `g:` categoria, `i:` item e assim por diante. Entre vários, o mais perto que falta.
    fn destino(&self, a: &str, p: &Value) -> Option<usize> {
        let (a, folha) = a.split_once('@').map_or((a, None), |(a, c)| (a, Some(c)));
        let (t, k) = (a.get(..1)?, a.get(2..)?);
        let (cat, item, eu) = (self.perfil.cat(k), self.num.get(k).copied(), self.eu.as_ref());
        let tem_item = |m: &Marca| item.is_some_and(|i| m.i.iter().any(|x| x.0 == i));
        let tem_cat = |m: &Marca| cat.is_some_and(|c| m.g.contains(&c));
        let id = |m: &Marca| self.perfil.cam[m.p.unwrap().camada].id.as_str();
        let todos = (0..self.fixas).filter(|&n| self.marcas[n].p.is_some());
        let l: Vec<usize> = match self.perfil.jogo.as_str() {
            "abioticfactor" => {
                let daqui = eu.filter(|e| t == "p" && self.perfil.cam[e.camada].id == k);
                let mut l = vec![];
                if let Some(e) = daqui {
                    let cq = p["auto_mapa"].as_array().into_iter().flatten().find_map(|c| c["ach"].as_str());
                    l = self.por_folha[e.camada].iter().copied().filter(|&n| cq.is_some_and(|c| self.marcas[n].extra.as_ref().is_some_and(|x| x.cq == c))).collect();
                    if l.is_empty() { l = self.por_folha[e.camada].iter().copied().filter(|&n| self.marcas[n].ate.is_some_and(|v| v.camada != e.camada)).collect(); }
                }
                if daqui.is_some() { l } else { todos.filter(|&n| { let m = &self.marcas[n]; let x = m.extra.as_deref(); folha.is_none_or(|c| id(m) == c) && match t { "q" => m.quest == k, "x" => x.is_some_and(|x| x.cq == k), "n" => x.is_some_and(|x| x.cv == k), "b" => x.is_some_and(|x| x.bi.iter().any(|b| b == k)), "g" => tem_cat(m), "s" => m.n == k, "p" => m.ate.is_some_and(|v| self.perfil.cam.get(v.camada).is_some_and(|c| c.id == k)) && id(m) != k, _ => false } }).collect() }
            }
            "cyberpunk2077" => todos.filter(|&n| { let m = &self.marcas[n]; match t { "q" => m.quest == k && m.t != "objetivo", "g" => tem_cat(m), "i" => tem_item(m), "t" => ["servico", "ncpd", "organizado", "denuncia", "prova"].contains(&m.t.as_str()) && m.f.iter().any(|f| self.chave_mao(*f).contains(k)), _ => false } }).collect(),
            _ => { let f = k.parse::<i64>().ok(); let l: Vec<usize> = todos.filter(|&n| { let m = &self.marcas[n]; match t { "f" => f.is_some() && m.quem.or(m.f.first().copied()) == f, "i" => tem_item(m), _ => !m.i.is_empty() && tem_cat(m) } }).collect(); return l.iter().copied().find(|&n| !self.feita(n)).or(l.first().copied()); }
        };
        let perto = |n: usize| eu.map_or(0., |e| { let q = self.marcas[n].p.unwrap(); if q.camada == e.camada { (q.x - e.x).hypot(q.y - e.y) } else { 1e9 } });
        l.into_iter().min_by(|&a, &b| self.feita(a).cmp(&self.feita(b)).then(perto(a).total_cmp(&perto(b))))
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
            let p: Vec<Option<f32>> = n["p"].as_array().into_iter().flatten().map(|x| x.as_f64().map(|x| x as f32)).collect();
            let t = |k: &str| n[k].as_str().unwrap_or("").to_string();
            self.marcas.push(Marca { t: MEU.into(), n: t("n"), d: t("d"), id: t("id"), p: crate::ler::lugar(&p), g: vec![meu], b: norm(&(t("n") + " " + &t("d"))), ..Marca::default() });
        }
        self.muda();
    }
    pub fn notas(&self) -> Value { self.marcas[self.fixas..].iter().map(|m| { let p = m.p.unwrap(); json!({ "id": m.id, "n": m.n, "d": m.d, "p": [p.x, p.y, p.camada] }) }).collect() }
    // ---- filtros
    /// Algo que muda o que aparece mudou.
    pub fn muda(&mut self) { self.vis = None; self.montes = None; self.contas = None; }
    pub fn passa(&self, k: usize) -> bool {
        let m = &self.marcas[k];
        m.p.is_some_and(|p| p.camada == self.camada && (self.andar.is_none() || p.andar.is_none() || p.andar == self.andar)) && m.g.iter().any(|g| self.ligados.contains(g)) && (self.regiao.is_empty() || m.r == self.regiao) && self.existe(m) && (!self.faltam || !self.feita(k)) && (!self.nao_tenho || m.i.is_empty() || m.i.iter().any(|i| !self.tem(i.0)))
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
                if self.perfil.adapta { for &g in &m.g { if !self.perfil.de_caixa(g) { soma(g, self.feita(k)); } } } else if m.i.is_empty() { soma(m.g[0], self.feita(k)); }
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
    pub fn camada_de(&self, k: usize) -> usize { self.marcas[k].p.map_or(self.camada, |p| p.camada) }
    pub fn distancia(&self, a: usize, b: usize) -> f32 { match (self.marcas[a].p, self.marcas[b].p) { (Some(a), Some(b)) => longe(a, b), _ => 0. } }
    /// O que bate com todas as palavras: itens, e lugares, chefes e pessoas.
    pub fn busca(&self, q: &str) -> (Vec<usize>, Vec<usize>) {
        let q = norm(q); let q: Vec<&str> = q.split_whitespace().collect();
        let bate = |b: &str| q.iter().all(|x| b.contains(x));
        ((0..self.itens.len()).filter(|&k| bate(&self.itens[k].b)).take(24).collect(), (0..self.marcas.len()).filter(|&k| { let m = &self.marcas[k]; m.p.is_some() && m.i.is_empty() && bate(&m.b) && self.existe(m) }).take(24).collect())
    }
    /// Categorias que batem com a busca: pelo nome, pelo grupo ou por um ponto delas nesta folha. A mesma regra do menu dentro do jogo.
    pub fn busca_cats(&mut self, q: &str) -> Vec<(usize, String)> {
        let q = norm(q); let q: Vec<&str> = q.split_whitespace().collect();
        if q.is_empty() { return vec![]; }
        self.contas();
        let c = self.contas.as_ref().unwrap();
        let mut por: HashMap<usize, BTreeSet<&str>> = HashMap::new();
        for m in &self.marcas {
            if m.p.is_none_or(|p| p.camada != self.camada) || !self.existe(m) || (!self.regiao.is_empty() && m.r != self.regiao) { continue }
            if m.i.is_empty() { for g in &m.g { por.entry(*g).or_default().insert(&m.n); } }
            for i in &m.i { let x = &self.itens[i.0]; por.entry(x.g).or_default().insert(&x.n); }
        }
        let tem = |b: &str| q.iter().all(|x| b.contains(x));
        let mut l: Vec<(u8, usize, String)> = vec![];
        for g in &self.perfil.grupos { for k in g.tem.clone().filter(|&k| c.cats[k].1 > 0) {
            let a = norm(idioma::tr(&self.perfil.cats[k].n));
            let b = format!("{a} {}", norm(idioma::tr(&g.n)));
            if tem(&a) { l.push((0, k, String::new())); continue }
            if tem(&b) { l.push((1, k, idioma::tr(&g.n).into())); continue }
            let mut ps: Vec<(usize, &str)> = por.get(&k).into_iter().flatten().filter_map(|x| { let n = norm(x); q.iter().all(|y| n.contains(y) || b.contains(y)).then(|| (if tem(&n) { 0 } else { 20000 } + if n.starts_with(q[0]) { 0 } else { 10000 } + n.len(), *x)) }).collect();
            ps.sort();
            if let Some(p) = ps.first() { l.push((2, k, if ps.len() > 1 { format!("{} (+{})", p.1, ps.len() - 1) } else { p.1.into() })); }
        } }
        l.sort_by_key(|x| x.0);
        l.into_iter().map(|x| (x.1, x.2)).collect()
    }
    /// O que falta mais perto de quem está jogando, dentro das categorias ligadas: ponto e distância no mapa.
    pub fn perto(&self) -> Vec<(usize, f32, f32)> {
        let Some(e) = self.eu.as_ref().filter(|e| e.vivo && e.camada == self.camada) else { return vec![] };
        let mut l: Vec<_> = (0..self.marcas.len()).filter(|&k| self.marcas[k].t != MEU && self.passa(k) && !self.feita(k)).map(|k| { let p = self.marcas[k].p.unwrap(); (k, p.x - e.x, p.y - e.y) }).collect();
        l.sort_by(|a, b| a.1.hypot(a.2).total_cmp(&b.1.hypot(b.2)));
        l.truncate(4);
        l
    }
    /// Do lugar que o jogo informa para o mapa.
    pub fn onde(&self, o: &Value, vivo: bool) -> Option<Eu> {
        let n = |v: &Value, k: usize| v[k].as_f64().unwrap_or(0.);
        let (m, p) = (&o[0], &o[1]);
        if self.perfil.adapta { return self.onde_na_folha(m, p, vivo); }
        let b = |k: usize| n(m, k) as i64;
        let (px, py, pz, ang) = (n(p, 0) as f32, n(p, 1) as f32, n(p, 2) as f32, n(p, 3) as f32);
        if b(0) == 60 || b(0) == 61 {
            let q = 2f32.powi((b(3) & 15).min(2) as i32);
            let t = |i: i64| (i as f32 * q + (q - 1.) / 2.) * 256.;
            return Some(Eu { x: t(b(1)) + px - 7040., y: 16512. - t(b(2)) - pz, camada: if b(0) == 61 { 2 } else { 0 }, alt: py, andar: None, ang, vivo });
        }
        let l = self.lugares.get(&format!("{}_{}_{}", b(0), b(1), b(2))).or_else(|| self.lugares.get(&format!("{}_{}_0", b(0), b(1))))?;
        Some(Eu { x: l[0] + px, y: l[1] - pz, camada: l[2] as usize, alt: py + l[3], andar: None, ang, vivo })
    }
    /// Nos jogos com folhas, a posição do jogo cai na folha que a contém.
    fn onde_na_folha(&self, m: &Value, p: &Value, vivo: bool) -> Option<Eu> {
        let n = |k: usize| p[k].as_f64().unwrap_or(0.) as f32;
        let ang = n(3);
        let em = |x: f32, y: f32, camada: usize, alt: f32, andar: Option<i32>| Some(Eu { x, y, camada, alt, andar, ang, vivo });
        // Folhas se sobrepõem: vale a que tem o ponto conhecido mais perto, contando a altura.
        let mais_perto = |x: f32, y: f32, c: usize, alt: f32, metro: f32, peso: f32| self.por_folha[c].iter().filter_map(|&k| { let q = self.marcas[k].p?; Some((q.x - x).hypot(q.y - y) * metro + (q.alt? - alt).abs() * peso) }).fold(1e9f32, f32::min);
        match self.perfil.jogo.as_str() {
            "baldursgate3" => {
                let l = self.perfil.cam.iter().enumerate().filter_map(|(k, c)| { let (x, y) = ((n(0) - c.x) * 10., (c.z - n(2)) * 10.); (Some(c.nivel.as_str()) == m.as_str() && x >= 0. && y >= 0. && x <= c.w && y <= c.h).then(|| (mais_perto(x, y, k, n(1), 0.1, 3.), x, y, k)) });
                let (_, x, y, k) = l.min_by(|a, b| a.0.total_cmp(&b.0))?;
                em(x, y, k, n(1), None)
            }
            "abioticfactor" => {
                let z = n(2) / 100.;
                let l = self.perfil.cam.iter().enumerate().filter_map(|(k, c)| { let (x, y) = ((n(0) - c.x) / c.passo, (n(1) - c.z) / c.passo); (x >= 0. && y >= 0. && x <= c.w && y <= c.h).then(|| (mais_perto(x, y, k, z, c.passo / 100., 2.), x, y, k)) });
                let (_, x, y, k) = l.min_by(|a, b| a.0.total_cmp(&b.0))?;
                let andares = self.perfil.cam[k].andares.as_array().cloned().unwrap_or_default();
                let par = |a: &Value| (a[0].as_i64().unwrap_or(0) as i32, a[1].as_f64().unwrap_or(0.) as f32);
                let andar = andares.iter().map(par).filter(|a| n(2) >= a.1 - 60.).last().or(andares.first().map(par)).map_or(0, |a| a.0);
                em(x, y, k, z, Some(andar))
            }
            "cyberpunk2077" => { let c = self.perfil.cam.first()?; em((n(0) - c.x) / c.passo, (-n(1) - c.z) / c.passo, 0, n(2), Some(0)) }
            _ => {
                let id = format!("m{}_{:02}", m[0].as_i64()?, m[1].as_i64()?);
                let k = self.perfil.cam.iter().position(|c| c.id == id)?;
                let c = &self.perfil.cam[k];
                let (x, y) = ((n(0) - c.x) / c.passo, (-n(2) - c.z) / c.passo);
                let andar = c.chao.as_ref().map_or(0, |d| {
                    let (px, py) = (x * c.passo / d.l, y * c.passo / d.l);
                    d.v.chunks_exact(3).map(|v| ((((v[0] % d.w) as f32 + 0.5 - px).hypot((v[0] / d.w) as f32 + 0.5 - py)) * d.l + (v[2] as f32 - n(1)).abs() * 2., v[1] as i32)).min_by(|a, b| a.0.total_cmp(&b.0)).map_or(0, |a| a.1)
                });
                em(x, y, k, n(1), Some(andar))
            }
        }
    }
    // ---- o que a pessoa deixou escolhido
    pub fn escolhas(&self) -> Value {
        json!({ "ligados": self.ligados.iter().map(|&k| &self.perfil.cats[k].id).collect::<BTreeSet<_>>(), "faltam": self.faltam, "naoTenho": self.nao_tenho, "agrupa": self.agrupa, "fechados": self.fechados.iter().collect::<BTreeSet<_>>(), "camada": self.camada, "andar": self.andar })
    }
    pub fn lembra(&mut self, v: &Value) {
        let Some(l) = v["ligados"].as_array() else { return };
        self.ligados = l.iter().filter_map(|x| self.perfil.cat(x.as_str()?)).collect();
        self.fechados = v["fechados"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect();
        self.faltam = v["faltam"] == true; self.nao_tenho = v["naoTenho"] == true; self.agrupa = v["agrupa"] == true;
        self.camada = (v["camada"].as_u64().unwrap_or(0) as usize).min(self.perfil.cam.len() - 1);
        self.andar = v["andar"].as_i64().map(|a| a as i32).or(if v["andar"].is_null() && v.get("andar").is_some() { None } else { self.perfil.andar_padrao });
        self.muda();
    }
}
pub fn raio(n: usize) -> f32 { if n > 1 { (13. + (n as f32).log2() * 1.7).min(24.) } else { 16. } }
