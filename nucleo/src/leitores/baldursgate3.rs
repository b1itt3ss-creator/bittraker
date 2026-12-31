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
#[derive(Default, Clone)]
pub struct Sinais { niveis: HashMap<String, Nivel>, livres: HashSet<String>, meus: HashSet<String>, mortos: HashSet<String>, viagens: HashSet<String>, encerradas: HashSet<String>, passos: HashSet<String>, livros: HashSet<String>, conquistas: HashSet<String>, marcas: HashSet<String>, equipe: HashSet<String> }
impl Responde for Sinais {
    /// `nivel` é onde o objeto mora: sem ter passado por lá, ele não foi pego.
    fn tem(&self, chave: &str, nivel: &str) -> bool {
        // Livro do mapa (`b:texto|i:objeto`): ler no lugar não é pegar, e só o objeto conta.
        let chave = chave.split_once('|').filter(|(a, b)| a.starts_with("b:") && b.starts_with("i:")).map_or(chave, |x| x.1);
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
struct Itens { livres: HashSet<String>, abertos: HashSet<String>, grupo: Vec<[String; 3]>, /** O nome que cada objeto do cenário tem no jogo aberto e o que usamos. */ nomes: Vec<(String, String)> }
fn itens(b: &[u8]) -> Option<(Itens, Lsf)> {
    let l = Lsf::ler(b)?;
    let mut s = Itens { livres: HashSet::new(), abertos: HashSet::new(), grupo: vec![], nomes: vec![] };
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
            if matches!(tipo, 1 | 2) { s.nomes.push((ent.clone(), id.clone())); }
            if aberto.contains(ent) { s.abertos.insert(id.clone()); }
            if c == Some(&true) { let d = dados.get(i); s.grupo.push([id.clone(), d.and_then(|d| d.s("CurrentTemplate")).unwrap_or_default(), d.and_then(|d| d.s("Stats")).unwrap_or_default()]); }
        }
    }
    Some((s, l))
}

/// O nome de uma regra é `Nome_guid`: separa os dois.
fn parte(t: &str) -> (&str, &str) { match t.len().checked_sub(37).and_then(|i| Some((t.get(..i)?, t.get(i + 1..)?))) { Some((n, g)) if g.matches('-').count() == 4 => (n, g), _ => (t, t) } }
const BANCOS: [&str; 11] = ["DB_State_Current", "DB_PartOfTheTeam", "DB_Dead", "DB_WaypointUnlocked", "DB_Achievements_Completed", "DB_Achievements_Progress", "DB_Achievements_Progress_User", "DB_Achievements_Progress_Character", "DB_Achievements_BG3_Quest43_BookRead", "DB_GlobalFlag", "DB_Avatars"];
fn historia(p: &Pak, tudo: bool) -> Option<Historia> { Historia::ler(&p.ler("StorySave.bin")?, |n| if tudo { BANCOS.contains(&n) || n.starts_with("DB_Achievements") } else { n == "DB_WaypointUnlocked" }) }
fn viagens(h: &Historia) -> HashSet<String> { h.fatos("DB_WaypointUnlocked").filter_map(|f| f.first().cloned()).collect() }

/// Conquistas que o jogo deixou de permitir nesta campanha, pelas regras dele.
const PERDIDAS: [(&str, &str); 8] = [("BG3_Quest24", "DB_Achievements_BG3_Quest24_Failed"), ("BG3_Quest16", "DB_Achievements_BG3_Quest16_AchievementBlocked"), ("BG3_Quest32", "DB_Achievements_BG3_Quest32_AchievementBlocked"), ("BG3_Quest33", "DB_Achievements_BG3_Quest33_AchievementBlocked"),
    ("BG3_Quest34", "DB_Achievements_BG3_Quest34_AchievementBlocked"), ("BG3_Quest35", "DB_Achievements_BG3_Quest35_AchievementBlocked"), ("BG3_Quest36", "DB_Achievements_BG3_Quest36_AchievementBlocked"), ("BG3_Quest37", "DB_Achievements_BG3_Quest37_AchievementBlocked")];
/// Estas o jogo só permite enquanto a regra existir: a dificuldade é escolhida no começo.
const POSSIVEIS: [(&str, &str); 2] = [("BG3_Quest53", "DB_Achievements_BG3_Quest53_AchievementPossible"), ("BG3_Quest54", "DB_Achievements_BG3_Quest54_AchievementPossible")];

type Contas = (BTreeMap<String, [u32; 2]>, Vec<String>);
/// O que a história diz, no lugar do que já havia: mortos, equipe, marcas, livros e conquistas, com as metas e as perdidas.
fn conta(h: &Historia, s: &mut Sinais) -> Contas {
    for x in [&mut s.mortos, &mut s.equipe, &mut s.marcas, &mut s.livros, &mut s.conquistas] { x.clear(); }
    let estados: HashSet<(String, String)> = h.fatos("DB_State_Current").filter_map(|f| Some((parte(f.first()?).1.into(), f.get(2)?.clone()))).collect();
    for f in h.fatos("DB_Dead") { if let Some(x) = f.first() { s.mortos.insert(parte(x).1.into()); } }
    // Ansur já começa morto: só conta depois de lutar.
    if !estados.contains(&(ANSUR.into(), "DeadAgain".into())) { s.mortos.remove(ANSUR); }
    for f in h.fatos("DB_PartOfTheTeam") { if let Some(x) = f.first() { s.equipe.insert(parte(x).1.into()); } }
    for f in h.fatos("DB_GlobalFlag") { if let Some(x) = f.first() { s.marcas.insert(parte(x).0.into()); } }
    for f in h.fatos("DB_Achievements_BG3_Quest43_BookRead") { if let Some(x) = f.get(1) { s.livros.insert(x.clone()); } }
    for f in h.fatos("DB_Achievements_Completed") { if let Some(x) = f.first() { s.conquistas.insert(x.clone()); } }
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
    (metas, perdidas)
}

/// A campanha como o último save a deixou, para somar o que o jogo aberto diz.
struct Aberta { p: Personagem, s: Arc<Sinais>, avatares: HashSet<String>, /** Nível (vazio: os que valem em todos) e os nomes dos objetos dele. */ nomes: Vec<(String, Vec<(String, String)>)> }
static ABERTAS: Mutex<Vec<Aberta>> = Mutex::new(Vec::new());
/// Os itens do jogo aberto, por cima dos do save: 16 bytes do nome e o estado, 1 dentro de um inventário e 2 já aberto.
fn itens_vivos(b: &[u8], a: &Aberta, s: &mut Sinais) {
    if b.is_empty() || b.len() % 17 != 0 { return; }
    let agora: HashMap<String, u8> = b.chunks_exact(17).map(|x| (lsf::guid(&x[..16]), x[16])).collect();
    for (nivel, nomes) in &a.nomes {
        // Outro nível, ou este ainda carregando: quase todo objeto que o save tem precisa estar lá.
        if nomes.is_empty() || nomes.iter().filter(|n| agora.contains_key(&n.0)).count() * 10 < nomes.len() * 9 { continue; }
        let mut n = if nivel.is_empty() { Nivel::default() } else { let Some(n) = s.niveis.remove(nivel) else { continue }; n };
        let livres = if nivel.is_empty() { &mut s.livres } else { &mut n.livres };
        for (e, id) in nomes {
            let x = agora.get(e);
            // Sem ele no jogo: foi juntado a outro na mochila, ou destruído.
            if x.is_none_or(|x| x & 1 != 0) { livres.remove(id); } else { livres.insert(id.clone()); s.meus.remove(id); }
            match x { Some(x) if x & 2 != 0 => { n.abertos.insert(id.clone()); } Some(_) => { n.abertos.remove(id); } None => {} }
        }
        if !nivel.is_empty() { s.niveis.insert(nivel.clone(), n); }
    }
}
/// O que o overlay leu do jogo aberto (ver `overlay/src/osiris.rs`): da história, um fato por linha; depois de um zero, os itens. Os passos do diário não estão lá, e ficam os do save.
/// O que a história diz vale no lugar do save: quem volta a um save antigo vê o que ainda falta nele.
pub fn vivo(b: &[u8]) -> Option<Personagem> {
    let (b, itens) = b.iter().position(|c| *c == 0).map_or((b, &[][..]), |i| (&b[..i], &b[i + 1..]));
    let h = Historia::de(std::str::from_utf8(b).ok()?.lines().filter_map(|l| { let mut c = l.split('\t'); Some((c.next()?, c.map(String::from).collect())) }));
    let avatares: HashSet<String> = h.fatos("DB_Avatars").filter_map(|f| f.first().cloned()).collect();
    let marcas: HashSet<&str> = h.fatos("DB_GlobalFlag").filter_map(|f| Some(parte(f.first()?).0)).collect();
    let g = ABERTAS.lock().unwrap_or_else(|e| e.into_inner());
    // O personagem criado tem um número só dele. Os prontos (`S_…`) se repetem entre campanhas: aí o jogo aberto tem de conter quase tudo o que o save já marcou.
    let mesma = |a: &&Aberta| !avatares.is_empty() && a.avatares == avatares && (avatares.iter().any(|x| !x.starts_with("S_")) || a.s.marcas.iter().filter(|m| marcas.contains(m.as_str())).count() * 10 >= a.s.marcas.len() * 9);
    let a = g.iter().filter(mesma).max_by_key(|a| a.p.recente)?;
    let (mut p, mut s) = (a.p.clone(), (*a.s).clone());
    let (metas, perdidas) = conta(&h, &mut s);
    s.viagens.extend(viagens(&h));
    itens_vivos(itens, a, &mut s);
    s.encerradas = h.fatos("DB_QuestIsClosed").filter_map(|f| f.first().cloned()).collect();
    p.campanha = Some(s.conquistas.iter().cloned().collect());
    (p.metas, p.perdidas) = (metas, perdidas);
    p.sinais = Some(Arc::new(s));
    Some(p)
}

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

    // Cada nível vem do save mais novo que ainda o tem, ou do que já foi guardado dele.
    let mut fonte: BTreeMap<&str, &Resumo> = BTreeMap::new();
    for r in todos { for n in &r.niveis { let e = fonte.entry(n).or_insert(r); if r.quando > e.quando { *e = r; } } }
    let pasta = guardados(&novo.campanha);
    let antigos: Vec<(String, Nivel)> = pasta.iter().flat_map(|d| fs::read_dir(d).into_iter().flatten().flatten()).filter_map(|f| Some((f.path().file_stem()?.to_str()?.to_string(), abre(&f.path())?))).collect();
    let mut niveis: HashMap<String, Nivel> = antigos.into_iter().collect();
    // O nível em que se está é lido sempre: os nomes dele não ficam guardados.
    let faltam: Vec<(&str, &Resumo)> = fonte.into_iter().filter(|(n, r)| r.arq == novo.arq || niveis.get(*n).is_none_or(|a| a.quando < r.quando)).collect();
    let lidos: Vec<(String, Nivel, Vec<(String, String)>)> = std::thread::scope(|e| {
        let v: Vec<_> = faltam.iter().map(|(n, r)| e.spawn(move || {
            let p = Pak::abrir(&r.arq)?;
            let (i, _) = itens(&p.ler(&format!("LevelCache/{n}.lsf"))?)?;
            Some((n.to_string(), Nivel { quando: r.quando, livres: i.livres, abertos: i.abertos, viagens: historia(&p, false).map(|h| viagens(&h)).unwrap_or_default() }, i.nomes))
        })).collect();
        v.into_iter().filter_map(|t| t.join().ok().flatten()).collect()
    });
    let mut nomes = vec![(String::new(), g.nomes)];
    for (n, mut v, i) in lidos {
        if novo.niveis.contains(&n) { nomes.push((n.clone(), i)); }
        // O jogo esquece os pontos de viagem do ato anterior.
        if let Some(a) = niveis.get(&n) { v.viagens.extend(a.viagens.iter().cloned()); }
        if let Some(d) = &pasta { grava(&d.join(format!("{n}.txt")), &v); }
        niveis.insert(n, v);
    }
    for n in niveis.values() { s.viagens.extend(n.viagens.iter().cloned()); }
    s.niveis = niveis;

    if let Some(j) = l.raiz("Journal") {
        for q in j.filho("QuestCategories").into_iter().flat_map(|c| c.filhos()) { if q.s("CategoryID").as_deref() == Some("CompletedQuests") && let Some(i) = q.s("QuestID") { s.encerradas.insert(i); } }
        for q in j.filho("Quests").into_iter().flat_map(|q| q.filhos()).flat_map(|q| q.filhos()) {
            let Some(id) = q.s("MapKey") else { continue };
            for x in q.filho("MapValue").into_iter().flat_map(|v| v.filhos()).flat_map(|v| v.varios("QuestUnlockedSteps")).filter_map(|x| x.s("QuestUnlockedSteps")) { s.passos.insert(format!("{id}/{x}")); }
        }
    }
    let (metas, perdidas) = conta(&h, &mut s);
    let avatares = h.fatos("DB_Avatars").filter_map(|f| f.first().cloned()).collect();

    s.meus = g.grupo.iter().map(|i| i[0].clone()).collect();
    let mut itens: Vec<String> = g.grupo.into_iter().flatten().filter(|x| !x.is_empty()).collect();
    itens.sort(); itens.dedup();
    let lider = &info["Active Party"]["Characters"][0];
    let nivel_atual = info["Current Level"].as_str().unwrap_or("");
    let pos: Vec<f64> = lider["Position"].as_array().into_iter().flatten().filter_map(|x| x.as_f64()).collect();
    let s = Arc::new(s);
    let p = Personagem {
        chave: novo.campanha.clone(), nome: novo.nome.clone(), nivel: lider["Level"].as_u64().unwrap_or(0) as u32, segundos: novo.jogado, recente: novo.quando,
        lugar: vec![lider["Subregion"].as_str().unwrap_or("").into(), nivel_atual.into()],
        onde: (pos.len() == 3).then(|| serde_json::json!([nivel_atual, [pos[0], pos[1], pos[2], 0]])),
        campanha: Some(s.conquistas.iter().cloned().collect()), metas, perdidas, itens, sinais: Some(s.clone()), ..Default::default()
    };
    let mut g = ABERTAS.lock().unwrap_or_else(|e| e.into_inner());
    g.retain(|a| a.p.chave != p.chave);
    g.push(Aberta { p: p.clone(), s, avatares, nomes });
    Some(p)
}

pub fn ler(d: &Path) -> R<Vec<Personagem>> {
    let arqs = saves(d);
    let mut guarda = MEMORIA.lock().unwrap_or_else(|e| e.into_inner());
    let m = guarda.get_or_insert_with(Memoria::default);
    m.resumos.retain(|k, _| arqs.iter().any(|a| a.0 == *k));
    for (f, t) in &arqs {
        if m.resumos.get(f).is_some_and(|r| r.0 == *t) { continue; }
        // Save pela metade, com o jogo gravando agora: fica para a próxima volta.
        match resumo(f) { Some(r) => { m.resumos.insert(f.clone(), (*t, Some(r))); } None => super::PELA_METADE.set(true) }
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
            super::PELA_METADE.set(true);
        }
    }
    if v.is_empty() { return Err(tr("Não consegui ler os saves do Baldur's Gate 3.").into()); }
    Ok(v)
}

#[cfg(test)]
mod testes {
    use super::*;
    const EU: &str = "Elves_Female_High_Player_50d57b62-5680-40ea-93be-f428af83daae";
    fn poe(chave: &str, avatar: &str) {
        let s = Arc::new(Sinais { meus: ["item".to_string()].into(), passos: ["DEN_X/A".to_string()].into(), mortos: ["velho".to_string()].into(), marcas: (0..10).map(|i| format!("M{i}")).collect(), viagens: ["WAYP_A".to_string()].into(), ..Default::default() });
        ABERTAS.lock().unwrap().push(Aberta { p: Personagem { chave: chave.into(), ..Default::default() }, s, avatares: [avatar.to_string()].into(), nomes: vec![] });
    }
    /// A história do jogo aberto vale no lugar da do save; o que ela não tem fica como o save deixou.
    #[test]
    fn jogo_aberto() {
        poe("criada", EU); poe("pronta", "S_Player_Gale_ad9af97d-75da-406a-ae13-7071c563f604");
        let p = vivo(format!("DB_Avatars\t{EU}\nDB_Dead\tS_GOB_Chefe_11337af0-6a57-426b-a820-c4b00923dd54\nDB_QuestIsClosed\tDEN_X\nDB_WaypointUnlocked\tWAYP_B\t{EU}\nDB_Achievements\tBG3_Quest43\t100\nDB_Achievements_BG3_Quest43_BookRead\tu\tLivro\nDB_Achievements_Completed\tBG3_Quest01\t{EU}").as_bytes()).unwrap();
        let t = |c: &str| p.sinais.as_ref().unwrap().tem(c, "");
        assert_eq!((p.chave.as_str(), p.metas["BG3_Quest43"], p.campanha.clone().unwrap()), ("criada", [1, 100], vec!["BG3_Quest01".to_string()]));
        assert!(["d:11337af0-6a57-426b-a820-c4b00923dd54", "q:DEN_X", "w:WAYP_A", "w:WAYP_B", "b:Livro", "c:BG3_Quest01", "i:item", "p:DEN_X/A"].iter().all(|c| t(c)) && !t("d:velho"));
        // Outra partida com o mesmo personagem pronto, ou de alguém sem save aqui: nada muda.
        let gale = |n: usize| format!("DB_Avatars\tS_Player_Gale_ad9af97d-75da-406a-ae13-7071c563f604{}", (0..n).map(|i| format!("\nDB_GlobalFlag\tM{i}")).collect::<String>());
        assert!(vivo(gale(3).as_bytes()).is_none() && vivo(gale(9).as_bytes()).is_some() && vivo(b"DB_Avatars\toutro").is_none() && vivo(b"").is_none());
    }
    #[test]
    fn ler_nao_e_pegar() {
        let n = Nivel { livres: ["mesa".to_string()].into(), ..Default::default() };
        let s = Sinais { niveis: [("N".to_string(), n)].into(), livros: ["Texto".to_string()].into(), ..Default::default() };
        assert!(!s.tem("b:Texto|i:mesa", "N") && s.tem("b:Texto|i:levado", "N") && s.tem("b:Texto", "N") && s.tem("g:x|b:Texto", "N"));
    }
    /// Pego, aberto e devolvido valem na hora; com o nível pela metade, fica o que o save disse.
    #[test]
    fn itens_do_jogo_aberto() {
        let g = |i: u8| { let mut b = [i; 16]; b[0] = 200; b };
        let nomes: Vec<(String, String)> = (0..20).map(|i| (lsf::guid(&g(i)), format!("o{i}"))).collect();
        let n = Nivel { livres: (1..20).map(|i| format!("o{i}")).collect(), ..Default::default() };
        let s = Arc::new(Sinais { niveis: [("N".to_string(), n)].into(), meus: ["o0".to_string()].into(), ..Default::default() });
        let a = Aberta { p: Personagem::default(), s: s.clone(), avatares: HashSet::new(), nomes: vec![(String::new(), vec![]), ("N".into(), nomes)] };
        let le = |v: &[(u8, u8)]| { let mut s = (*s).clone(); itens_vivos(&v.iter().flat_map(|(i, e)| g(*i).into_iter().chain([*e])).collect::<Vec<_>>(), &a, &mut s); s };
        // O 0 tinha sido pego no save, e a pessoa voltou a um mais antigo; o 1 foi pego, o 2 aberto e o 3 sumiu.
        let x = le(&(0..20).filter(|i| *i != 3).map(|i| (i, match i { 1 => 1, 2 => 2, _ => 0 })).collect::<Vec<_>>());
        assert!(!x.tem("i:o0", "N") && x.tem("i:o1", "N") && x.tem("o:o2", "N") && !x.tem("i:o2", "N") && x.tem("i:o3", "N") && !x.tem("i:o4", "N"));
        // Só metade carregada, ou nada.
        for y in [le(&(0..10).map(|i| (i, 1)).collect::<Vec<_>>()), le(&[])] { assert!(y.tem("i:o0", "N") && !y.tem("i:o1", "N")); }
    }
    /// Com o jogo instalado e a história do último save lida da memória: `BG3_VIVO=arquivo cargo test -p nucleo memoria_igual -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn memoria_igual_ao_save() {
        let v = ler(&achar().unwrap()).unwrap();
        let b = fs::read(std::env::var("BG3_VIVO").unwrap()).unwrap();
        let t = std::time::Instant::now();
        let p = vivo(&b).unwrap();
        let s = v.iter().find(|x| x.chave == p.chave).unwrap();
        println!("{} em {:?}, metas {}, conquistas {}", p.nome, t.elapsed(), p.metas.len(), p.campanha.as_ref().unwrap().len());
        let m: serde_json::Value = serde_json::from_slice(&fs::read("../app/dados/baldursgate3/mundo.json").unwrap()).unwrap();
        let (mut sim, mut nao) = (0, vec![]);
        for (i, c) in m["chaves"].as_array().unwrap().iter().enumerate() { let (k, n) = (c.as_str().unwrap(), m["niveis"][m["nivel_da_chave"][i].as_u64().unwrap() as usize].as_str().unwrap()); let (a, b) = (s.sinais.as_ref().unwrap().tem(k, n), p.sinais.as_ref().unwrap().tem(k, n)); if a != b { nao.push(k); } else if a { sim += 1; } }
        println!("pontos feitos nos dois {sim}, diferentes {nao:?}");
        let ordem = |p: &Personagem| { let mut c = p.campanha.clone().unwrap(); c.sort(); c };
        assert!(nao.is_empty() && p.metas == s.metas && p.perdidas == s.perdidas && ordem(&p) == ordem(s));
    }
}
