//! Saves do Cyberpunk 2077. Cada pasta é um save inteiro; os da mesma campanha viram um "personagem", com o estado do mais recente.
use super::{Personagem, Responde};
use idioma::tr;
use red::{V, diario, pacote::Pacote, save::Save, u32le, u64le};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

type R<T> = Result<T, String>;
/// O que a campanha já fez. `j:` missão ou objetivo encerrado, `v:` entrada conhecida do diário, `i:` ponto do mapa recolhido, `t:` viagem rápida, `b:` recipiente esvaziado ou item solto pego, `a:` item na mochila ou no esconderijo, `c:` veículo, `f:nome` ou `f:nome/valor` fato.
#[derive(Default, Clone)]
pub struct Sinais { diario: HashMap<u32, u8>, apagados: HashSet<u32>, viagens: HashSet<u64>, vazios: HashSet<u64>, itens: HashSet<u64>, esconderijo: HashSet<u64>, veiculos: HashSet<u64>, fatos: HashMap<u32, i32> }
impl Sinais {
    fn estado(&self, c: &str) -> u8 { self.diario.get(&diario::hash(c)).copied().unwrap_or(0) }
    fn um(&self, c: &str) -> bool {
        let Some((t, c)) = c.split_once(':') else { return false };
        let n = || c.parse::<u64>().unwrap_or(0);
        match t {
            "j" => self.estado(c) >= 3, "v" => self.estado(c) >= 2,
            "i" => self.estado(c) == 1 || self.apagados.contains(&diario::hash(c)),
            "t" => self.viagens.contains(&n()), "b" => self.vazios.contains(&n()), "a" => self.itens.contains(&n()) || self.esconderijo.contains(&n()), "c" => self.veiculos.contains(&n()),
            "f" => { let (c, v) = c.split_once('/').map_or((c, 1), |(c, v)| (c, v.parse().unwrap_or(1))); self.fatos.get(&red::fnv32(c)).is_some_and(|x| *x >= v) }
            _ => false,
        }
    }
}
impl Responde for Sinais { fn tem(&self, chave: &str, _: &str) -> bool { chave.split('|').any(|c| c.split('&').all(|c| self.um(c))) } }

/// Os trabalhos que cada conquista de distrito pede, um por linha.
const DISTRITOS: &str = include_str!("cyberpunk2077.txt");

#[derive(Clone)]
struct Resumo { campanha: String, quando: u64, meta: Value }
/// Resumos por pasta e, por campanha, o último save aberto.
#[derive(Default)]
struct Guardado { resumos: HashMap<PathBuf, (SystemTime, Resumo)>, abertos: HashMap<String, (PathBuf, SystemTime, Personagem)>, sinais: HashMap<String, Arc<Sinais>> }
static MEMORIA: Mutex<Option<Guardado>> = Mutex::new(None);

pub fn achar() -> R<PathBuf> {
    let d: PathBuf = PathBuf::from(std::env::var("USERPROFILE").map_err(|e| e.to_string())?).join("Saved Games/CD Projekt Red/Cyberpunk 2077").components().collect();
    if pastas(&d).is_empty() { Err(tr("Não achei saves do Cyberpunk 2077 neste usuário.").into()) } else { Ok(d) }
}
fn mudou(f: &Path) -> Option<SystemTime> { fs::metadata(f).ok()?.modified().ok() }
/// As pastas com save inteiro, da mais recente para a mais antiga.
fn pastas(d: &Path) -> Vec<(SystemTime, PathBuf)> { let mut v: Vec<_> = fs::read_dir(d).into_iter().flatten().flatten().filter_map(|x| { let p = x.path(); Some((mudou(&p.join("sav.dat"))?, p)) }).collect(); v.sort(); v.reverse(); v }
pub fn recente(d: &Path) -> Option<PathBuf> { pastas(d).first().map(|x| x.1.join("sav.dat")) }

fn resumo(p: &Path, t: SystemTime) -> Option<Resumo> {
    // O número no nome do arquivo muda com a versão do jogo.
    let f = fs::read_dir(p).ok()?.flatten().map(|x| x.path()).find(|f| f.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("metadata.") && n.ends_with(".json")))?;
    let v: Value = serde_json::from_slice(&fs::read(f).ok()?).ok()?;
    let m = v["Data"]["metadata"].clone();
    Some(Resumo { campanha: m["playthroughID"].as_str()?.into(), quando: t.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_secs(), meta: m })
}
fn sinais(s: &Save) -> Option<(Sinais, HashMap<String, f64>)> {
    let mut o = Sinais { diario: diario::estados(s.no("JournalManager")?), ..Default::default() };
    if let Some(b) = s.no("MappinSystem_POI") { let n = u32le(b, 4) as usize; let r = 8 + n * 4; o.apagados = (0..n).filter(|i| b.get(r + i * 6..r + i * 6 + 2) == Some(&[0, 0])).map(|i| u32le(b, 8 + i * 4)).collect(); }
    if let Some(b) = s.no("ContainerManager") {
        o.vazios = pegos(b);
    }
    if let Some(b) = s.no("ContainerManager_LootSlotAvailability") { let mut p = 4; let n = red::save::conta(b, &mut p)?; o.vazios.extend(soltos(b.get(p..p + n * 9)?, n)); }
    if let Some(b) = s.no("FactsDB").filter(|b| b.len() > 5) {
        // Tabelas dentro do nó: cada uma tem todos os nomes e, depois, todos os valores.
        for n in s.nos.iter().filter(|n| n.nome == "FactsTable") { let t = &s.dados[n.inicio..n.inicio + n.tamanho]; let mut p = 4; let q = red::save::conta(t, &mut p)?; if p + q * 8 <= t.len() { for i in 0..q { o.fatos.entry(u32le(t, p + i * 4)).or_insert(u32le(t, p + (q + i) * 4) as i32); } } }
        let _ = b;
    }
    if let Some(n) = s.nos.iter().find(|n| n.nome == "inventory") {
        // Só a mochila e o esconderijo: o resto são lojas e corpos por perto.
        let b = &s.dados[n.inicio..n.inicio + n.tamanho];
        let mut itens: Vec<_> = s.nos.iter().filter(|x| x.nome == "itemData" && x.inicio >= n.inicio && x.inicio + x.tamanho <= n.inicio + n.tamanho).collect();
        itens.sort_by_key(|x| x.inicio);
        let (mut p, mut k) = (8, 0);
        while p + 12 <= b.len() {
            let (dono, q) = (u64le(b, p), u32le(b, p + 8) as usize);
            let Some(l) = itens.get(k..k + q) else { break };
            if dono == 1 || dono == 1_000_000 { if dono == 1 { &mut o.itens } else { &mut o.esconderijo }.extend(l.iter().map(|x| u64le(&s.dados, x.inicio + 4))); }
            p = l.last().map_or(p + 12, |x| x.inicio + x.tamanho - n.inicio);
            k += q;
        }
    }
    if let Some(b) = s.no("PersistencySystem2") {
        // A garagem: um bloco com o nome da classe, o tamanho e os números dos veículos.
        let h = red::fnv("vehicleGarageComponentPS").to_le_bytes();
        if let Some(p) = b.windows(8).position(|w| w == h) { let fim = (p + 12 + u32le(b, p + 8) as usize).min(b.len()); for q in p + 12..fim.saturating_sub(8) { if b[q + 5..q + 8] == [0, 0, 0] && (12..80).contains(&b[q + 4]) { o.veiculos.insert(u64le(b, q)); } } }
    }
    let mut n = HashMap::new();
    if let Some(p) = s.no("ScriptableSystemsContainer").and_then(|b| Pacote::ler(b.get(8..)?)) {
        for i in 0..p.quantos() { match p.classe(i) {
            "FastTravelSystem" => for v in p.obj(i).g("fastTravelNodes").l() { o.viagens.insert(p.segue(v).g("pointRecord").u()); },
            "DataTrackingSystem" => if let V::Obj(_, c) = p.obj(i) { n.extend(c.iter().map(|(k, v)| (k.to_string(), v.n()))); },
            _ => {}
        } }
    }
    Some((o, n))
}
/// Recipientes já pegos. Cada um tem o id, um bit por lugar de item (ligado enquanto ninguém pegou) e quantos itens o jogo anotou.
/// Pego é ter os bits em zero. A contagem não serve: fica em zero no que só foi visto de perto, e sobra no que foi pego.
/// O tamanho de cada recipiente varia, por isso a procura é byte a byte. Id de verdade quase nunca tem três bytes zerados, e é isso que separa o resto.
fn pegos(b: &[u8]) -> HashSet<u64> { b.windows(10).filter(|w| w[8..] == [0, 0] && w[..8].iter().filter(|x| **x == 0).count() < 3).map(|w| u64le(w, 0)).collect() }
/// Itens soltos já pegos: todos os ids e, depois, um número para cada. 0x11 é pego; os outros são de quem só foi visto ou ainda tem algo.
fn soltos(b: &[u8], n: usize) -> impl Iterator<Item = u64> + '_ { (0..n).filter(move |k| b[n * 8 + k] == 0x11).map(move |k| u64le(b, k * 8)) }
fn itens(s: &Sinais) -> Vec<String> {
    let mut l: Vec<String> = s.itens.union(&s.esconderijo).map(|i| i.to_string()).chain(s.veiculos.iter().map(|i| format!("c{i}"))).collect();
    // Fragmentos: o diário diz quais já foram lidos, pelo número da entrada.
    l.extend(s.diario.iter().filter(|x| *x.1 >= 2).map(|x| format!("s{}", x.0)));
    l.sort();
    l
}
/// Quantos trabalhos de cada distrito já foram feitos.
fn distritos(s: &Sinais, metas: &mut BTreeMap<String, [u32; 2]>) {
    let mut n = BTreeMap::<&str, [u32; 2]>::new();
    for l in DISTRITOS.lines() { if let Some((a, c)) = l.split_once('\t') { let e = n.entry(a).or_default(); e[1] += 1; e[0] += s.tem(c, "") as u32; } }
    metas.extend(n.into_iter().map(|(a, c)| (a.to_string(), c)));
}
/// O que o overlay mandou: de cada parte, a letra, quantos bytes e os bytes (ver `overlay/src/feito.rs`). A parte que faltar fica como no save.
fn junta(b: &[u8], s: &mut Sinais) -> Option<()> {
    let mut p = 0;
    while p < b.len() {
        let (letra, n) = (*b.get(p)?, u32le(b.get(p + 4..p + 8)?, 0) as usize);
        let d = b.get(p + 8..p + 8 + n)?;
        let n8 = || d.chunks_exact(8).map(|x| u64le(x, 0)).collect::<HashSet<u64>>();
        match letra {
            b'j' => s.diario = d.chunks_exact(5).map(|x| (u32le(x, 0), x[4])).collect(),
            b'p' => s.apagados = d.chunks_exact(4).map(|x| u32le(x, 0)).collect(),
            b'b' => s.vazios = n8(), b'a' => s.itens = n8(), b'e' => s.esconderijo = n8(), b't' => s.viagens = n8(), b'c' => s.veiculos = n8(),
            _ => {}
        }
        p += 8 + n;
    }
    Some(())
}
/// O jogo não diz de que campanha é a partida aberta: é a que mais concorda com ela no estado das missões.
pub fn vivo(b: &[u8]) -> Option<Personagem> {
    let mut so = Sinais::default();
    junta(b, &mut so)?;
    if so.diario.is_empty() { return None; }
    let g = MEMORIA.lock().unwrap_or_else(|e| e.into_inner());
    let g = g.as_ref()?;
    let (c, s) = g.sinais.iter().max_by_key(|(c, s)| (so.diario.iter().filter(|x| s.diario.get(x.0) == Some(x.1)).count(), g.abertos.get(*c).map(|x| x.1)))?;
    let (mut s, mut p) = ((**s).clone(), g.abertos.get(c)?.2.clone());
    junta(b, &mut s)?;
    distritos(&s, &mut p.metas);
    p.itens = itens(&s);
    p.sinais = Some(Arc::new(s));
    Some(p)
}
fn abre(p: &Path, r: &Resumo) -> Option<(Personagem, Arc<Sinais>)> {
    let m = &r.meta;
    let (s, n) = sinais(&Save::ler(&fs::read(p.join("sav.dat")).ok()?)?)?;
    let v = |k: &str| n.get(k).copied().unwrap_or(0.0) as u32;
    let mut metas = BTreeMap::from([("TrueWarrior".to_string(), [v("downedWithMelee").min(100), 100]), ("TrueSoldier".into(), [v("downedWithRanged").min(300), 300]), ("MaxPain".into(), [v("downedInTimeDilatation").min(50), 50]), ("HandyMan".into(), [v("legendaryItemsCrafted").min(3), 3])]);
    distritos(&s, &mut metas);
    let q = &m["playerPosition"];
    let s = Arc::new(s);
    let vida = match m["lifePath"].as_str().unwrap_or("") { "StreetKid" => tr("V, rato de rua"), "Nomad" => tr("V, nômade"), "Corporate" | "Corpo" => tr("V, corporativo"), _ => "V" };
    Some((Personagem {
        chave: r.campanha.clone(), nome: vida.into(), nivel: m["level"].as_f64().unwrap_or(0.0) as u32, segundos: m["playthroughTime"].as_f64().unwrap_or(0.0) as u32, recente: r.quando,
        onde: q["X"].as_f64().map(|x| json!(["", [x, q["Y"].as_f64().unwrap_or(0.0), q["Z"].as_f64().unwrap_or(0.0), 0]])),
        itens: itens(&s), metas, sinais: Some(s.clone()), ..Default::default()
    }, s))
}
pub fn ler(d: &Path) -> R<Vec<Personagem>> {
    let mut g = MEMORIA.lock().unwrap_or_else(|e| e.into_inner());
    let g = g.get_or_insert_with(Guardado::default);
    let mut campanhas: Vec<(String, Vec<(PathBuf, SystemTime, Resumo)>)> = vec![];
    for (t, p) in pastas(d) {
        let r = match g.resumos.get(&p) { Some((x, r)) if *x == t => r.clone(), _ => { let Some(r) = resumo(&p, t) else { continue }; g.resumos.insert(p.clone(), (t, r.clone())); r } };
        match campanhas.iter_mut().find(|c| c.0 == r.campanha) { Some(c) => c.1.push((p, t, r)), None => campanhas.push((r.campanha.clone(), vec![(p, t, r)])) }
    }
    let mut v = vec![];
    for (c, saves) in campanhas {
        // O jogo pode estar gravando o mais novo agora: vale o último que abriu, e a leitura é refeita.
        for (i, (p, t, r)) in saves.iter().take(3).enumerate() {
            if let Some(x) = g.abertos.get(&c).filter(|x| x.0 == *p && x.1 == *t) { v.push(x.2.clone()); break; }
            if let Some((x, s)) = abre(p, r) { g.sinais.insert(c.clone(), s); g.abertos.insert(c.clone(), (p.clone(), *t, x.clone())); v.push(x); break; }
            if i == 0 { super::PELA_METADE.store(true, std::sync::atomic::Ordering::Relaxed); if let Some(x) = g.abertos.get(&c) { v.push(x.2.clone()); break; } }
        }
    }
    if v.is_empty() { return Err(tr("Não consegui ler os saves do Cyberpunk 2077.").into()); }
    Ok(v)
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn sinais_por_tipo() {
        let s = Sinais { diario: [(diario::hash("quests/a"), 3), (diario::hash("onscreens/b"), 2), (diario::hash("poi/c"), 1)].into(), viagens: [7].into(), fatos: [(red::fnv32("feito"), 2)].into(), ..Default::default() };
        for (c, r) in [("j:quests/a", true), ("j:onscreens/b", false), ("v:onscreens/b", true), ("i:poi/c", true), ("i:poi/d", false), ("t:7&j:quests/a", true), ("t:8|v:quests/a", true), ("f:feito/2", true), ("f:feito/3", false), ("x", false)] { assert_eq!(s.tem(c, ""), r, "{c}"); }
    }
    /// O jogo aberto manda no que ele diz, inclusive para voltar atrás, e escolhe a campanha certa.
    #[test]
    fn jogo_aberto() {
        let faz = |d: &[(&str, u8)], v: u64| Sinais { diario: d.iter().map(|x| (diario::hash(x.0), x.1)).collect(), viagens: [v].into(), itens: [5].into(), ..Default::default() };
        let mut g = Guardado::default();
        for (c, s) in [("um", faz(&[("q/a", 3), ("q/b", 3)], 7)), ("dois", faz(&[("q/a", 2), ("q/x", 3)], 8))] { let s = Arc::new(s); g.abertos.insert(c.into(), ("".into(), SystemTime::UNIX_EPOCH, Personagem { chave: c.into(), itens: itens(&s), sinais: Some(s.clone()), ..Default::default() })); g.sinais.insert(c.into(), s); }
        *MEMORIA.lock().unwrap_or_else(|e| e.into_inner()) = Some(g);
        let parte = |l: u8, d: Vec<u8>| [(l as u32).to_le_bytes().to_vec(), (d.len() as u32).to_le_bytes().to_vec(), d].concat();
        let j = |d: &[(&str, u8)]| parte(b'j', d.iter().flat_map(|x| [diario::hash(x.0).to_le_bytes().to_vec(), vec![x.1]].concat()).collect());
        // Um save antigo da primeira campanha: a segunda missão volta a faltar. O recipiente é novo; viagem e mochila não vieram, valem as do save.
        let p = vivo(&[j(&[("q/a", 3), ("q/b", 2)]), parte(b'b', 9u64.to_le_bytes().to_vec())].concat()).unwrap();
        let s = p.sinais.as_ref().unwrap();
        assert_eq!(p.chave, "um");
        for (c, r) in [("j:q/a", true), ("j:q/b", false), ("b:9", true), ("t:7", true), ("a:5", true)] { assert_eq!(s.tem(c, ""), r, "{c}"); }
        assert!(p.itens.contains(&"5".to_string()));
        assert_eq!(vivo(&j(&[("q/a", 2), ("q/x", 3)])).unwrap().chave, "dois");
        // Sem partida, ou cortado no meio: fica o save.
        assert!(vivo(&[]).is_none() && vivo(&j(&[("q/a", 3)])[..10]).is_none());
        *MEMORIA.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
    #[test]
    fn distritos() { for a in ["YipMan", "ThisIsPacifica", "NoMansLand", "LittleTokyo", "LikeFatherLikeSon", "TradeUnion", "Bladerunner", "DirtyWork"] { assert!(DISTRITOS.lines().filter(|l| l.starts_with(&format!("{a}\t"))).count() > 5, "{a}"); } }
    /// Com `VIVO` apontando o que o overlay leu logo depois de carregar o último save e `MUNDO` um mundo.json: o que difere entre os dois, por tipo de sinal.
    #[test]
    #[ignore]
    fn igual_ao_save() {
        let v = ler(&achar().unwrap()).unwrap();
        let p = vivo(&fs::read(std::env::var("VIVO").unwrap()).unwrap()).unwrap();
        let c = v.iter().find(|c| c.chave == p.chave).unwrap();
        let m: Value = serde_json::from_slice(&fs::read(std::env::var("MUNDO").unwrap()).unwrap()).unwrap();
        let mut n = BTreeMap::<String, (u32, u32, Vec<String>, Vec<String>)>::new();
        for k in m["chaves"].as_array().unwrap() { let k = k.as_str().unwrap(); let (a, b) = (c.sinais.as_ref().unwrap().tem(k, ""), p.sinais.as_ref().unwrap().tem(k, "")); let e = n.entry(k[..1].into()).or_default(); e.0 += a as u32; e.1 += b as u32; if a && !b { e.2.push(k.into()); } if b && !a { e.3.push(k.into()); } }
        for (t, (a, b, x, y)) in n { println!("{t}: save {a} vivo {b}; só no save {} {:?}; só vivo {} {:?}", x.len(), x.iter().take(6).collect::<Vec<_>>(), y.len(), y.iter().take(6).collect::<Vec<_>>()); }
        println!("itens save {} vivo {}; metas {:?} / {:?}", c.itens.len(), p.itens.len(), c.metas, p.metas);
    }
    /// Com o jogo instalado: `cargo test -p bittraker cyberpunk -- --ignored --nocapture`. Com `MUNDO` apontando um mundo.json, conta o que cada categoria já fechou.
    #[test]
    #[ignore]
    fn de_verdade() {
        let t = std::time::Instant::now(); let d = achar().unwrap(); let v = ler(&d).unwrap(); let t = t.elapsed();
        for p in &v { println!("{} nível {} {} h itens {} {:?} {:?}", p.nome, p.nivel, p.segundos / 3600, p.itens.len(), p.onde, p.metas); }
        println!("{t:?}, de novo {:?}", { let t = std::time::Instant::now(); ler(&d).unwrap(); t.elapsed() });
        let Ok(m) = std::env::var("MUNDO") else { return };
        let m: Value = serde_json::from_slice(&fs::read(m).unwrap()).unwrap();
        let mut c = BTreeMap::<String, [u32; 2]>::new();
        for x in m["marcas"].as_array().unwrap() { let f = x["f"].as_array().unwrap(); if f.is_empty() { continue; } let e = c.entry(x["g"][0].as_str().unwrap().into()).or_default(); e[1] += 1; e[0] += f.iter().all(|i| v[0].sinais.as_ref().unwrap().tem(m["chaves"][i.as_u64().unwrap() as usize - 1].as_str().unwrap(), "")) as u32; }
        println!("{c:?}");
        let mut c = BTreeMap::<String, [u32; 2]>::new();
        for x in m["itens"].as_object().unwrap().values() { let e = c.entry(x["g"].as_str().unwrap().into()).or_default(); e[1] += 1; e[0] += x["ids"].as_array().unwrap().iter().any(|i| v[0].itens.iter().any(|y| y == i.as_str().unwrap())) as u32; }
        println!("{c:?}");
    }
    /// Os casos vistos no jogo: o cofre de Vista del Rey antes e depois de pegar, o kit que só foi carregado e um pego que ainda tem contagem.
    #[test]
    fn so_o_que_foi_pego() {
        let faz = |l: &[(u64, u16, u8)]| pegos(&l.iter().flat_map(|(i, bits, n)| { let mut v = i.to_le_bytes().to_vec(); v.extend(bits.to_le_bytes()); v.push(*n); v }).collect::<Vec<_>>());
        let (cofre, kit, sobra) = (1404280230372286274, 4736816964825222882, 16671813009884249494);
        let antes = faz(&[(cofre, 0xffff, 0), (kit, 0xffff, 0), (sobra, 0, 1)]);
        assert!(!antes.contains(&cofre) && !antes.contains(&kit) && antes.contains(&sobra));
        let depois = faz(&[(cofre, 0, 0), (kit, 0xffff, 0), (sobra, 0xfffe, 1)]);
        assert!(depois.contains(&cofre) && !depois.contains(&kit) && !depois.contains(&sobra));
        let b: Vec<u8> = [cofre, kit].iter().flat_map(|i| i.to_le_bytes()).chain([0x32, 0x11]).collect();
        assert_eq!(soltos(&b, 2).collect::<Vec<_>>(), [kit]);
    }
}
