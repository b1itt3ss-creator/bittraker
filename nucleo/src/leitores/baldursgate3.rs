//! Saves do Baldur's Gate 3. Cada campanha vira um "personagem": o jogo guarda vários saves dela, e o mais novo manda.
use crate::sistema::Pasta;
use idioma::tr;
use super::{Personagem, Responde};
use larian::ecs::Entidades;
use larian::osiris::Historia;
use larian::{lsf, Lsf, Pak};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::sync::atomic::Ordering::Relaxed;
use std::time::SystemTime;

type R<T> = Result<T, String>;
/// O baú do acampamento guarda itens do grupo.
const BAU: &str = "96eab9d1-74b1-42f7-b1ad-061a9fcea8c4";
const ANSUR: &str = "67770922-5e0a-40c5-b3f0-67e8eb50493a";
/// Muda quando o que se guarda de cada nível muda de forma.
const FORMATO: u32 = 1;

/// Um nível do jogo como ficou no último save que o tinha. Ao mudar de ato, o jogo deixa de guardar os anteriores.
#[derive(Default, Clone)]
struct Nivel { quando: u64, livres: HashSet<String>, abertos: HashSet<String>, viagens: HashSet<String> }
/// O que a campanha já fez, respondido por sinais como `d:<guid>` (morto) ou `q:<missão>` (encerrada).
#[derive(Default)]
pub struct Sinais { niveis: HashMap<String, Nivel>, livres: HashSet<String>, meus: HashSet<String>, mortos: HashSet<String>, viagens: HashSet<String>, encerradas: HashSet<String>, passos: HashSet<String>, livros: HashSet<String>, conquistas: HashSet<String>, marcas: HashSet<String>, equipe: HashSet<String> }
impl Responde for Sinais {
    /// `nivel` é onde o objeto mora: sem ter passado por lá, ele não foi pego.
    fn tem(&self, chave: &str, nivel: &str) -> bool {
        chave.split('|').any(|c| {
            let Some((t, x)) = c.split_once(':') else { return false };
            let n = self.niveis.get(nivel);
            match t {
                "i" => self.meus.contains(x) || n.is_some_and(|n| !n.livres.contains(x)) && !self.livres.contains(x),
                // Sumiu do lugar: foi levado, desenterrado ou destruído.
                "o" => n.is_some_and(|n| n.abertos.contains(x) || !n.livres.contains(x)),
                "d" => self.mortos.contains(x), "w" => self.viagens.contains(x), "q" => self.encerradas.contains(x), "p" => self.passos.contains(x),
                "b" => self.livros.contains(x), "c" => self.conquistas.contains(x), "g" => self.marcas.contains(x), "n" => self.niveis.contains_key(x), "t" => self.equipe.contains(x),
                _ => false,
            }
        })
    }
}

/// Um `.lsv` pelo cabeçalho, sem abrir o que pesa.
#[derive(Clone)]
struct Resumo { arq: PathBuf, campanha: String, nome: String, quando: u64, jogado: u32, niveis: Vec<String> }
#[derive(Default)]
struct Memoria { resumos: HashMap<PathBuf, (SystemTime, Option<Resumo>)>, lidos: HashMap<String, (PathBuf, u64, Personagem)> }
static MEMORIA: Mutex<Option<Memoria>> = Mutex::new(None);

pub fn achar() -> R<PathBuf> {
    let d = crate::sistema::pasta(1086940, Pasta::Local)?.join("Larian Studios/Baldur's Gate 3/PlayerProfiles");
    let d: PathBuf = d.components().collect();
    if saves(&d).is_empty() { Err(tr("Não achei saves do Baldur's Gate 3 neste usuário.").into()) } else { Ok(d) }
}
fn saves(d: &Path) -> Vec<(PathBuf, SystemTime)> {
    let sub = |d: PathBuf| fs::read_dir(d).into_iter().flatten().flatten().map(|x| x.path());
    // A pasta de saves pode ser dada direto, nos testes.
    sub(d.to_path_buf()).map(|p| p.join("Savegames/Story")).chain(Some(d.join("Savegames/Story"))).chain(Some(d.to_path_buf()))
        .flat_map(sub).flat_map(sub).filter(|f| f.extension().is_some_and(|e| e.eq_ignore_ascii_case("lsv")))
        .filter_map(|f| { let t = fs::metadata(&f).ok()?.modified().ok()?; Some((f, t)) }).collect()
}
/// O save mais novo: é ele que diz quando reler.
pub fn recente(d: &Path) -> Option<PathBuf> { saves(d).into_iter().max_by_key(|x| x.1).map(|x| x.0) }

fn resumo(arq: &Path) -> Option<Resumo> {
    let p = Pak::abrir(arq)?;
    let m = Lsf::ler(&p.ler("meta.lsf")?)?;
    let m = m.todos().find(|n| n.v("GameSessionID").is_some())?;
    Some(Resumo { arq: arq.into(), campanha: m.s("GameSessionID")?, nome: m.s("LeaderName").unwrap_or_default(), quando: m.n("SaveTime")? as u64, jogado: m.n("TimeStamp").unwrap_or(0.0) as u32,
        niveis: p.nomes().filter_map(|n| n.strip_prefix("LevelCache/")?.strip_suffix(".lsf")).map(String::from).collect() })
}

/// Pasta em que o tracker guarda os níveis já vistos de cada campanha.
fn guardados(campanha: &str) -> Option<PathBuf> { Some(std::env::current_exe().ok()?.parent()?.join("dados/campanhas-bg3").join(campanha)) }
fn abre(f: &Path) -> Option<Nivel> {
    let t = fs::read_to_string(f).ok()?;
    let mut l = t.lines();
    let (v, q) = l.next()?.split_once(' ')?;
    if v.parse() != Ok(FORMATO) { return None; }
    let mut n = Nivel { quando: q.parse().ok()?, ..Default::default() };
    for x in l { let (t, k) = x.split_once(' ')?; match t { "l" => &mut n.livres, "a" => &mut n.abertos, _ => &mut n.viagens }.insert(k.into()); }
    Some(n)
}
fn grava(f: &Path, n: &Nivel) {
    let mut t = format!("{FORMATO} {}\n", n.quando);
    for (c, s) in [("l", &n.livres), ("a", &n.abertos), ("v", &n.viagens)] { let mut s: Vec<_> = s.iter().collect(); s.sort(); for x in s { t += &format!("{c} {x}\n"); } }
    if let Some(d) = f.parent() { let _ = fs::create_dir_all(d); }
    crate::tracker::write(f, t);
}

/// Itens de um arquivo do save: os que seguem no lugar, os recipientes abertos e os do grupo.
struct Itens { livres: HashSet<String>, abertos: HashSet<String>, grupo: Vec<[String; 3]> }
fn itens(b: &[u8]) -> Option<(Itens, Lsf)> {
    let l = Lsf::ler(b)?;
    let mut s = Itens { livres: HashSet::new(), abertos: HashSet::new(), grupo: vec![] };
    {
        let na = l.raiz("NewAge")?.v("NewAge")?;
        let e = Entidades::ler(na.b)?;
        let dentro: HashMap<_, _> = e.de("inventory.v0.Member").filter_map(|(g, d)| Some((g, d.aponta(0)?.entidade(0)?))).collect();
        let dono: HashMap<_, _> = e.de("inventory.v1.IsOwned").filter_map(|(g, d)| Some((g, d.entidade(0)?))).collect();
        let grupo: HashSet<_> = e.de("party.v0.Member").map(|x| x.0).collect();
        let aberto: HashSet<String> = e.de("item.v0.HasOpened").map(|x| lsf::guid(&x.0)).collect();
        let fab = l.raizes().find(|r| r.nome() == "Items").and_then(|r| r.filho("ItemFactory"))?;
        let quem: Vec<_> = fab.filho("Creators")?.filhos().map(|c| (c.s("Entity").unwrap_or_default(), c.s("TemplateID").unwrap_or_default(), c.n("TemplateType").unwrap_or(0.0) as u32)).collect();
        let dados: Vec<_> = fab.filho("Items")?.filhos().collect();
        let modelo: HashMap<&str, &str> = quem.iter().map(|q| (q.0.as_str(), q.1.as_str())).collect();
        let carregado: HashMap<String, bool> = dentro.keys().map(|g| {
            let (mut x, mut meu) = (*g, false);
            for _ in 0..12 { let Some(d) = dentro.get(&x).and_then(|i| dono.get(i)) else { break }; x = *d; meu |= grupo.contains(&x) || modelo.get(lsf::guid(&x).as_str()) == Some(&BAU); }
            (lsf::guid(g), meu)
        }).collect();
        for (i, (ent, id, tipo)) in quem.iter().enumerate() {
            let c = carregado.get(ent);
            // Objetos do cenário são 1 (global) e 2 (do nível). Dentro de um inventário, alguém já pegou.
            if matches!(tipo, 1 | 2) && c.is_none() { s.livres.insert(id.clone()); }
            if aberto.contains(ent) { s.abertos.insert(id.clone()); }
            if c == Some(&true) { let d = dados.get(i); s.grupo.push([id.clone(), d.and_then(|d| d.s("CurrentTemplate")).unwrap_or_default(), d.and_then(|d| d.s("Stats")).unwrap_or_default()]); }
        }
    }
    Some((s, l))
}

/// O nome de uma regra é `Nome_guid`: separa os dois.
fn parte(t: &str) -> (&str, &str) { match t.len().checked_sub(37).and_then(|i| Some((t.get(..i)?, t.get(i + 1..)?))) { Some((n, g)) if g.matches('-').count() == 4 => (n, g), _ => (t, t) } }
const BANCOS: [&str; 10] = ["DB_State_Current", "DB_PartOfTheTeam", "DB_Dead", "DB_WaypointUnlocked", "DB_Achievements_Completed", "DB_Achievements_Progress", "DB_Achievements_Progress_User", "DB_Achievements_Progress_Character", "DB_Achievements_BG3_Quest43_BookRead", "DB_GlobalFlag"];
fn historia(p: &Pak, tudo: bool) -> Option<Historia> { Historia::ler(&p.ler("StorySave.bin")?, |n| if tudo { BANCOS.contains(&n) || n.starts_with("DB_Achievements") } else { n == "DB_WaypointUnlocked" }) }
fn viagens(h: &Historia) -> HashSet<String> { h.fatos("DB_WaypointUnlocked").filter_map(|f| f.first().cloned()).collect() }

/// Conquistas que o jogo deixou de permitir nesta campanha, pelas regras dele.
const PERDIDAS: [(&str, &str); 8] = [("BG3_Quest24", "DB_Achievements_BG3_Quest24_Failed"), ("BG3_Quest16", "DB_Achievements_BG3_Quest16_AchievementBlocked"), ("BG3_Quest32", "DB_Achievements_BG3_Quest32_AchievementBlocked"), ("BG3_Quest33", "DB_Achievements_BG3_Quest33_AchievementBlocked"),
    ("BG3_Quest34", "DB_Achievements_BG3_Quest34_AchievementBlocked"), ("BG3_Quest35", "DB_Achievements_BG3_Quest35_AchievementBlocked"), ("BG3_Quest36", "DB_Achievements_BG3_Quest36_AchievementBlocked"), ("BG3_Quest37", "DB_Achievements_BG3_Quest37_AchievementBlocked")];
/// Estas o jogo só permite enquanto a regra existir: a dificuldade é escolhida no começo.
const POSSIVEIS: [(&str, &str); 2] = [("BG3_Quest53", "DB_Achievements_BG3_Quest53_AchievementPossible"), ("BG3_Quest54", "DB_Achievements_BG3_Quest54_AchievementPossible")];

fn campanha(novo: &Resumo, todos: &[Resumo]) -> Option<Personagem> {
    let p = Pak::abrir(&novo.arq)?;
    let (globais, hist, info) = std::thread::scope(|s| {
        let a = s.spawn(|| itens(&p.ler("Globals.lsf")?));
        let b = s.spawn(|| historia(&p, true));
        let c = p.ler("SaveInfo.json").and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok()).unwrap_or_default();
        (a.join().ok().flatten(), b.join().ok().flatten(), c)
    });
    let ((g, l), h) = (globais?, hist?);
    let mut s = Sinais { livres: g.livres, viagens: viagens(&h), ..Default::default() };
    let estados: HashSet<(String, String)> = h.fatos("DB_State_Current").filter_map(|f| Some((parte(f.first()?).1.into(), f.get(2)?.clone()))).collect();

    // Cada nível vem do save mais novo que ainda o tem, ou do que já foi guardado dele.
    let mut fonte: BTreeMap<&str, &Resumo> = BTreeMap::new();
    for r in todos { for n in &r.niveis { let e = fonte.entry(n).or_insert(r); if r.quando > e.quando { *e = r; } } }
    let pasta = guardados(&novo.campanha);
    let antigos: Vec<(String, Nivel)> = pasta.iter().flat_map(|d| fs::read_dir(d).into_iter().flatten().flatten()).filter_map(|f| Some((f.path().file_stem()?.to_str()?.to_string(), abre(&f.path())?))).collect();
    let mut niveis: HashMap<String, Nivel> = antigos.into_iter().collect();
    let faltam: Vec<(&str, &Resumo)> = fonte.into_iter().filter(|(n, r)| niveis.get(*n).is_none_or(|a| a.quando < r.quando)).collect();
    let lidos: Vec<(String, Nivel)> = std::thread::scope(|e| {
        let v: Vec<_> = faltam.iter().map(|(n, r)| e.spawn(move || {
            let p = Pak::abrir(&r.arq)?;
            let (i, _) = itens(&p.ler(&format!("LevelCache/{n}.lsf"))?)?;
            Some((n.to_string(), Nivel { quando: r.quando, livres: i.livres, abertos: i.abertos, viagens: historia(&p, false).map(|h| viagens(&h)).unwrap_or_default() }))
        })).collect();
        v.into_iter().filter_map(|t| t.join().ok().flatten()).collect()
    });
    for (n, mut v) in lidos {
        // O jogo esquece os pontos de viagem do ato anterior.
        if let Some(a) = niveis.get(&n) { v.viagens.extend(a.viagens.iter().cloned()); }
        if let Some(d) = &pasta { grava(&d.join(format!("{n}.txt")), &v); }
        niveis.insert(n, v);
    }
    for n in niveis.values() { s.viagens.extend(n.viagens.iter().cloned()); }
    s.niveis = niveis;

    for f in h.fatos("DB_Dead") { if let Some(x) = f.first() { s.mortos.insert(parte(x).1.into()); } }
    // Ansur já começa morto: só conta depois de lutar.
    if !estados.contains(&(ANSUR.into(), "DeadAgain".into())) { s.mortos.remove(ANSUR); }
    for f in h.fatos("DB_PartOfTheTeam") { if let Some(x) = f.first() { s.equipe.insert(parte(x).1.into()); } }
    for f in h.fatos("DB_GlobalFlag") { if let Some(x) = f.first() { s.marcas.insert(parte(x).0.into()); } }
    for f in h.fatos("DB_Achievements_BG3_Quest43_BookRead") { if let Some(x) = f.get(1) { s.livros.insert(x.clone()); } }
    for f in h.fatos("DB_Achievements_Completed") { if let Some(x) = f.first() { s.conquistas.insert(x.clone()); } }
    if let Some(j) = l.raiz("Journal") {
        for q in j.filho("QuestCategories").into_iter().flat_map(|c| c.filhos()) { if q.s("CategoryID").as_deref() == Some("CompletedQuests") && let Some(i) = q.s("QuestID") { s.encerradas.insert(i); } }
        for q in j.filho("Quests").into_iter().flat_map(|q| q.filhos()).flat_map(|q| q.filhos()) {
            let Some(id) = q.s("MapKey") else { continue };
            for x in q.filho("MapValue").into_iter().flat_map(|v| v.filhos()).flat_map(|v| v.varios("QuestUnlockedSteps")).filter_map(|x| x.s("QuestUnlockedSteps")) { s.passos.insert(format!("{id}/{x}")); }
        }
    }
    let mut metas: BTreeMap<String, u32> = BTreeMap::new();
    for (b, c) in [("DB_Achievements_Progress", 1), ("DB_Achievements_Progress_User", 1), ("DB_Achievements_Progress_Character", 1)] {
        for f in h.fatos(b) { if let (Some(a), Some(n)) = (f.first(), f.get(c).and_then(|n| n.parse().ok())) { let e = metas.entry(a.clone()).or_insert(0); *e = (*e).max(n); } }
    }
    // Metas ainda sem nenhum avanço também aparecem.
    for f in h.fatos("DB_Achievements") { if let Some(a) = f.first() { metas.entry(a.clone()).or_insert(0); } }
    // A dos livros só conta aqui o que foi lido de fato.
    metas.insert("BG3_Quest43".into(), s.livros.len() as u32);
    metas.insert("BG3_Quest44".into(), h.fatos("DB_Achievements_BG3_Quest44_KilledWhileDrunk").count() as u32);
    let metas = metas.into_iter().filter_map(|(k, n)| { let m = h.fatos("DB_Achievements").find(|f| f.first() == Some(&k)).and_then(|f| f.get(1)?.parse::<u32>().ok())?; (m > 1).then_some((k, [n.min(m), m])) }).collect();
    let possivel = |b: &str| h.fatos(b).next().is_some();
    let perdidas = PERDIDAS.iter().filter(|(_, b)| possivel(b)).chain(POSSIVEIS.iter().filter(|(_, b)| !possivel(b))).map(|x| x.0).filter(|k| !s.conquistas.contains(*k)).map(String::from).collect();

    s.meus = g.grupo.iter().map(|i| i[0].clone()).collect();
    let mut itens: Vec<String> = g.grupo.into_iter().flatten().filter(|x| !x.is_empty()).collect();
    itens.sort(); itens.dedup();
    let lider = &info["Active Party"]["Characters"][0];
    let nivel_atual = info["Current Level"].as_str().unwrap_or("");
    let pos: Vec<f64> = lider["Position"].as_array().into_iter().flatten().filter_map(|x| x.as_f64()).collect();
    Some(Personagem {
        chave: novo.campanha.clone(), nome: novo.nome.clone(), nivel: lider["Level"].as_u64().unwrap_or(0) as u32, segundos: novo.jogado, recente: novo.quando,
        lugar: vec![lider["Subregion"].as_str().unwrap_or("").into(), nivel_atual.into()],
        onde: (pos.len() == 3).then(|| serde_json::json!([nivel_atual, [pos[0], pos[1], pos[2], 0]])),
        campanha: Some(s.conquistas.iter().cloned().collect()), metas, perdidas, itens, sinais: Some(Arc::new(s)), ..Default::default()
    })
}

pub fn ler(d: &Path) -> R<Vec<Personagem>> {
    let arqs = saves(d);
    let mut guarda = MEMORIA.lock().unwrap_or_else(|e| e.into_inner());
    let m = guarda.get_or_insert_with(Memoria::default);
    m.resumos.retain(|k, _| arqs.iter().any(|a| a.0 == *k));
    for (f, t) in &arqs {
        if m.resumos.get(f).is_some_and(|r| r.0 == *t) { continue; }
        // Save pela metade, com o jogo gravando agora: fica para a próxima volta.
        match resumo(f) { Some(r) => { m.resumos.insert(f.clone(), (*t, Some(r))); } None => super::PELA_METADE.store(true, Relaxed) }
    }
    let mut por: BTreeMap<String, Vec<Resumo>> = BTreeMap::new();
    for r in m.resumos.values().filter_map(|r| r.1.clone()) { por.entry(r.campanha.clone()).or_default().push(r); }
    let mut v = vec![];
    for (k, mut l) in por {
        l.sort_by_key(|r| std::cmp::Reverse(r.quando));
        // Um save que não abre não derruba a campanha: vale o anterior.
        for r in l.iter().take(3) {
            if let Some(x) = m.lidos.get(&k).filter(|x| x.0 == r.arq && x.1 == r.quando) { v.push(x.2.clone()); break; }
            if let Some(p) = campanha(r, &l) { m.lidos.insert(k.clone(), (r.arq.clone(), r.quando, p.clone())); v.push(p); break; }
            super::PELA_METADE.store(true, Relaxed);
        }
    }
    if v.is_empty() { return Err(tr("Não consegui ler os saves do Baldur's Gate 3.").into()); }
    Ok(v)
}
