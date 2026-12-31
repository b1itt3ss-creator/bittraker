//! Saves do Abiotic Factor. Cada mundo vira um "personagem": o progresso da história é do mundo; receitas, e-mails e compêndio são de quem joga.
use crate::sistema::Pasta;
use super::{Personagem, Responde};
use idioma::tr;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

type R<T> = Result<T, String>;
/// O que o mundo e o personagem já fizeram: `w:` marco, `a:` objeto do nível, `t:` gatilho, `e:` e-mail, `c:` compêndio, `j:` diário, `f:` peixe, `r:` receita, `m:` mapa, `i:` item, `k:bicho/n` mortes.
/// Tudo em minúsculas: o jogo não diferencia e grava o mesmo nome das duas formas.
#[derive(Default, Clone)]
pub struct Sinais { feitos: HashSet<String>, mortes: HashMap<String, u32> }
impl Responde for Sinais {
    fn tem(&self, chave: &str, _: &str) -> bool {
        let chave = &*chave.to_lowercase();
        chave.split('|').any(|c| match c.strip_prefix("k:").and_then(|c| c.rsplit_once('/')) {
            Some((b, n)) => self.mortes.get(b).is_some_and(|m| n.parse().is_ok_and(|n: u32| *m >= n)),
            None => c.split('&').all(|c| self.feitos.contains(c)),
        })
    }
}

/// O que se guarda de um arquivo já lido, para só reler o que mudou.
#[derive(Default, Clone)]
struct Lido { sinais: Vec<String>, v: Map<String, Value> }
type Guardado = HashMap<PathBuf, (SystemTime, Arc<Lido>)>;
static MEMORIA: Mutex<Option<Guardado>> = Mutex::new(None);
/// Os mundos como estão no save, para juntar com o que o jogo aberto diz.
static MUNDOS: Mutex<Vec<(Personagem, Arc<Sinais>)>> = Mutex::new(vec![]);

pub fn achar() -> R<PathBuf> {
    let d = crate::sistema::pasta(427410, Pasta::Local)?.join("AbioticFactor/Saved/SaveGames");
    let d: PathBuf = d.components().collect();
    if mundos(&d).is_empty() { Err(tr("Não achei saves do Abiotic Factor neste usuário.").into()) } else { Ok(d) }
}
fn sub(d: &Path) -> impl Iterator<Item = PathBuf> { fs::read_dir(d).into_iter().flatten().flatten().map(|x| x.path()) }
fn nome(p: &Path) -> &str { p.file_name().and_then(|n| n.to_str()).unwrap_or("") }
/// `(pasta da conta, pasta do mundo)`.
fn mundos(d: &Path) -> Vec<(PathBuf, PathBuf)> { sub(d).filter(|c| nome(c).parse::<u64>().is_ok()).flat_map(|c| sub(&c.join("Worlds")).filter(|m| m.join("WorldSave_Facility.sav").exists()).map(|m| (c.clone(), m)).collect::<Vec<_>>()).collect() }
fn arquivos(conta: &Path, mundo: &Path) -> Vec<PathBuf> { sub(mundo).filter(|f| nome(f).starts_with("WorldSave_") && f.extension().is_some_and(|e| e == "sav")).chain([mundo.join("PlayerData").join(format!("Player_{}.sav", nome(conta))), conta.join("PlayerStatsSave.sav")]).collect() }
fn mudou(f: &Path) -> Option<SystemTime> { fs::metadata(f).ok()?.modified().ok() }
/// O arquivo salvo por último: é ele que diz quando reler.
pub fn recente(d: &Path) -> Option<PathBuf> { mundos(d).iter().flat_map(|(c, m)| arquivos(c, m)).filter_map(|f| Some((mudou(&f)?, f))).max_by_key(|x| x.0).map(|x| x.1) }
/// A conta da Steam é a parte baixa do número da pasta.
pub fn conta(d: &Path) -> Option<u32> { let mut l: Vec<_> = mundos(d).into_iter().filter_map(|(c, m)| Some((mudou(&m.join("WorldSave_Facility.sav"))?, nome(&c).parse::<u64>().ok()?))).collect(); l.sort(); Some(l.last()?.1 as u32) }

fn texto(v: &Value) -> Option<&str> { v.as_str().or_else(|| v["RowName"].as_str()).filter(|s| !s.is_empty() && *s != "None") }
fn lista(v: &Value) -> impl Iterator<Item = &Value> { v.as_array().into_iter().flatten() }
/// `/Game/Maps/X.X:PersistentLevel.Nome` -> `X.Nome`.
fn ator(c: &str) -> Option<String> { let (n, a) = c.strip_prefix("/Game/")?.split_once(":PersistentLevel.")?; Some(format!("a:{}.{a}", n.rsplit('.').next()?)) }

fn le(f: &Path) -> R<Lido> {
    let mut v = unreal::gvas::ler(&fs::read(f).map_err(|e| e.to_string())?)?;
    let mut s: Vec<String> = vec![];
    // Em cada mapa do save, o que diz que o objeto já foi mexido.
    const FEITO: [(&str, &str); 9] = [("ResourceNodeMap", "bPickedUp"), ("CorpseMap", "bLooted"), ("SecurityDoorMap", "bOpen"), ("PortalMap", "bActive"), ("ButtonMap", "bPressedOnce"), ("DeployedObjectMap", "bFoundByPlayer"), ("NPCSpawnMap", "bHasBeenEncounteredOnce"), ("DestructibleMap", "bBroken"), ("ElevatorMap", "")];
    for (m, c) in FEITO { for x in v.get(m).into_iter().flat_map(lista) { if c.is_empty() || x[1][c] == true { s.extend(x[0].as_str().and_then(ator)); } } }
    for x in v.get("NarrativeNPCMap").into_iter().flat_map(lista) { if x[1]["NarrativeState"] == "ReturnMessagesOnly" { s.extend(x[0].as_str().and_then(ator)); } }
    for x in v.get("TriggerMap").into_iter().flat_map(lista) { s.extend(x[0].as_str().map(|t| format!("t:{t}"))); }
    for x in v.get("WorldFlags").into_iter().flat_map(lista) { s.extend(texto(x).map(|t| format!("w:{t}"))); }
    v.retain(|k, _| ["TimeOfDay", "MinutesPassed", "StoryProgressionRow", "LastPlayed", "CharacterSaveData", "Stats_Int", "Achievements"].contains(&k.as_str()));
    if let Some(c) = v.get("CharacterSaveData") {
        let o = &c["Compendium"];
        for (p, l) in [("r", &c["RecipesUnlocked"]), ("i", &c["ItemsPickedUp"]), ("i", &c["CraftedItems"]), ("m", &c["MapsUnlocked"]), ("e", &o["EmailsRead"]), ("j", &o["JournalEntries"]), ("f", &o["Fish"]), ("c", &o["EmailSections"]), ("c", &o["ExplorationSections"]), ("c", &o["NarrativeSections"])] { s.extend(lista(l).filter_map(texto).map(|t| format!("{p}:{t}"))); }
        for l in ["Inventory", "Hotbar", "EquipmentInventory"] { let mut n = vec![]; linhas(&c[l], &mut n); s.extend(n.into_iter().map(|t| format!("i:{t}"))); }
        let resumo = json!({ "lugar": c["LastSafeWorldLocation"], "mortes": o["KillCounts"], "missao": texto(&o["ServerQuest"]) });
        v.insert("CharacterSaveData".into(), resumo);
    }
    s.extend(v.get("Achievements").into_iter().flat_map(lista).filter_map(texto).map(|t| format!("x:{t}")));
    Ok(Lido { sinais: s, v })
}
/// Os itens de um inventário, em qualquer profundidade.
fn linhas(v: &Value, o: &mut Vec<String>) { match v { Value::Object(m) => for (k, x) in m { if k == "ItemDataTable" { o.extend(texto(x).map(String::from)); } else { linhas(x, o); } }, Value::Array(l) => l.iter().for_each(|x| linhas(x, o)), _ => {} } }

fn itens(s: &Sinais) -> Vec<String> { let mut v: Vec<String> = s.feitos.iter().filter_map(|s| s.strip_prefix("i:")).map(String::from).collect(); v.sort(); v }
/// O que o overlay leu do jogo aberto (ver `overlay/src/abiotic_feito.rs`): o nome do mundo e um sinal por linha. Soma-se ao save desse mundo.
/// Na partida de outra pessoa não há save daqui, e nada muda.
pub fn vivo(b: &[u8]) -> Option<Personagem> {
    let mut l = std::str::from_utf8(b).ok()?.split('\n');
    let nome = l.next()?;
    let g = MUNDOS.lock().unwrap_or_else(|e| e.into_inner());
    let (p, s) = g.iter().filter(|m| m.0.chave.eq_ignore_ascii_case(nome)).max_by_key(|m| m.0.recente)?;
    let (mut p, mut s) = (p.clone(), (**s).clone());
    for x in l.map(str::to_lowercase) {
        match x.strip_prefix("k:").map(|c| c.rsplit_once('/')) {
            Some(k) => if let Some((b, n)) = k && let Ok(n) = n.parse::<u32>() { let m = s.mortes.entry(b.into()).or_default(); *m = n.max(*m); },
            None => { s.feitos.insert(x); }
        }
    }
    p.itens = itens(&s);
    p.sinais = Some(Arc::new(s));
    Some(p)
}

pub fn ler(d: &Path) -> R<Vec<Personagem>> {
    let mut guarda = MEMORIA.lock().unwrap_or_else(|e| e.into_inner());
    let m = guarda.get_or_insert_with(Guardado::default);
    let lista_de = mundos(d);
    // Só relê o que mudou, em paralelo: um mundo adiantado tem dezenas de arquivos.
    let faltam: Vec<(PathBuf, SystemTime)> = lista_de.iter().flat_map(|(c, w)| arquivos(c, w)).filter_map(|f| { let t = mudou(&f)?; m.get(&f).is_none_or(|x| x.0 != t).then_some((f, t)) }).collect();
    let lidos: Vec<_> = std::thread::scope(|s| faltam.chunks(faltam.len().div_ceil(6).max(1)).map(|c| s.spawn(move || c.iter().map(|(f, t)| (f.clone(), *t, le(f))).collect::<Vec<_>>())).collect::<Vec<_>>().into_iter().flat_map(|h| h.join().unwrap_or_default()).collect());
    // Arquivo pela metade, com o jogo gravando agora: vale o anterior até a próxima volta.
    for (f, t, l) in lidos { match l { Ok(l) => { m.insert(f, (t, Arc::new(l))); } Err(_) => super::PELA_METADE.set(true) } }
    let (mut v, mut mundos) = (vec![], vec![]);
    for (c, w) in lista_de {
        let ls: Vec<Arc<Lido>> = arquivos(&c, &w).iter().filter_map(|f| m.get(f).map(|x| x.1.clone())).collect();
        let acha = |k: &str| ls.iter().find_map(|l| l.v.get(k)).cloned().unwrap_or(Value::Null);
        if ls.is_empty() || acha("TimeOfDay").is_null() { continue; }
        let (eu, stats) = (acha("CharacterSaveData"), acha("Stats_Int"));
        let feitos: HashSet<String> = ls.iter().flat_map(|l| l.sinais.iter().map(|s| s.to_lowercase())).collect();
        let mortes = lista(&eu["mortes"]).filter_map(|x| Some((texto(&x["CompendiumRow"])?.to_lowercase(), x["Count"].as_u64()? as u32))).collect();
        let stat = |n: &str| lista(&stats).find(|x| x[0] == n).and_then(|x| x[1].as_u64()).unwrap_or(0) as u32;
        let s = Sinais { feitos, mortes };
        // Teste: o que está no save não conta.
        #[cfg(feature = "sem-save")]
        let s = { let _ = s; Sinais::default() };
        let s = Arc::new(s);
        let p: Vec<f64> = lista(&eu["lugar"]).filter_map(|x| x.as_f64()).collect();
        v.push(Personagem {
            chave: nome(&w).into(), nome: nome(&w).into(), nivel: acha("TimeOfDay")["CurrentDay"].as_u64().unwrap_or(0) as u32, segundos: acha("MinutesPassed").as_f64().unwrap_or(0.0) as u32 * 60,
            // Contado em décimos de milionésimo de segundo desde o ano 1.
            recente: (acha("LastPlayed").as_u64().unwrap_or(0) / 10_000_000).saturating_sub(62_135_596_800),
            lugar: texto(&acha("StoryProgressionRow")).map(String::from).into_iter().collect(), onde: (p.len() == 3 && p.iter().any(|x| *x != 0.0)).then(|| json!(["", [p[0], p[1], p[2], 0]])),
            metas: BTreeMap::from([("ACH_KILL_ORDER".into(), [stat("STAT_KILLS_ORDER").min(50), 50]), ("ACH_KILL_GK".into(), [stat("STAT_KILLS_GK").min(100), 100])]),
            itens: itens(&s), sinais: Some(s.clone()), ..Default::default()
        });
        mundos.extend(v.last().cloned().map(|p| (p, s)));
    }
    *MUNDOS.lock().unwrap_or_else(|e| e.into_inner()) = mundos;
    if v.is_empty() { return Err(tr("Não consegui ler os saves do Abiotic Factor.").into()); }
    Ok(v)
}

#[cfg(test)]
pub fn mundo_de_teste(nome: &str) -> Personagem {
    let s = Arc::new(Sinais { feitos: ["i:scrap".to_string()].into(), mortes: [("pest".to_string(), 5)].into() });
    let p = Personagem { chave: nome.into(), nome: nome.into(), itens: vec!["scrap".into()], sinais: Some(s.clone()), ..Default::default() };
    MUNDOS.lock().unwrap().push((p.clone(), s));
    p
}
#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn ator_do_nivel() { assert_eq!(ator("/Game/Maps/Facility_Pens.Facility_Pens:PersistentLevel.Porta_C_3").as_deref(), Some("a:Facility_Pens.Porta_C_3")); assert_eq!(ator("FE6A"), None); }
    #[test]
    fn sinais() {
        let s = Sinais { feitos: ["w:a".to_string(), "e:b".into()].into(), mortes: [("pest".to_string(), 61)].into() };
        for (c, r) in [("w:A", true), ("w:C|e:B", true), ("w:A&w:C", false), ("w:A&e:B", true), ("k:Pest/50", true), ("k:Pest/62", false)] { assert_eq!(s.tem(c, ""), r, "{c}"); }
    }
    /// O jogo aberto soma ao save do mundo dele, e o save continua como estava.
    #[test]
    fn jogo_aberto() {
        let s = mundo_de_teste("Meu Mundo").sinais.unwrap();
        let p = vivo(b"meu mundo\ni:Pipe\nw:Office_Done\nk:Pest/61\na:Facility_Pens.No_C_1").unwrap();
        let t = |c: &str| p.sinais.as_ref().unwrap().tem(c, "");
        assert!(p.itens == ["pipe", "scrap"] && t("w:Office_Done") && t("k:pest/60") && t("a:Facility_Pens.No_C_1") && !t("k:pest/62"));
        assert!(vivo(b"outro\ni:pipe").is_none() && vivo(b"").is_none() && !s.tem("i:pipe", ""));
    }
    /// Com o jogo instalado: `cargo test -p bittraker abiotic -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn de_verdade() { let t = std::time::Instant::now(); let d = achar().unwrap(); let v = ler(&d).unwrap(); for p in &v { println!("{} dia {} {} h {:?} itens {} {:?} {:?}", p.nome, p.nivel, p.segundos / 3600, p.lugar, p.itens.len(), p.onde, p.metas); } println!("{:?}, de novo {:?}, conta {:?}, {:?}", t.elapsed(), { let t = std::time::Instant::now(); ler(&d).unwrap(); t.elapsed() }, conta(&d), recente(&d)); }
}
