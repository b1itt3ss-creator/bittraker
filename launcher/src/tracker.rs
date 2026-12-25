//! Um jogo acompanhado: junta save, conquistas e marcações num estado só, para a janela e para o overlay.
use idioma::{tf, tr};
use crate::leitores::{leitor, Leitor, Personagem};
use crate::mundo::Vivo;
use crate::steam::{self, Achievement};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::{BTreeMap, HashSet};
use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Event { nome: String, quando: u64 }
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct CharState { ng: u32, lendarios: Vec<String>, itens: Vec<String>, manual: BTreeMap<String, bool>, historico: Vec<Event> }
#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
pub struct State { selected: Option<String>, chars: BTreeMap<String, CharState> }

pub struct Tracker {
    pub id: String, pub data: Value, pub state: State, pub appid: u32, overlay_file: PathBuf,
    leitor: Option<Leitor>, pub save_file: Option<PathBuf>, stats_file: PathBuf, root: PathBuf, seen: Vec<Option<SystemTime>>,
    chars: Vec<Personagem>, ach: Vec<Achievement>, error: Option<String>, pub view: Value,
    /// O que o save confirma. A janela e o overlay mostram isto mais o que o jogo aberto já diz.
    firme: Value,
    /// O jogo aberto e os itens dele, no formato do jogo.json.
    vivo: Option<(Vivo, Vec<String>)>,
    /// Feito no jogo aberto e ainda não salvo: se o jogo fechar sem salvar, some.
    pendentes: BTreeMap<String, Event>,
    escrito: RefCell<String>,
    /** O overlay acompanha o modo claro da janela e as cores escolhidas nela. */ visual: (bool, Value),
}

pub fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0) }
fn item(v: &Value) -> Option<String> { let a = v["item"].as_array()?; Some(id(a[0].as_str()?, &a[1])) }
/// Só o número precisa do tipo na frente: o texto já é único.
fn id(tipo: &str, v: &Value) -> String { v.as_str().map_or_else(|| format!("{tipo}{v}"), String::from) }
fn ids<'a>(tipo: &'a str, i: &'a Value) -> impl Iterator<Item = String> + 'a { std::iter::once(&i["id"]).chain(arr(&i["ou"])).map(move |x| id(tipo, x)) }
fn arr(v: &Value) -> &[Value] { v.as_array().map(|a| a.as_slice()).unwrap_or(&[]) }
pub fn write(file: &Path, text: String) {
    let tmp = file.with_extension("tmp");
    if fs::write(&tmp, text).is_ok() { let _ = fs::rename(tmp, file); }
}

impl Tracker {
    pub fn new(id: String, data: Value, state: State, root: &Path, account: u32, dados: &Path) -> Result<Self, String> {
        let appid = data["appid"].as_u64().ok_or(tr("jogo.json sem appid"))? as u32;
        let leitor = data["leitor"].as_str().map(|n| leitor(n).ok_or(tf!("Leitor de save desconhecido: {}", n))).transpose()?;
        let mut t = Tracker { overlay_file: dados.join(format!("overlay-{id}.json")), id, data, state, appid, leitor, save_file: None,
            stats_file: steam::stats_file(root, account, appid), root: root.into(), seen: vec![], chars: vec![], ach: vec![], error: None, view: Value::Null, firme: Value::Null, vivo: None, pendentes: BTreeMap::new(), escrito: RefCell::default(), visual: (false, json!({})) };
        t.locate();
        t.refresh(false);
        Ok(t)
    }

    /// Acha o save. Refeito enquanto não existir (jogo nunca aberto neste PC).
    fn locate(&mut self) {
        let Some(l) = &self.leitor else { return };
        let found = match std::env::var_os(format!("TRACKER_SAVE_{}", self.id)) { Some(f) => Ok(f.into()), None => (l.achar)() };
        if let Ok(f) = found { if let Some(c) = (l.conta)(&f) { self.stats_file = steam::stats_file(&self.root, c, self.appid); } self.save_file = Some(f); }
    }

    /// Relê se algum arquivo mudou. Devolve true quando a tela precisa atualizar.
    pub fn poll(&mut self) -> bool {
        if self.leitor.is_some() && self.save_file.is_none() { self.locate(); }
        if self.error.is_none() && self.stamps() == self.seen { return false; }
        let before = self.view.clone();
        self.refresh(true);
        before != self.view
    }
    fn stamps(&self) -> Vec<Option<SystemTime>> {
        [self.salvo(), Some(self.stats_file.clone())].into_iter().map(|f| fs::metadata(f?).and_then(|m| m.modified()).ok()).collect()
    }
    /// O arquivo do save em uso: em jogos com vários, o mais novo.
    pub fn salvo(&self) -> Option<PathBuf> { (self.leitor.as_ref()?.recente)(self.save_file.as_ref()?) }
    pub fn overlay_file(&self) -> &Path { &self.overlay_file }

    fn read(&self) -> Result<(Vec<Personagem>, Vec<Achievement>), String> {
        let ach = steam::achievements(&self.root, &self.stats_file, self.appid)?;
        let chars = match (&self.leitor, &self.save_file) { (Some(l), Some(f)) => (l.ler)(f)?, _ => vec![Personagem { chave: "geral".into(), ..Default::default() }] };
        Ok((chars, ach))
    }

    fn legendary(&self) -> HashSet<String> {
        arr(&self.data["lendarios"]).iter().flat_map(|g| arr(&g["itens"]).iter().flat_map(move |i| ids(g["tipo"].as_str().unwrap(), i))).collect()
    }

    /// Guarda o que já foi visto: item de quest some do inventário ao ser entregue.
    fn absorb(&mut self) {
        let lend = self.legendary();
        let quest: HashSet<String> = arr(&self.data["fases"]).iter().flat_map(|f| arr(&f["passos"])).flat_map(|p| arr(&p["auto"])).filter_map(item).collect();
        for c in &self.chars {
            let s = self.state.chars.entry(c.chave.clone()).or_insert_with(|| CharState { ng: c.ciclo, ..Default::default() });
            if s.ng != c.ciclo { s.ng = c.ciclo; s.itens.clear(); s.manual.retain(|k, _| k.starts_with("item:")); }
            for i in c.itens.iter().cloned() {
                let list = if lend.contains(&i) { &mut s.lendarios } else if quest.contains(&i) { &mut s.itens } else { continue };
                if !list.contains(&i) { list.push(i); }
            }
        }
    }

    fn build(&self, vivo: Option<&(Vivo, Vec<String>)>) -> Value {
        let c = self.chars.iter().find(|c| Some(c.chave.clone()) == self.state.selected)
            .or_else(|| self.chars.iter().max_by_key(|c| (c.recente, c.segundos))).unwrap();
        let s = &self.state.chars[&c.chave];
        let ach = |id: &Value| self.ach.iter().any(|a| Some(a.id.as_str()) == id.as_str() && a.done);
        let manual = |k: &str| s.manual.get(k).copied().unwrap_or(false);
        let lend = self.legendary();
        let vivo = vivo.filter(|v| v.0.nome == c.nome);
        let flags = vivo.map_or(&c.flags, |v| &v.0.flags);
        let mut owned: HashSet<String> = s.lendarios.iter().chain(&s.itens).chain(vivo.iter().flat_map(|v| &v.1)).cloned().collect();

        let sinal = |v: &Value| v["sinal"].as_str().is_some_and(|s| c.sinais.as_ref().is_some_and(|x| x.tem(s, v["nivel"].as_str().unwrap_or(""))));
        let lendarios: Vec<Value> = arr(&self.data["lendarios"]).iter().map(|g| {
            let (tipo, all) = (g["tipo"].as_str().unwrap(), ach(&g["ach"]));
            let itens: Vec<Value> = arr(&g["itens"]).iter().map(|i| {
                let id = id(tipo, &i["id"]);
                let auto = all || ids(tipo, i).any(|x| owned.contains(&x)) || sinal(i);
                if auto { owned.insert(id.clone()); }
                let chave = format!("item:{id}");
                let mut o = i.clone();
                o["feito"] = (auto || manual(&chave)).into(); o["auto"] = auto.into(); o["chave"] = chave.into();
                o["auto_mapa"] = json!([{ "item": [tipo, i["id"]] }]);
                o
            }).collect();
            let mut o = g.clone();
            o["feitos"] = itens.iter().filter(|i| i["feito"] == true).count().into();
            o["total"] = itens.len().into(); o["itens"] = itens.into();
            o["jogo"] = json!(c.contadores.get(tipo));
            o
        }).collect();

        let na_campanha = |a: &str| c.campanha.as_ref().is_some_and(|l| l.iter().any(|x| x == a));
        let perdida = |a: &str| !ach(&a.into()) && !na_campanha(a) && (c.perdidas.iter().any(|x| x == a) || arr(&self.data["perdeSe"][a]).iter().any(&sinal));
        let fases: Vec<Value> = arr(&self.data["fases"]).iter().map(|f| {
            let mut passos: Vec<Value> = arr(&f["passos"]).iter().map(|p| {
                let conds = arr(&p["auto"]);
                let auto = conds.iter().any(|a| if let Some(n) = a["flag"].as_u64() { flags.tem(n as u32) }
                    else if a["sinal"].is_string() { sinal(a) }
                    else if a["ach"].is_string() { ach(&a["ach"]) } else { item(a).is_some_and(|i| owned.contains(&i)) });
                let chave = conds.iter().filter_map(item).find(|i| lend.contains(i)).map(|i| format!("item:{i}"))
                    .unwrap_or_else(|| p["id"].as_str().unwrap().into());
                let mut o = p.clone();
                o["auto_mapa"] = p["auto"].clone();
                o["auto"] = auto.into(); o["feito"] = (auto || manual(&chave)).into(); o["chave"] = chave.into();
                o
            }).collect();
            // Passou do ponto: a história não volta, ou a conquista deste passo já não sai.
            let acabou = f["acaba"].is_string() && sinal(&json!({ "sinal": f["acaba"] }));
            for p in passos.iter_mut().filter(|p| p["feito"] != true) { if acabou || arr(&p["auto"]).iter().any(|a| a["ach"].as_str().is_some_and(&perdida)) { p["perdido"] = true.into(); } }
            // Na cadeia de quest, um passo adiante feito prova os anteriores.
            if f["cadeia"] == true {
                let mut later = false;
                for p in passos.iter_mut().rev().filter(|p| p["solto"] != true) {
                    if later && p["feito"] != true { p["feito"] = true.into(); p["auto"] = true.into(); }
                    later |= p["feito"] == true;
                }
            }
            let mut o = f.clone();
            o["feitos"] = passos.iter().filter(|p| p["feito"] == true).count().into(); o["passos"] = passos.into();
            o
        }).collect();

        let conquistas: Vec<Value> = self.ach.iter().map(|a| {
            let g = lendarios.iter().find(|g| g["ach"] == a.id.as_str()).filter(|_| !a.done);
            json!({ "id": a.id, "pt": a.nome, "icone": a.icone, "done": a.done, "when": a.when, "dica": self.data["conquistas"][&a.id].as_str().unwrap_or(&a.desc),
                "passo": self.data["passoDaConquista"][&a.id], "prog": g.map(|g| [g["feitos"].clone(), g["total"].clone()]).or_else(|| c.metas.get(&a.id).filter(|_| !a.done).map(|m| m.map(Value::from))),
                "camp": c.campanha.as_ref().map(|l| l.contains(&a.id)), "perdida": perdida(&a.id) })
        }).collect();
        let lugar = c.lugar.iter().find_map(|l| self.data["lugares"][l].as_str());
        let mtime = self.stamps()[0].and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64);
        json!({
            "personagem": { "chave": c.chave.clone(), "nome": c.nome, "nivel": c.nivel, "segundos": c.segundos, "ng": c.ciclo, "lugar": lugar },
            "personagens": self.chars.iter().map(|c| json!({ "chave": c.chave.clone(), "nome": c.nome, "nivel": c.nivel })).collect::<Vec<_>>(),
            "id": self.id, "appid": self.appid, "cor": self.data["cor"], "jogo": self.data["nome"], "abrir": self.data["abrir"], "automatico": self.save_file.is_some(), "mochila": vivo.map_or_else(|| c.mochila.clone(), |v| v.0.mochila()),
            "salvoEm": mtime, "fases": fases, "lendarios": lendarios, "conquistas": conquistas,
            "historico": s.historico.iter().take(30).collect::<Vec<_>>(), "erro": self.error
        })
    }

    pub fn refresh(&mut self, log: bool) {
        self.seen = self.stamps();
        match self.read() {
            Ok((c, a)) => { self.chars = c; self.ach = a; self.error = None; self.absorb(); }
            Err(e) => { self.error = Some(e); if self.chars.is_empty() { self.view = json!({ "id": self.id, "appid": self.appid, "cor": self.data["cor"], "jogo": self.data["nome"], "abrir": self.data["abrir"], "erro": self.error }); return; } }
        }
        let next = self.build(None);
        if log && self.firme["personagem"]["chave"] == next["personagem"]["chave"] {
            let old = done(&self.firme);
            let novos: Vec<Event> = done(&next).into_iter().filter(|(k, _)| !old.contains_key(k)).filter_map(|(k, n)| Some(self.pendentes.remove(&k).unwrap_or(Event { nome: n.as_str()?.into(), quando: now() }))).collect();
            if !novos.is_empty() {
                let h = &mut self.state.chars.get_mut(next["personagem"]["chave"].as_str().unwrap()).unwrap().historico;
                h.splice(0..0, novos); h.truncate(100);
            }
        }
        self.firme = next;
        self.mostra(log);
    }

    /// O jogo aberto, lido da memória. Devolve true quando a tela precisa atualizar.
    pub fn ao_vivo(&mut self, v: Option<&Vivo>) -> bool {
        // Inventário vazio é tela de carregamento: vale o último.
        if v.is_some_and(|v| v.itens.is_empty()) { return false; }
        match (v, &self.vivo) { (None, None) => return false, (Some(a), Some(b)) if a.itens == b.0.itens && a.flags == b.0.flags && a.nome == b.0.nome => return false, _ => {} }
        // Ao fechar, o jogo salva: lê o save antes de esquecer o que estava pendente.
        let salvou = v.is_none() && self.poll();
        self.vivo = v.map(|v| (v.clone(), v.nomes()));
        (!self.firme.is_null() && self.mostra(true)) || salvou
    }
    /// Junta o que o save confirma com o que o jogo aberto diz.
    fn mostra(&mut self, log: bool) -> bool {
        let mut next = if self.vivo.is_some() { self.build(self.vivo.as_ref()) } else { self.firme.clone() };
        let (firme, feitos) = (done(&self.firme), done(&next));
        self.pendentes.retain(|k, _| feitos.contains_key(k) && !firme.contains_key(k));
        for (k, n) in &feitos { if !firme.contains_key(k) { self.pendentes.entry(k.clone()).or_insert_with(|| Event { nome: n.as_str().unwrap_or("").into(), quando: now() }); } }
        let salvo = next["personagem"]["chave"].as_str().and_then(|k| self.state.chars.get(k)).map_or(&[][..], |s| &s.historico);
        let mut h: Vec<&Event> = self.pendentes.values().chain(salvo).collect();
        h.sort_by_key(|e| std::cmp::Reverse(e.quando)); h.truncate(30);
        next["historico"] = json!(h);
        next["novos"] = self.view["novos"].clone();
        let mudou = next != self.view;
        if mudou {
            let antes = done(&self.view);
            let mesmo = log && self.view["personagem"]["chave"] == next["personagem"]["chave"];
            // Acumula até a janela receber: save e memória podem mudar no mesmo instante.
            next["novos"] = json!(arr(&self.view["novos"]).iter().chain(feitos.iter().filter(|(k, _)| mesmo && !antes.contains_key(k.as_str())).map(|(_, n)| n)).collect::<Vec<_>>());
            self.view = next;
        }
        self.write_overlay();
        mudou
    }

    fn write_overlay(&self) {
        let v = &self.view;
        let passos: Vec<Value> = arr(&v["fases"]).iter().flat_map(|f| arr(&f["passos"]).iter().map(move |p| (f, p))).filter(|(_, p)| p["feito"] != true && p["perdido"] != true)
            .map(|(f, p)| json!({ "id": p["id"], "fase": f["nome"], "nome": p["nome"], "local": p["local"], "da": p["da"], "como": p["como"], "aviso": p["aviso"], "graca": p["graca"], "ponto": p["ponto"],
                "leve": p["precisa"]["nome"].as_str().map(|n| json!([n, p["precisa"]["qtd"], p["precisa"]["item"].as_str().and_then(|i| v["mochila"][i].as_u64()).unwrap_or(0)])) })).collect();
        let texto = json!({
            "cor": self.data["cor"], "ingles": idioma::ingles(), "claro": self.visual.0, "cores": self.visual.1, "teclas": self.data["abrir"]["teclas"],
            "feitas": arr(&v["conquistas"]).iter().filter(|c| c["done"] == true).count(), "total": arr(&v["conquistas"]).len(),
            "contadores": arr(&v["lendarios"]).iter().map(|g| json!([g["nome"], g["feitos"], g["total"]])).collect::<Vec<_>>(),
            "manual": self.atual().map(|a| a.1).unwrap_or_default(), "itens": self.atual().map(|a| self.vivo.as_ref().filter(|v| v.0.nome == a.0.nome).map_or(&a.0.itens, |v| &v.1)),
            "passos": passos, "eventos": arr(&v["historico"]).iter().take(5).collect::<Vec<_>>()
        }).to_string();
        if *self.escrito.borrow() != texto || !self.overlay_file.exists() { write(&self.overlay_file, texto.clone()); self.escrito.replace(texto); }
    }

    pub fn usa_visual(&mut self, v: (bool, Value)) { self.visual = v; self.write_overlay(); }
    pub fn mark(&mut self, k: &str, on: bool) {
        let valid = arr(&self.view["fases"]).iter().flat_map(|f| arr(&f["passos"])).chain(arr(&self.view["lendarios"]).iter().flat_map(|g| arr(&g["itens"]))).any(|x| x["chave"] == k) || k.starts_with("mapa:");
        let who = self.view["personagem"]["chave"].as_str().unwrap_or("").to_string();
        if let (true, Some(s)) = (valid, self.state.chars.get_mut(&who)) {
            if on { s.manual.insert(k.into(), true); } else { s.manual.remove(k); }
        }
        self.refresh(false);
    }
    /// Personagem em uso e o que foi marcado à mão no mapa.
    pub fn atual(&self) -> Option<(&Personagem, Vec<String>)> {
        let k = self.view["personagem"]["chave"].as_str()?;
        Some((self.chars.iter().find(|c| c.chave == k)?, self.state.chars.get(k)?.manual.keys().filter_map(|k| k.strip_prefix("mapa:")).map(String::from).collect()))
    }
    pub fn select_nome(&mut self, n: &str) { if let Some(k) = self.chars.iter().find(|c| c.nome == n).map(|c| c.chave.clone()) { self.select(&k); } }
    pub fn select(&mut self, k: &str) {
        if self.chars.iter().any(|c| c.chave == k) { self.state.selected = Some(k.into()); self.refresh(false); }
    }
}

fn done(v: &Value) -> Map<String, Value> { 
    let mut m = Map::new();
    for p in arr(&v["fases"]).iter().flat_map(|f| arr(&f["passos"])).filter(|p| p["feito"] == true) { m.insert(format!("p{}", p["id"]), p["nome"].clone()); }
    for a in arr(&v["conquistas"]).iter().filter(|a| a["done"] == true) { m.insert(format!("c{}", a["id"]), format!("Conquista: {}", a["pt"].as_str().unwrap_or("")).into()); }
    m
}
