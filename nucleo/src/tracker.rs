//! Um jogo acompanhado: junta save, conquistas e marcações num estado só, para a janela e para o overlay.
use idioma::{tf, tr};
use crate::leitores::{leitor, Leitor, Personagem, PELA_METADE};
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
pub struct State { selected: Option<String>, chars: BTreeMap<String, CharState>, /** O que a pessoa desligou no menu ao lado do Jogar: "mapa", "passos", "bordas". */ pub sem: Vec<String> }

/// De onde sai o progresso de um jogo. À parte do jogo para poder ser lido fora da linha da janela.
#[derive(Clone)]
pub struct Fonte { leitor: Option<Leitor>, pub save: Option<PathBuf>, selos: PathBuf, root: PathBuf, appid: u32, id: String, /** O save disse de quem ele é. */ conta_do_save: bool }
/// O que saiu de uma leitura, e de qual fonte.
pub struct Lido { antes: Fonte, fonte: Fonte, visto: Vec<Option<SystemTime>>, dados: Result<(Vec<Personagem>, Vec<Achievement>), String>, /** O jogo estava gravando. */ metade: bool }
impl Fonte {
    /// Acha o save. Refeito enquanto não existir (jogo nunca aberto neste PC).
    fn acha(&mut self) {
        let Some(l) = &self.leitor else { return };
        let found = match std::env::var_os(format!("TRACKER_SAVE_{}", self.id)) { Some(f) => Ok(f.into()), None => (l.achar)() };
        if let Ok(f) = found { if let Some(c) = (l.conta)(&f) { self.selos = steam::stats_file(&self.root, c, self.appid); self.conta_do_save = true; } self.save = Some(f); }
    }
    /// O arquivo do save em uso: em jogos com vários, o mais novo.
    fn salvo(&self) -> Option<PathBuf> { (self.leitor.as_ref()?.recente)(self.save.as_ref()?) }
    fn quando(&self) -> Vec<Option<SystemTime>> { [self.salvo(), Some(self.selos.clone())].into_iter().map(|f| fs::metadata(f?).and_then(|m| m.modified()).ok()).collect() }
    fn read(&self) -> Result<(Vec<Personagem>, Vec<Achievement>), String> {
        let ach = steam::achievements(&self.root, &self.selos, self.appid)?;
        let chars = match (&self.leitor, &self.save) { (Some(l), Some(f)) => (l.ler)(f)?, _ => vec![Personagem { chave: "geral".into(), ..Default::default() }] };
        Ok((chars, ach))
    }
    fn le(self) -> Lido {
        let antes = self.clone();
        let visto = self.quando();
        PELA_METADE.set(false);
        let dados = self.read();
        Lido { antes, fonte: self, visto, dados, metade: PELA_METADE.take() }
    }
    /// Relê se algum arquivo mudou desde `visto`; nenhum é para reler de qualquer jeito.
    pub fn confere(mut self, visto: Option<Vec<Option<SystemTime>>>) -> Option<Lido> {
        let antes = self.clone();
        if self.leitor.is_some() && self.save.is_none() { self.acha(); }
        if visto.is_some_and(|v| v == self.quando()) { return None }
        Some(Lido { antes, ..self.le() })
    }
}

pub struct Tracker {
    pub id: String, pub data: Value, pub state: State, pub appid: u32, overlay_file: PathBuf,
    pub fonte: Fonte, seen: Vec<Option<SystemTime>>, /** Quantas vezes seguidas o save veio pela metade. */ faltou: u8,
    chars: Vec<Personagem>, ach: Vec<Achievement>, error: Option<String>, pub view: Value,
    /// O que o save confirma. A janela e o overlay mostram isto mais o que o jogo aberto já diz.
    firme: Value,
    /// O jogo aberto e os itens dele, no formato do jogo.json.
    vivo: Option<(Vivo, Vec<String>)>,
    /// Nos jogos de sinais: o que o overlay leu e o personagem que resulta dele com o save.
    aberto: Option<(Vec<u8>, Personagem)>,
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

/// Para o que não pode se perder: só troca o arquivo antigo depois que o novo chegou ao disco.
pub fn write_firme(file: &Path, text: &str) -> bool {
    let tmp = file.with_extension("tmp");
    fs::File::create(&tmp).and_then(|mut f| { std::io::Write::write_all(&mut f, text.as_bytes())?; f.sync_all() }).and_then(|_| fs::rename(tmp, file)).is_ok()
}

impl Tracker {
    pub fn new(id: String, data: Value, state: State, root: &Path, account: u32, dados: &Path) -> Result<Self, String> {
        let appid = data["appid"].as_u64().ok_or(tr("jogo.json sem appid"))? as u32;
        let leitor = data["leitor"].as_str().map(|n| leitor(n).ok_or(tf!("Leitor de save desconhecido: {}", n))).transpose()?;
        let mut t = Tracker { overlay_file: dados.join(format!("overlay-{id}.json")), fonte: Fonte { leitor, save: None, selos: steam::stats_file(root, account, appid), root: root.into(), appid, id: id.clone(), conta_do_save: false }, id, data, state, appid,
            seen: vec![], faltou: 0, chars: vec![], ach: vec![], error: None, view: Value::Null, firme: Value::Null, vivo: None, aberto: None, pendentes: BTreeMap::new(), escrito: RefCell::default(), visual: (false, json!({})) };
        t.fonte.acha();
        t.refresh(false);
        Ok(t)
    }

    /// Outra conta na Steam. Quando o save diz de quem é, vale ele.
    pub fn usa_conta(&mut self, conta: u32) { if !self.fonte.conta_do_save { self.fonte.selos = steam::stats_file(&self.fonte.root, conta, self.appid); } }

    /// O que já foi lido, para a fonte saber se algo mudou.
    pub fn visto(&self) -> Option<Vec<Option<SystemTime>>> { self.error.is_none().then(|| self.seen.clone()) }
    /// Relê se algum arquivo mudou. Devolve true quando a tela precisa atualizar.
    pub fn poll(&mut self) -> bool { self.fonte.clone().confere(self.visto()).is_some_and(|l| self.recebe(l)) }
    /// Uma leitura feita fora daqui. Se a fonte mudou no meio, ela não vale.
    pub fn recebe(&mut self, l: Lido) -> bool {
        // Teste: com o jogo aberto o save não é relido, e o que mudar só pode ter vindo da memória.
        #[cfg(feature = "sem-save")]
        if self.vivo.is_some() { return false; }
        if l.antes.save != self.fonte.save || l.antes.selos != self.fonte.selos { return false; }
        let before = self.view.clone();
        self.usa(l, true);
        before != self.view
    }
    pub fn overlay_file(&self) -> &Path { &self.overlay_file }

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

    /// O personagem como o jogo aberto o vê agora, se for este.
    fn agora<'a>(&'a self, c: &'a Personagem) -> &'a Personagem { self.aberto.as_ref().map(|a| &a.1).filter(|a| a.chave == c.chave).unwrap_or(c) }
    /// `aberto`: conta também o que o jogo aberto já diz e o save ainda não.
    fn build(&self, vivo: Option<&(Vivo, Vec<String>)>, aberto: bool) -> Value {
        let c = self.chars.iter().find(|c| Some(c.chave.clone()) == self.state.selected)
            .or_else(|| self.chars.iter().max_by_key(|c| (c.recente, c.segundos))).unwrap();
        let s = &self.state.chars[&c.chave];
        let c = if aberto { self.agora(c) } else { c };
        let ach = |id: &Value| self.ach.iter().any(|a| Some(a.id.as_str()) == id.as_str() && a.done);
        let manual = |k: &str| s.manual.get(k).copied().unwrap_or(false);
        let lend = self.legendary();
        let vivo = vivo.filter(|v| v.0.nome == c.nome);
        let flags = vivo.map_or(&c.flags, |v| &v.0.flags);
        let mut owned: HashSet<String> = s.lendarios.iter().chain(&s.itens).chain(vivo.iter().flat_map(|v| &v.1)).chain(aberto.then_some(&c.itens).into_iter().flatten()).cloned().collect();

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
                if o["feito"] != true && !flags.bits.is_empty() { situacao(&mut o, |f| flags.tem(f)); }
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
        let mtime = self.seen.first().copied().flatten().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64);
        json!({
            "personagem": { "chave": c.chave.clone(), "nome": c.nome, "nivel": c.nivel, "segundos": c.segundos, "ng": c.ciclo, "lugar": lugar },
            "personagens": self.chars.iter().map(|c| json!({ "chave": c.chave.clone(), "nome": c.nome, "nivel": c.nivel })).collect::<Vec<_>>(),
            "id": self.id, "appid": self.appid, "cor": self.data["cor"], "jogo": self.data["nome"], "abrir": self.data["abrir"], "automatico": self.fonte.save.is_some(), "mochila": vivo.map_or_else(|| c.mochila.clone(), |v| v.0.mochila()),
            "salvoEm": mtime, "fases": fases, "lendarios": lendarios, "conquistas": conquistas,
            "historico": s.historico.iter().take(30).collect::<Vec<_>>(), "erro": self.error
        })
    }

    pub fn refresh(&mut self, log: bool) { let l = self.fonte.clone().le(); self.usa(l, log); }
    fn usa(&mut self, l: Lido, log: bool) {
        (self.fonte, self.seen) = (l.fonte, l.visto);
        // O jogo estava gravando: tenta de novo na próxima volta, sem insistir num arquivo que está mesmo estragado.
        self.faltou = if l.metade { (self.faltou + 1) % 6 } else { 0 };
        if self.faltou > 0 { self.seen.clear(); }
        match l.dados {
            Ok((c, a)) => { self.chars = c; self.ach = a; self.error = None; self.absorb(); }
            Err(e) => { self.error = Some(e); if self.chars.is_empty() { self.view = json!({ "id": self.id, "appid": self.appid, "cor": self.data["cor"], "jogo": self.data["nome"], "abrir": self.data["abrir"], "erro": self.error }); return; } }
        }
        // O save mudou por baixo do que o jogo aberto diz: junta de novo.
        if let Some((b, _)) = self.aberto.take() { self.aberto = self.junta(b); }
        let next = self.build(None, false);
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
        // No II as marcas valem mesmo se a mochila não puder ser lida: os itens ficam os do save.
        if v.is_some_and(|v| v.itens.is_empty() && (v.flags.jogo != crate::leitores::Jogo::DarkSouls2 || v.flags.bits.is_empty())) { return false; }
        match (v, &self.vivo) { (None, None) => return false, (Some(a), Some(b)) if a.itens == b.0.itens && a.flags == b.0.flags && a.nome == b.0.nome => return false, _ => {} }
        // Ao fechar, o jogo salva: lê o save antes de esquecer o que estava pendente.
        let salvou = v.is_none() && self.poll();
        self.vivo = v.map(|v| (v.clone(), v.nomes()));
        (!self.firme.is_null() && self.mostra(true)) || salvou
    }
    fn junta(&self, b: Vec<u8>) -> Option<(Vec<u8>, Personagem)> { let p = crate::leitores::vivo(self.data["leitor"].as_str()?)?(&b)?; self.chars.iter().any(|c| c.chave == p.chave).then_some((b, p)) }
    /// O mesmo, nos jogos de sinais: os bytes que o overlay publicou. Vazio ou `None`, vale só o save.
    pub fn sinais(&mut self, b: Option<Vec<u8>>) -> bool {
        let b = b.filter(|b| !b.is_empty());
        if b.as_ref() == self.aberto.as_ref().map(|a| &a.0) { return false; }
        let salvou = b.is_none() && self.poll();
        let novo = b.and_then(|b| self.junta(b));
        if novo.is_none() && self.aberto.is_none() { return salvou; }
        // Entrou numa partida de outra campanha: passa a mostrar essa.
        let chave = novo.as_ref().map(|n| n.1.chave.clone()).filter(|k| self.aberto.as_ref().is_none_or(|a| a.1.chave != *k) && self.view["personagem"]["chave"] != k.as_str());
        self.aberto = novo;
        if let Some(k) = chave { self.select(&k); return true; }
        if !self.firme.is_null() { self.mostra(true); }
        // Um objeto do cenário só aparece no mapa: ele muda mesmo quando a lista de passos e os itens ficam iguais.
        true
    }
    /// Junta o que o save confirma com o que o jogo aberto diz.
    fn mostra(&mut self, log: bool) -> bool {
        let mut next = if self.vivo.is_some() || self.aberto.is_some() { self.build(self.vivo.as_ref(), true) } else { self.firme.clone() };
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
        let passos = arr(&v["fases"]).iter().flat_map(|f| arr(&f["passos"]).iter().map(move |p| (f, p))).filter(|(_, p)| p["feito"] != true && (p["perdido"] != true || p["porque"].is_string())).collect::<Vec<_>>();
        // O que não dá mais fica no fim, com o motivo.
        let (perdidos, abertos): (Vec<_>, Vec<_>) = passos.into_iter().partition(|(_, p)| p["perdido"] == true);
        let passos: Vec<Value> = abertos.into_iter().chain(perdidos)
            .map(|(f, p)| json!({ "etapas": etapas(p), "atual": p["etapa"], "perdido": p["porque"], "antes": arr(&p["antes"]).iter().map(|a| a["diz"].clone()).collect::<Vec<_>>(), "duvida": p["duvida"], "da_pra": p["da_pra"],
                 "id": p["id"], "fase": f["nome"], "nome": p["nome"], "local": p["local"], "da": p["da"], "como": p["como"], "aviso": p["aviso"], "graca": p["graca"], "ponto": p["ponto"],
                "leve": p["precisa"]["nome"].as_str().map(|n| json!([n, p["precisa"]["qtd"], p["precisa"]["item"].as_str().and_then(|i| v["mochila"][i].as_u64()).unwrap_or(0)])) })).collect();
        let texto = json!({
            "cor": self.data["cor"], "ingles": idioma::ingles(), "claro": self.visual.0, "cores": self.visual.1, "teclas": self.data["abrir"]["teclas"], "sem": self.state.sem,
            "feitas": arr(&v["conquistas"]).iter().filter(|c| c["done"] == true).count(), "total": arr(&v["conquistas"]).len(),
            "contadores": arr(&v["lendarios"]).iter().map(|g| json!([g["nome"], g["feitos"], g["total"]])).collect::<Vec<_>>(),
            "manual": self.atual().map(|a| a.1).unwrap_or_default(), "itens": self.atual().map(|a| self.vivo.as_ref().filter(|v| v.0.nome == a.0.nome).map_or(&a.0.itens, |v| &v.1)),
            "passos": passos, "eventos": arr(&v["historico"]).iter().take(5).collect::<Vec<_>>()
        }).to_string();
        if *self.escrito.borrow() != texto || !self.overlay_file.exists() { write(&self.overlay_file, texto.clone()); self.escrito.replace(texto); }
    }

    pub fn usa_visual(&mut self, v: (bool, Value)) { self.visual = v; self.write_overlay(); }
    /// Liga ou desliga um recurso de dentro do jogo. O overlay aberto relê na hora.
    pub fn recurso(&mut self, qual: &str, ligado: bool) {
        self.state.sem.retain(|s| s != qual);
        if !ligado { self.state.sem.push(qual.into()); }
        self.write_overlay();
    }
    /// Há algo para desenhar por cima do jogo?
    pub fn desenha(&self) -> bool { let a = &self.data["abrir"]["overlay"]; (*a == true || a.is_string()) && ["mapa", "passos"].iter().any(|q| !self.state.sem.iter().any(|s| s == q)) }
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
        Some((self.agora(self.chars.iter().find(|c| c.chave == k)?), self.state.chars.get(k)?.manual.keys().filter_map(|k| k.strip_prefix("mapa:")).map(String::from).collect()))
    }
    /// Dois personagens podem ter o mesmo nome: se o de agora já serve, fica ele.
    pub fn select_nome(&mut self, n: &str) { if self.view["personagem"]["nome"] == n { return; } if let Some(k) = self.chars.iter().find(|c| c.nome == n).map(|c| c.chave.clone()) { self.select(&k); } }
    pub fn select(&mut self, k: &str) {
        if self.chars.iter().any(|c| c.chave == k) { self.state.selected = Some(k.into()); self.refresh(false); }
    }
}

fn done(v: &Value) -> Map<String, Value> { 
    let mut m = Map::new();
    for p in arr(&v["fases"]).iter().flat_map(|f| arr(&f["passos"])).filter(|p| p["feito"] == true) { m.insert(format!("p{}", p["id"]), p["nome"].clone()); }
    for a in arr(&v["conquistas"]).iter().filter(|a| a["done"] == true) { m.insert(format!("c{}", a["id"]), tf!("Conquista: {}", a["pt"].as_str().unwrap_or("")).into()); }
    m
}

/// O que o jogo diz de um passo que falta: em que etapa está, o que é preciso antes e se ainda dá.
fn situacao(o: &mut Value, tem: impl Fn(u32) -> bool) {
    let alguma = |l: &Value| arr(l).iter().any(|f| f.as_u64().is_some_and(|f| tem(f as u32)));
    let (mut antes, mut da) = (vec![], true);
    for c in arr(&o["checa"]).to_vec() {
        if c["se"].is_array() && !alguma(&c["se"]) || alguma(&c["sem"]) { continue; }
        match c["tipo"].as_str() { Some("perde") => { o["perdido"] = true.into(); o["porque"] = c["diz"].clone(); } Some("falta") => antes.push(c), _ => o["duvida"] = c["diz"].clone() }
        da = false;
    }
    let n = arr(&o["etapas"]).len();
    if n == 0 { return; }
    // Etapa que o jogo não registra só conta como feita quando uma mais adiante já foi.
    let prova: Vec<Option<bool>> = arr(&o["etapas"]).iter().map(|e| e["feito"].is_array().then(|| alguma(&e["feito"]))).collect();
    let ok: Vec<bool> = (0..n).map(|i| prova[i].unwrap_or_else(|| prova[i..].contains(&Some(true)))).collect();
    o["etapa"] = ok.iter().position(|x| !x).unwrap_or(n - 1).into();
    for (i, k) in ok.into_iter().enumerate() { if o["etapas"][i].is_object() { let passou = alguma(&o["etapas"][i]["passa"]); o["etapas"][i]["passou"] = passou.into(); o["etapas"][i]["ok"] = k.into(); } }
    o["antes"] = antes.into(); o["da_pra"] = da.into();
}
/// Os lugares do passo na ordem de visitar: o que falta antes e as etapas que restam. Etapas no mesmo lugar viram uma parada.
/// A etapa sem lugar, e a que só leva a uma graça já acesa (`passa`), dão o caminho: o texto delas vai com a parada seguinte.
fn etapas(p: &Value) -> Vec<Value> {
    let mut l: Vec<Value> = arr(&p["antes"]).iter().filter(|a| a["p"].is_array()).map(|a| json!({ "p": a["p"], "n": a["n"], "k": [], "t": [a["diz"]] })).collect();
    let de = p["etapa"].as_u64().unwrap_or(0) as usize;
    let todas = arr(&p["etapas"]);
    let ultima = todas.iter().rposition(|e| e["p"].is_array()).unwrap_or(0);
    let (mut k, mut t) = (Vec::<Value>::new(), Vec::<Value>::new());
    for (i, e) in todas.iter().enumerate().skip(de).filter(|(i, e)| *i <= ultima && e["ok"] != true) {
        k.push((i + 1).into()); t.push(arr(&p["como"]).get(i).cloned().unwrap_or_default());
        if !e["p"].is_array() || e["passou"] == true && i < ultima { continue; }
        let (k, t) = (std::mem::take(&mut k), std::mem::take(&mut t));
        match l.last_mut().filter(|u| u["p"] == e["p"] && u["k"] != json!([])) {
            Some(u) => { u["de"] = json!(arr(&e["de"])); u["k"].as_array_mut().unwrap().extend(k); u["t"].as_array_mut().unwrap().extend(t); }
            None => l.push(json!({ "p": e["p"], "n": e["n"], "k": k, "t": t, "de": arr(&e["de"]) })),
        }
    }
    l
}
/// Pegar um objeto solto do cenário não muda passo nem item, e mesmo assim o mapa tem de ser refeito na hora.
#[test]
fn objeto_do_cenario() {
    let d = std::env::temp_dir().join(format!("bittraker-sinais-{}", std::process::id()));
    fs::create_dir_all(&d).unwrap();
    let c = crate::leitores::abioticfactor::mundo_de_teste("Mundo do objeto");
    let fonte = Fonte { leitor: None, save: None, selos: d.join("nada"), root: d.clone(), appid: 1, id: "abioticfactor".into(), conta_do_save: false };
    let mut t = Tracker { overlay_file: d.join("overlay.json"), fonte, id: "abioticfactor".into(), data: json!({ "appid": 1, "leitor": "abioticfactor" }), state: State::default(), appid: 1, seen: vec![], faltou: 0, chars: vec![c], ach: vec![], error: None, view: Value::Null,
        firme: Value::Null, vivo: None, aberto: None, pendentes: BTreeMap::new(), escrito: RefCell::default(), visual: (false, json!({})) };
    t.absorb(); t.firme = t.build(None, false); t.mostra(false);
    let tem = |t: &Tracker| t.atual().unwrap().0.sinais.as_ref().unwrap().tem("a:Sala.Chave_C_1", "");
    assert!(t.sinais(Some(b"Mundo do objeto\ni:scrap".to_vec())) && !tem(&t));
    let antes = t.view.clone();
    // Só o objeto mudou: a tela fica igual, e o aviso vai do mesmo jeito.
    assert!(t.sinais(Some(b"Mundo do objeto\ni:scrap\na:Sala.Chave_C_1".to_vec())) && tem(&t) && t.view == antes);
    assert!(!t.sinais(Some(b"Mundo do objeto\ni:scrap\na:Sala.Chave_C_1".to_vec())));
    let _ = fs::remove_dir_all(d);
}
#[test]
fn etapas_e_situacao() {
    let j: Value = serde_json::from_str(include_str!("../../jogos/eldenring/jogo.json")).unwrap();
    let passo = |id: &str, fl: &[u32]| { let mut p = arr(&j["fases"]).iter().flat_map(|f| arr(&f["passos"])).find(|p| p["id"] == id).unwrap().clone(); situacao(&mut p, |f| fl.contains(&f)); p };
    // Sem o Bólido Escuro: primeiro o Azur, depois a Sellen (duas etapas numa parada).
    let p = passo("starsofruin", &[3460]); let l = etapas(&p);
    assert_eq!((l[0]["n"].as_str(), l[1]["n"].as_str(), l[1]["k"].clone(), p["da_pra"].clone()), (Some("Feiticeiro Primevo Azur"), Some("Feiticeira Sellen"), json!([1, 2]), json!(false)));
    let p = passo("starsofruin", &[3460, 400440]); assert_eq!((p["da_pra"].clone(), p["etapa"].clone(), etapas(&p)[0]["n"].as_str()), (json!(true), json!(0), Some("Feiticeira Sellen")));
    // Com a chave na mão a Sellen não importa mais; sem ela, a morte encerra.
    let p = passo("starsofruin", &[3463, 400102, 1050390620]); assert!(p["perdido"] != true && etapas(&p).len() == 1 && etapas(&p)[0]["k"] == json!([4]));
    assert_eq!(passo("starsofruin", &[3463, 400440])["perdido"], true);
    assert_eq!(passo("fortissax", &[4123, 12030800, 34117500])["perdido"], true);
    // Velas em qualquer ordem: a que já foi acesa sai e as outras ficam. Quem já tem a graça vai direto para a ponte.
    let p = passo("ordina", &[76550, 1048570371]); assert_eq!(etapas(&p).iter().map(|e| e["n"].as_str().unwrap()).collect::<Vec<_>>(), ["Vela do chão", "Vela do oeste", "Vela do telhado leste", "Portal para a Árvore Sacra"]);
    let p = passo("rannimoon", &[12040800]); assert_eq!((etapas(&p).len(), etapas(&p)[0]["n"].as_str()), (5, Some("Estátua do diabrete")));
    assert_eq!(etapas(&passo("foundingrain", &[76521]))[0]["n"], "Ponte quebrada");
    // Matar a Loretta não é falar com a Ranni.
    let p = passo("loretta1", &[1035500800]); assert_eq!((p["auto"].clone(), etapas(&p)[0]["n"].as_str()), (json!([{ "flag": 1034509416 }]), Some("Ranni, a Bruxa")));
    // Com a graça acesa o passo segue adiante; o caminho a partir dela vai com a parada seguinte.
    let paradas = |id: &str, fl: &[u32]| etapas(&passo(id, fl)).iter().map(|e| (e["n"].as_str().unwrap().to_string(), e["k"].to_string())).collect::<Vec<_>>();
    let par = |n: &str, k: &str| (n.to_string(), k.to_string());
    assert_eq!(paradas("fingerslayer", &[1252380800, 71226]), [par("Lâmina de Matador de Dedos", "[2]")]);
    assert_eq!(paradas("palacekey", &[400391, 71214, 400394]), [par("Nokstella Ponta Sul", "[3]"), par("Sombra Maligna", "[4]")]);
    assert_eq!(paradas("palacekey", &[400391, 71214, 400394, 71219]), [par("Sombra Maligna", "[4]")]);
    assert_eq!(paradas("bernahl", &[16000800, 71310]), [par("Não Conformista Bernahl", "[1]"), par("Não Conformista Bernahl", "[3,4,5]")]);
    assert_eq!(paradas("astel", &[71216]), [par("Grande Claustro", "[1,2]"), par("Caixão de pedra", "[3]"), par("Astel, Filho Natural da Escuridão", "[4]")]);
    assert_eq!(paradas("astel", &[71216, 71218]), [par("Caixão de pedra", "[3]"), par("Astel, Filho Natural da Escuridão", "[4]")]);
    // Quem entrou na mansão só vê o Bernahl invadir depois de falar com ele com o Rykard morto (evento 13003720 do jogo).
    assert_eq!(paradas("bernahl", &[16000800, 71310, 16009460]), [par("Não Conformista Bernahl", "[3,4,5]")]);
    assert_eq!(paradas("bernahl", &[16000800, 71309, 3883])[0], par("Lateral da Grande Ponte", "[2]"));
    assert_eq!(paradas("rykard", &[16009208, 71602])[0], par("Parede ilusória", "[2]"));
    assert_eq!(paradas("rykard", &[16009208, 71602, 71601])[0], par("Portal para o Rykard", "[6]"));
    // Descansar apaga a leitura do livro: volta a pedir, sem esquecer as tartarugas mortas.
    assert_eq!(paradas("rannimoon", &[12040800, 1033400610])[..2], [par("Estátua do diabrete", "[1]"), par("Tartaruga do leste", "[3]")]);
    // A Fia só muda de estado quando a área recarrega: marca e conversa, descanso, despedida, descanso (evento comum 4139).
    for (fl, k) in [(vec![], "[1,2,3,4]"), (vec![12039161], "[2,3,4]"), (vec![12039161, 12039157], "[3,4]"), (vec![4129, 12039157, 12039158], "[4]")] {
        let fl: Vec<u32> = [12030800, 34117500].into_iter().chain(fl).collect();
        assert_eq!(paradas("fortissax", &fl)[0], par("Fia, Companheira do Leito de Morte", k));
    }
    assert_eq!(etapas(&passo("malenia", &[71506]))[0]["n"], "Loretta, Cavaleira da Árvore Sacra");
    assert_eq!(paradas("medright", &[]), [par("Vilarejo dos Albináuricos", "[1]"), par("Velho Albus", "[2,3]")]);
    assert_eq!(paradas("medright", &[76220]), [par("Velho Albus", "[2,3]")]);
    assert_eq!(paradas("malenia", &[71506, 71505, 71503])[0], par("Raízes da Árvore Sacra", "[4]"));
    assert_eq!(paradas("favor2", &[13000800, 76500]), [par("Bênção da Térvore +2", "[1,2,3]")]);
    assert_eq!(paradas("snowfield", &[400130, 1051587800, 73020]), [par("Campo de Neve Consagrado", "[3]")]);
    // Os guias das conquistas: a graça acesa pula o começo, e quem já venceu o Radahn entra em Nokron.
    assert_eq!(paradas("godrick", &[71002, 71006])[0], par("Cela Isolada", "[4]"));
    assert_eq!(paradas("mohgagouro", &[71104, 73501])[0], par("Profundezas Abandonadas", "[3,4]"));
    assert_eq!(paradas("sangue", &[])[0], par("Portal para o Palácio de Mohgwyn", "[1,2]"));
    assert_eq!(paradas("imitadora", &[])[0].0, "Flagelo Estelar Radahn");
    assert_eq!(paradas("imitadora", &[1252380800, 71271]), [par("Lágrima Imitadora", "[3]")]);
    // Toda conquista leva a um passo, menos as coleções, que têm a lista própria.
    let colecoes: Vec<&str> = arr(&j["lendarios"]).iter().filter_map(|g| g["ach"].as_str()).collect();
    for a in j["conquistas"].as_object().unwrap().keys().filter(|a| !colecoes.contains(&a.as_str())) {
        let id = j["passoDaConquista"][a].as_str().unwrap_or_else(|| panic!("{a} sem passo"));
        assert!(arr(&j["fases"]).iter().flat_map(|f| arr(&f["passos"])).any(|p| p["id"] == id), "{a}: {id}");
    }
    // Todo lugar tem nome, e o inglês de cada texto novo existe.
    let en: Value = serde_json::from_str(include_str!("../../jogos/eldenring/en.json")).unwrap();
    for p in arr(&j["fases"]).iter().flat_map(|f| arr(&f["passos"])) {
        assert!(p["etapas"].is_null() || arr(&p["etapas"]).len() == arr(&p["como"]).len(), "{}", p["id"]);
        for t in arr(&p["como"]).iter().chain([&p["nome"], &p["da"], &p["local"], &p["aviso"]]).filter_map(Value::as_str) { assert!(en[t].is_string(), "{t}"); }
        for x in arr(&p["etapas"]).iter().filter(|e| !e.is_null()).chain(arr(&p["checa"])) { for k in ["n", "diz"] { if let Some(t) = x[k].as_str() { assert!(en[t].is_string(), "{t}"); } } assert!(x["p"].is_null() == x["n"].is_null()); }
    }
}
