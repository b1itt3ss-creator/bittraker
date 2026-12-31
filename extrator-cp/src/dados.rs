//! `mundo.json`: os pontos do mapa, as missões, os itens e os textos do jogo.
use crate::{iconicas, saque, textos::Textos};
use idioma::tr;
use red::{Loja, V, diario::Diario, setor, tweak::{self, Tweak}};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

/// O desenho do mapa: canto noroeste em metros e tamanho em pontos.
pub struct Folha { pub x: f64, pub y: f64, pub passo: f64, pub w: usize, pub h: usize }
pub const FOLHA: Folha = Folha { x: -7168.0, y: 5120.0, passo: 0.5, w: 23552, h: 25600 };

#[derive(Default)]
struct Chaves { n: HashMap<String, usize>, l: Vec<String> }
impl Chaves { fn de(&mut self, c: String) -> usize { if let Some(i) = self.n.get(&c) { return *i; } self.l.push(c.clone()); self.n.insert(c, self.l.len()); self.l.len() } }

struct Monta<'a> { t: &'a Textos, w: &'a Tweak, chaves: Chaves, marcas: Vec<Value>, itens: BTreeMap<String, Value>, figuras: BTreeMap<String, (u64, String)>, /** Lugares com distrito conhecido. */ ancoras: Vec<([f64; 2], u64)>, partes: HashMap<String, (u64, String)>, fora: usize }

/// O tipo de cada ponto do diário: categoria e a chave do nome oficial.
fn variante(v: &str) -> Option<(&'static str, &'static str)> { Some(match v {
    "GangWatchVariant" => ("ncpd", "GangWatch"), "OutpostVariant" => ("organizado", "Outpost"), "HiddenStashVariant" => ("denuncia", "HiddenStash"), "ResourceVariant" => ("prova", "HiddenStash"), "HuntForPsychoVariant" => ("psicopata", "HuntforPsycho"),
    "Zzz12_WorldEncounterVariant" => ("criminosa", "WorldEncounter"), "Zzz09_CourierSandboxActivityVariant" => ("entrega", "Courier"),
    "BountyHuntVariant" => ("servico", "BountyHunt"), "ClientInDistressVariant" => ("servico", "ClientinDistress"), "RetrievingVariant" => ("servico", "Retrieving"), "SabotageVariant" => ("servico", "Sabotage"), "ThieveryVariant" => ("servico", "Thievery"), "ConvoyVariant" => ("servico", "Convoy"),
    "FixerVariant" => ("canal", "Fixer"), "ServicePointBarVariant" => ("bar", "BarServicePoint"), "ServicePointClothesVariant" => ("roupas", "ClothingServicePoint"), "ServicePointFoodVariant" => ("comida", "FoodServicePoint"), "ServicePointGunsVariant" => ("armeiro", "GunServicePoint"), "ServicePointJunkVariant" => ("tralha", "JunkServicePoint"), "ServicePointMedsVariant" => ("farmacia", "MedicineServicePoint"), "ServicePointMeleeTrainerVariant" => ("lamina", "MeleeServicePoint"), "ServicePointNetTrainerVariant" => ("rede", "NetTrainerServicePoint"), "ServicePointProstituteVariant" => ("prazer", "Prostitute"), "ServicePointRipperdocVariant" => ("medicanico", "RipperdocServicePoint"), "Zzz14_ServicePointBlackMarketVariant" => ("ilegal", "BlackMarketServicePoint"), "Zzz21_ServicePointGlamdocVariant" => ("glamcanico", "GlamdocServicePoint"),
    "Zzz05_ApartmentToPurchaseVariant" => ("casa", "ApartmentToPurchase"), "ApartmentVariant" => ("casa", "Apartment"), "Zzz01_CarForPurchaseVariant" => ("autofixer", "CarForPurchase"), "Zzz18_RacingVariant" => ("corrida", ""), "TarotVariant" => ("taro", "Tarot"), "Zzz13_DogtownGateVariant" => ("portao", "DogtownGate"), "DefaultQuestVariant" | "QuestionMarkVariant" | "ExclamationMarkVariant" => ("secundaria", "MinorQuest"),
    _ => return None }) }
/// O que cada modelo de recipiente é. `None`: bebida, comida e tralha soltas, que só encheriam o mapa.
fn recipiente(m: &str) -> Option<(&'static str, &'static str)> {
    let t = |l: &[&str]| l.iter().any(|x| m.contains(x));
    Some(if t(&["shard_case"]) { ("fragmento", "Caco") } else if t(&["corpse", "_body"]) { ("corpo", "Corpo") } else if t(&["airdrop"]) { ("lancamento", "Carga lançada do ar") } else if t(&["ammo_case"]) { ("municao", "Caixa de munição") }
        else if t(&["alcohol", "drink", "food", "junk", "drug_token", "consumable_token"]) { return None }
        else if t(&["weapon", "handgun", "rifle", "shotgun", "revolver", "submachine", "knife", "blade", "blunt", "baton", "katana", "machinegun", "_gun"]) { ("arma", if m.contains("case") || m.contains("locker") { "Caixa de armas" } else { "Arma solta" }) }
        else if t(&["first_aid", "ripperdoc"]) { ("remedio", "Kit médico") } else if t(&["grenade_token"]) { ("granada", "Granadas") } else if t(&["money", "valuable"]) { ("dinheiro", "Dinheiro e valores") } else if t(&["safe_"]) { ("cofre", "Cofre") }
        else if t(&["equipment", "gadgets"]) { ("equipamento", "Caixa de equipamento") } else if t(&["toolbox", "crate", "chemicals", "drone"]) { ("componentes", "Caixa de componentes") } else if t(&["single_item", "loot_token"]) { ("solto", "Item solto") } else { ("recipiente", "Recipiente") })
}
/// Um lugar de sorteio cuja lista de itens não existe mais no jogo: os inaladores, as injeções e as granadas soltas, que o jogo atual não põe mais no chão. Os poucos lugares com uma lista própria, que ainda existe, continuam.
/// O lugar continua no arquivo do mundo, mas nada aparece nele.
fn sem_sorteio(w: &Tweak, item: u64, consulta: u64) -> bool { item == 0 && consulta != 0 && w.consultas.get(&consulta).is_none_or(|l| l.is_empty()) }
/// A lista que cada modelo sorteia, se ele é um lugar de sorteio.
fn consulta_do_modelo(l: &Loja, arquivo: &str) -> u64 {
    let Ok(r) = l.recurso(arquivo) else { return 0 };
    let Some(b) = r.bloco(r.obj(0).g("compiledData")) else { return 0 };
    let Some(p) = red::pacote::Pacote::ler(&b) else { return 0 };
    p.achar("gameLootSlotSingleQuery").map_or(0, |i| numero(p.obj(i).g("queryTDBID")))
}
fn numero(v: &V) -> u64 { match v { V::Texto(t) => tweak::id(t), v => v.u() } }
/// Quando uma missão está encerrada. Só se joga uma das três origens: as outras fecham junto com o que vem depois delas.
fn encerra(id: &str) -> String { if id.contains("/q000_") { format!("j:{id}|j:quests/main_quest/prologue/q001_intro") } else { format!("j:{id}") } }
fn vista(v: &V) -> String { v.g("variant").s().to_string() }

impl Monta<'_> {
    fn nome(&self, r: u64) -> String { self.t.de(self.w.c(r, "displayName")).replace('\n', " ") }
    fn tem(&self, r: u64, tag: &str) -> bool { self.w.c(r, "tags").l().iter().any(|t| t.s() == tag) }
    fn distrito(&self, p: [f64; 3]) -> String {
        let d = |a: &[f64; 2]| (a[0] - p[0]).powi(2) + (a[1] - p[1]).powi(2);
        let Some((_, r)) = self.ancoras.iter().min_by(|a, b| d(&a.0).total_cmp(&d(&b.0))) else { return String::new() };
        self.nome_distrito(*r)
    }
    fn nome_distrito(&self, r: u64) -> String { let n = self.t.de(self.w.c(r, "localizedName")); let pai = self.t.de(self.w.c(self.w.c(r, "parentDistrict").u(), "localizedName")); if pai.is_empty() || pai == n { n.into() } else { format!("{n}, {pai}") } }
    /// Põe um ponto. `None` se ele fica fora do desenho: fases em lugares que não existem na cidade.
    fn marca(&mut self, g: &[&str], p: [f64; 3], n: String, f: Vec<String>, mais: Value) -> bool {
        let (x, y) = ((p[0] - FOLHA.x) / FOLHA.passo, (FOLHA.y - p[1]) / FOLHA.passo);
        if x < 0.0 || y < 0.0 || x >= FOLHA.w as f64 || y >= FOLHA.h as f64 || p[2] < -900.0 { self.fora += 1; return false; }
        let f: Vec<usize> = f.into_iter().map(|c| self.chaves.de(c)).collect();
        let mut v = json!({ "g": g, "f": f, "n": n, "l": self.distrito(p), "p": [x.round(), y.round(), 0, (p[2] * 10.0).round() / 10.0] });
        if let Value::Object(m) = mais { for (k, x) in m { if !x.is_null() && x != "" { v[k] = x; } } }
        self.marcas.push(v);
        true
    }
    /// Registra um item e devolve o número dele na lista.
    fn item(&mut self, id: u64, g: &str) -> Option<String> {
        let k = id.to_string();
        if self.itens.contains_key(&k) { return Some(k); }
        let n = self.nome(id);
        if n.is_empty() { return None; }
        let q = self.t.de(self.w.c(self.w.c(id, "quality").u(), "localizedName")).to_string();
        let tipo = self.t.de(self.w.c(self.w.c(id, "itemType").u(), "localizedType")).to_string();
        let ic = self.w.c(id, "icon").u();
        let (folha, parte) = (self.w.c(ic, "atlasResourcePath").u(), self.w.c(ic, "atlasPartName").s().to_string());
        let achada = if !parte.is_empty() && parte != "undefined" { Some((folha, parte)) } else {
            let modelo = self.w.c(id, "appearanceResourceName").s();
            self.w.c(id, "visualTags").l().iter().find_map(|v| self.partes.get(&format!("weapon_{modelo}_None__{}", v.s()).to_lowercase()).or_else(|| self.partes.get(&v.s().to_lowercase())).cloned())
        };
        if let Some(a) = achada { self.figuras.insert(k.clone(), a); }
        let d = [self.t.de(self.w.c(id, "gameplayDescription")), self.t.de(self.w.c(id, "localizedDescription"))].into_iter().filter(|s| !s.is_empty() && !s.contains('{')).collect::<Vec<_>>().join("\n\n");
        self.itens.insert(k.clone(), json!({ "n": n, "g": g, "tp": tipo, "q": q, "d": d, "ids": [k] }));
        Some(k)
    }
}
fn figura(m: &mut Monta, k: &str, ic: u64) { let (f, p) = (m.w.c(ic, "atlasResourcePath").u(), m.w.c(ic, "atlasPartName").s()); if !p.is_empty() && p != "undefined" { m.figuras.insert(k.into(), (f, p.into())); } }

pub fn montar(l: &Loja, jogo: &Path, idioma: &str, saida: &Path) -> Result<(), String> {
    let (t, w, d, ordem) = std::thread::scope(|s| { let o = s.spawn(|| crate::ordem::ler(l)); let t = s.spawn(|| Textos::ler(l, idioma)); let w = s.spawn(|| Tweak::abrir(jogo)); let d = s.spawn(|| Diario::ler(l)); (t.join().unwrap(), w.join().unwrap(), d.join().unwrap(), o.join().unwrap()) });
    let (t, w, d) = (t?, w?, d?);
    if let Ok(e) = Textos::ler(l, "en") { let _ = iconicas::INGLES.set(e.tudo()); }
    // As figuras das armas têm o nome do modelo e da pintura. A pintura sozinha só serve quando é de uma arma só: "neon" é de dezenas.
    let mut partes = HashMap::<String, (u64, String)>::new();
    let mut pinturas = HashMap::<String, HashSet<String>>::new();
    for r in w.registros.keys() {
        let p = w.c(*r, "atlasPartName").s();
        let Some((_, v)) = p.rsplit_once("__") else { continue };
        let (k, novo) = (p.to_lowercase(), (w.c(*r, "atlasResourcePath").u(), p.to_string()));
        // A mesma figura em mais de uma folha: fica sempre a de menor número.
        let f = partes.entry(k.clone()).or_insert_with(|| novo.clone());
        if novo < *f { *f = novo; }
        pinturas.entry(v.to_lowercase()).or_default().insert(k);
    }
    for (v, l) in pinturas { if let (1, Some(k)) = (l.len(), l.iter().next()) { let f = partes[k].clone(); partes.insert(v, f); } }
    let mut m = Monta { t: &t, w: &w, chaves: Chaves::default(), marcas: vec![], itens: BTreeMap::new(), figuras: BTreeMap::new(), ancoras: vec![], partes, fora: 0 };

    // ---- lugares do diário
    let mundo = "base\\worlds\\03_night_city\\_compiled\\default\\03_night_city";
    let mut onde: HashMap<u32, Vec<[f64; 3]>> = HashMap::new();
    for (arq, campos) in [("mappins", &["cookedData", "cookedMultiData"][..]), ("poimappins", &["cookedData"])] {
        let r = l.recurso(&format!("{mundo}.{arq}"))?;
        for i in 0..r.quantos() { let o = r.obj(i); for c in campos { for x in o.g(c).l() { let h = x.g("journalPathHash").u() as u32; let v: Vec<V> = if x.g("positions").l().is_empty() { vec![x.g("position").clone()] } else { x.g("positions").l().to_vec() }; onde.entry(h).or_default().extend(v.iter().map(|p| p.vec3())); } } }
    }
    let lugar = |c: &str| onde.get(&red::diario::hash(c)).and_then(|v| v.first()).copied();

    // ---- o que está solto no mundo
    let saques = saque::ler(l)?;
    enum No { Viagem(u64, [f64; 3], bool), Coisa { modelo: String, arquivo: String, id: u64, p: [f64; 3], item: u64, consulta: u64 }, Outro(&'static str, &'static str, [f64; 3], u64, String) }
    let nos = setor::todos(l, |_, r, ps, o: &mut Vec<No>| for x in ps {
        let c = r.classe(x.no);
        if c != "worldEntityNode" && c != "worldDeviceNode" { continue; }
        let n = r.obj(x.no);
        let modelo = n.g("entityTemplate").s().rsplit('\\').next().unwrap_or("").trim_end_matches(".ent").to_string();
        let p = x.p.map(|v| v as f64);
        if modelo.contains("data_term_") || modelo.starts_with("fast_travel_gate") { if let Some(v) = setor::proprios(r, &n).iter().map(|v| numero(v.g("pointRecord"))).find(|v| *v != 0) { o.push(No::Viagem(v, p, modelo.starts_with("fast_travel_gate"))); } continue; }
        if saques.contains_key(&x.id) { let proprios = setor::proprios(r, &n); let valor = |c: &str| proprios.iter().map(|v| numero(v.g(c))).find(|v| *v != 0).unwrap_or(0); o.push(No::Coisa { modelo, arquivo: n.g("entityTemplate").s().to_string(), id: x.id, p, item: valor("itemTDBID"), consulta: valor("queryTDBID") }); continue; }
        let (g, nome) = match modelo.as_str() { "drop_point" | "ep1_drop_point" => ("coleta", "Armário de coleta"), "vending_machine_weapons_1" => ("maquina", "Máquina de armas"), "arcade_machine_1" | "arcade_machine_2" => ("fliperama", "Fliperama"), "accesspoint" | "virtual_accesspoint" => ("acesso", "Ponto de acesso"), "perkpowerup" => ("relic", "Terminal do Relic"), _ => continue };
        o.push(No::Outro(g, nome, p, x.id, n.g("debugName").s().trim_matches(['{', '}']).to_string()));
    });
    // Distritos: os terminais dizem o deles, e os pontos do diário têm a sigla no nome.
    for n in &nos { if let No::Viagem(r, p, _) = n { let d = w.c(*r, "district").u(); if d != 0 { m.ancoras.push(([p[0], p[1]], d)); } } }
    let sigla = |c: &str| { let n = c.rsplit('/').next().unwrap_or(c); let v: Vec<&str> = n.split('_').filter(|p| p.len() == 3 && p.chars().all(|c| c.is_ascii_lowercase()) && *p != "sts").take(2).collect(); (v.len() == 2).then(|| v.join("_")) };
    let mut de_sigla: HashMap<String, HashMap<u64, usize>> = HashMap::new();
    for e in &d.e { if &*e.classe == "gameJournalQuest" && let (Some(s), Some(n)) = (sigla(&e.caminho), Some(e.v.g("districtID").s()).filter(|s| !s.is_empty())) { *de_sigla.entry(s).or_default().entry(tweak::id(n)).or_default() += 1; } }
    let de_sigla: HashMap<String, u64> = de_sigla.into_iter().filter_map(|(s, v)| Some((s, v.into_iter().max_by_key(|x| (x.1, x.0))?.0))).collect();
    for e in &d.e { if &*e.classe == "gameJournalPointOfInterestMappin" && let (Some(s), Some(p)) = (sigla(&e.caminho), lugar(&e.caminho)) && let Some(d) = de_sigla.get(&s) { m.ancoras.push(([p[0], p[1]], *d)); } }

    // A expansão também tem pontos no resto da cidade: Dogtown vai só até um pouco além dos terminais dela.
    let dogtown = tweak::id("Districts.Dogtown");
    let dela: Vec<[f64; 2]> = m.ancoras.iter().filter(|a| a.1 == dogtown || w.c(a.1, "parentDistrict").u() == dogtown).map(|a| a.0).collect();
    let dentro = |p: [f64; 3]| (0..2).all(|i| dela.iter().map(|a| a[i]).fold(f64::MAX, f64::min) - 150.0 < p[i] && p[i] < dela.iter().map(|a| a[i]).fold(f64::MIN, f64::max) + 150.0);
    for e in &d.e { if &*e.classe == "gameJournalPointOfInterestMappin" && e.caminho.starts_with("ep1/") && let Some(p) = lugar(&e.caminho).filter(|p| dentro(*p)) { m.ancoras.push(([p[0], p[1]], dogtown)); } }

    // ---- missões
    let mut missoes: Vec<Value> = vec![];
    let mut da_missao: HashMap<String, usize> = HashMap::new();
    let mut objetivos: Vec<([f64; 3], String, String, usize)> = vec![];
    // História primeiro, do prólogo aos finais; depois, cada tipo na ordem dos números.
    let lista = |c: &str| (["prologue/", "main_quest/act", "ep1/main", "epilogues/", "side_quest/"].iter().position(|p| c.contains(p)).unwrap_or(9), c.to_string());
    let mut quais: Vec<_> = d.e.iter().filter(|e| &*e.classe == "gameJournalQuest").collect();
    quais.sort_by_cached_key(|e| lista(&e.caminho));
    for e in quais {
        let n = t.de(e.v.g("title")).to_string();
        if n.is_empty() || e.caminho.ends_with("_reward") || e.caminho.contains("/templates/") || e.caminho.contains("game_version") || e.caminho.contains("_test") { continue; }
        let tipo = e.v.g("type").s();
        let (c, cid) = match tipo { "" | "MainQuest" => (tr("História"), "MainQuest"), "SideQuest" => (tr("Secundárias"), "SideQuest"), "StreetStory" => (tr("Serviços"), "StreetStory"), "Contract" => (tr("Crimes denunciados"), "Contract"), "CyberPsycho" => (tr("Ciberpsicopatas"), "CyberPsycho"), "CourierSideQuest" | "CourierQuest" => (tr("Entregas de Dogtown"), "Courier"), "VehicleQuest" | "ApartmentQuest" => (tr("Veículos e apartamentos"), "Vehicle"), _ => (tr("Trabalhos menores"), "MinorQuest") };
        let k = missoes.len();
        // Objetivos na ordem do diário, com o lugar de cada um.
        let (mut passos, mut ps, mut pilha) = (vec![], vec![], e.dentro.iter().rev().copied().collect::<Vec<_>>());
        let mut resumo = String::new();
        while let Some(j) = pilha.pop() {
            let o = &d.e[j];
            match &*o.classe {
                "gameJournalQuestObjective" => { let s = t.de(o.v.g("description")).to_string(); if !s.is_empty() && !s.contains('{') && !passos.iter().any(|p: &Value| p[1] == s) { passos.push(json!([red::diario::hash(&o.caminho).to_string(), s])); } let mut dentro = o.dentro.clone(); while let Some(q) = dentro.pop() { let x = &d.e[q]; dentro.extend(&x.dentro); if let Some(v) = onde.get(&red::diario::hash(&x.caminho)) { for p in v { ps.push((*p, o.caminho.to_string(), s.clone())); } } } }
                "gameJournalQuestDescription" => { if resumo.is_empty() { resumo = t.de(o.v.g("description")).into(); } }
                _ => {}
            }
            pilha.extend(o.dentro.iter().rev());
        }
        // Os que o roteiro não liga ficam no fim.
        let vez = |h: u32| ordem.get(&h).copied().unwrap_or(usize::MAX);
        passos.sort_by_key(|p: &Value| vez(p[0].as_str().and_then(|h| h.parse().ok()).unwrap_or(0)));
        ps.sort_by_key(|p: &([f64; 3], String, String)| vez(red::diario::hash(&p.1)));
        let ds = e.v.g("districtID").s();
        let f = m.chaves.de(encerra(&e.caminho));
        missoes.push(json!({ "id": &*e.caminho, "n": n, "c": c, "cid": cid, "pai": null, "f": f, "premios": [], "passos": passos, "s": if ds.is_empty() { String::new() } else { m.nome_distrito(tweak::id(ds)) }, "r": resumo }));
        da_missao.insert(e.caminho.to_string(), k);
        objetivos.extend(ps.into_iter().map(|(p, c, s)| (p, c, s, k)));
    }

    // ---- pontos de interesse
    let mut com_ponto = HashSet::new();
    let mut lojas: HashMap<&str, usize> = HashMap::new();
    for e in &d.e {
        if &*e.classe != "gameJournalPointOfInterestMappin" { continue; }
        let pasta = e.caminho.rsplit('/').nth(1).unwrap_or("");
        // Os vendedores de carro na rua saíram do jogo na 2.0: hoje são os terminais.
        if pasta == "vehicles" || e.caminho.contains("_entry_mappin") { continue; }
        let Some(p) = lugar(&e.caminho) else { continue };
        let v = vista(e.v.g("mappinData").g("typedVariant"));
        let Some((g, chave)) = variante(&v) else { continue };
        let q = e.v.g("questPath").g("realPath").s();
        let k = da_missao.get(q).copied().or_else(|| { let n = e.caminho.rsplit('/').next()?; da_missao.iter().filter(|x| x.0.rsplit('/').next() == Some(n)).map(|x| *x.1).min() });
        let g = if pasta == "minor_activities" && g == "psicopata" { "ncpd" } else if pasta == "sandbox_activities" && g == "servico" { "ncpd" } else { g };
        let oficial = |s: &str| t.de(&V::Texto(format!("UI-MappinTypes-{s}").into())).to_string();
        let (tipo, sobre) = (oficial(chave), oficial(&format!("{chave}Description")));
        let nome = match k { Some(k) => missoes[k]["n"].as_str().unwrap_or("").to_string(), None if g == "corrida" => tr("Corrida").into(), None => tipo.clone() };
        let g = match (g, k.map(|k| missoes[k]["cid"].as_str().unwrap_or("").to_string()).as_deref()) { ("secundaria", Some("SideQuest" | "MainQuest")) => "secundaria", ("secundaria", _) => "trabalho", (g, _) => g };
        // Lojas não têm o que concluir; o resto fecha com a missão ou quando o ponto se apaga.
        let f = match g { "canal" | "bar" | "roupas" | "comida" | "armeiro" | "tralha" | "farmacia" | "lamina" | "rede" | "prazer" | "medicanico" | "ilegal" | "glamcanico" | "autofixer" | "casa" | "portao" => vec![], _ => vec![match k { Some(k) => format!("j:{}|i:{}", missoes[k]["id"].as_str().unwrap(), e.caminho), None => format!("i:{}", e.caminho) }] };
        *lojas.entry(g).or_default() += 1;
        if m.marca(&[g], p, nome.clone(), f, json!({ "d": if sobre.contains('{') { String::new() } else { sobre }, "tp": if nome == tipo { String::new() } else { tipo }, "mi": k, "id": e.caminho.rsplit('/').next() })) && let Some(k) = k { com_ponto.insert(k); }
    }
    // Missões sem ponto próprio: vale o lugar do primeiro objetivo.
    for (k, q) in missoes.iter().enumerate() {
        if com_ponto.contains(&k) { continue; }
        let Some((p, ..)) = objetivos.iter().find(|o| o.3 == k) else { continue };
        let g = match q["cid"].as_str().unwrap_or("") { "MainQuest" => "historia", "SideQuest" => "secundaria", "StreetStory" => "servico", "Contract" => "ncpd", "CyberPsycho" => "psicopata", "Courier" => "entrega", _ => "trabalho" };
        m.marca(&[g], *p, q["n"].as_str().unwrap_or("").into(), vec![encerra(q["id"].as_str().unwrap())], json!({ "d": q["r"], "mi": k }));
    }
    let mut vistos = HashSet::new();
    for (p, c, s, k) in &objetivos {
        if s.is_empty() || s.contains('{') || !vistos.insert((k, s, (p[0] / 6.0) as i32, (p[1] / 6.0) as i32)) { continue; }
        m.marca(&["objetivo"], *p, s.clone(), vec![format!("j:{c}|j:{}", missoes[*k]["id"].as_str().unwrap())], json!({ "d": missoes[*k]["n"], "mi": k }));
    }

    // ---- viagem, recipientes e aparelhos
    let mut viagens = BTreeMap::new();
    let (mut metros, mut terminais) = (HashSet::new(), HashSet::new());
    // Quantos recipientes têm cada item: o que só existe em um ou dois é um achado.
    fn junta(w: &Tweak, r: u64, n: usize, o: &mut Vec<(u64, f64)>) { if n > 6 { return; } for i in w.c(r, "lootItems").l() { o.push((w.c(i.u(), "itemID").u(), w.c(i.u(), "dropChance").n())); } for i in w.c(r, "lootTableInclusions").l() { junta(w, i.u(), n + 1, o); } }
    let mut quantos = HashMap::<u64, usize>::new();
    let dentro: HashMap<u64, Vec<(u64, f64)>> = saques.iter().map(|(k, s)| { let mut o = vec![]; for i in &s.itens { junta(&w, *i, 0, &mut o); } o.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1))); o.dedup_by_key(|x| x.0); for i in &o { *quantos.entry(i.0).or_default() += 1; } (*k, o) }).collect();
    let mut postos = HashSet::new();
    let (mut sorteio, mut vazios) = (HashMap::<&str, u64>::new(), BTreeMap::<&str, usize>::new());
    for n in &nos { match n {
        No::Viagem(r, p, metro) => { viagens.entry(*r).or_insert(*p); if *metro { metros.insert(*r); } else { terminais.insert(*r); } }
        No::Outro(g, nome, p, id, dn) => { if postos.insert(*id) { let d = match *g { "relic" => tr("Conecte-se para ganhar pontos do Relic."), "coleta" => tr("Vende e guarda itens."), _ => "" }; m.marca(&[g], *p, tr(nome).into(), vec![], json!({ "d": d, "id": if *g == "relic" { dn.as_str() } else { "" } })); } }
        No::Coisa { modelo, arquivo, id, p, item, consulta } => {
            if !postos.insert(*id) { continue; }
            let consulta = if *consulta != 0 { *consulta } else { *sorteio.entry(arquivo).or_insert_with(|| consulta_do_modelo(l, arquivo)) };
            if sem_sorteio(&w, *item, consulta) { *vazios.entry(modelo).or_default() += 1; continue; }
            let f = format!("b:{id}");
            let acao = w.c(w.c(*item, "itemSecondaryAction").u(), "journalEntry").s();
            if m.tem(*item, "Shard") && !acao.is_empty() {
                let Some(e) = d.achar(acao) else { continue };
                let (titulo, texto) = (t.de(e.v.g("title")).replace('\n', " "), t.de(e.v.g("description")).to_string());
                if titulo.is_empty() && texto.is_empty() { continue; }
                let titulo = if titulo.is_empty() { tr("Caco sem título").to_string() } else { titulo };
                let k = format!("s{}", red::diario::hash(acao));
                let c = m.chaves.de(format!("v:{acao}"));
                m.itens.entry(k.clone()).or_insert_with(|| json!({ "n": titulo, "g": "fragmento", "tp": tr("Caco"), "d": texto, "ids": [k] }));
                m.marca(&["fragmento"], *p, titulo, vec![format!("{f}|v:{acao}")], json!({ "i": [[k, 1, c]] }));
                continue;
            }
            let Some((g, nome)) = recipiente(modelo) else { continue };
            // O item preso ao objeto e os garantidos da lista.
            let mut certos: Vec<(u64, bool)> = (*item != 0).then_some((*item, true)).into_iter().collect();
            for (i, c) in &dentro[id] { if *c >= 1.0 && w.c(*i, "itemType").ha() { certos.push((*i, quantos[i] <= 3)); } }
            let raro = |m: &Monta, i: u64| !m.tem(i, "Junk") && !m.tem(i, "Shard") && (!m.tem(i, "Quest") || m.tem(i, "Clothing") || m.tem(i, "Weapon")) && !m.nome(i).is_empty();
            let mut l_i = vec![];
            let mut nomes = vec![];
            for (i, unico) in certos { if m.tem(i, "Shard") { continue; } let nm = m.nome(i); if nm.is_empty() { continue; } if unico && raro(&m, i) { let g = grupo(&m, i); if let Some(k) = g.and_then(|g| m.item(i, g)) { l_i.push(json!([k, 1, 0])); } } if !nomes.contains(&nm) && nomes.len() < 6 { nomes.push(nm); } }
            let fx = m.chaves.de(f.clone());
            for i in &mut l_i { i[2] = json!(fx); }
            let grupos: Vec<&str> = if l_i.is_empty() { if g == "solto" { continue; } vec![g] } else { vec!["achado", g] };
            m.marca(&grupos, *p, if l_i.is_empty() { tr(nome).into() } else { m.itens[l_i[0][0].as_str().unwrap()]["n"].as_str().unwrap().to_string() }, vec![f], json!({ "i": if l_i.is_empty() { Value::Null } else { json!(l_i) }, "d": if nomes.is_empty() || !l_i.is_empty() { String::new() } else { format!("{} {}.", tr("Tem com certeza:"), nomes.join(", ")) }, "tp": if l_i.is_empty() { "" } else { tr(nome) } }));
        }
    } }
    for (r, p) in &viagens { let n = m.nome(*r); if n.is_empty() { continue; } let metro = metros.contains(r) && !terminais.contains(r); m.marca(&["viagem"], *p, n, vec![format!("t:{r}")], json!({ "id": r.to_string(), "metro": metro.then_some(true) })); }

    println!("lugares sem nada no jogo atual {}: {vazios:?}", vazios.values().sum::<usize>());

    armas(&mut m, &missoes, &objetivos);
    veiculos(&mut m);
    let fora: BTreeSet<&str> = m.marcas.iter().filter_map(|x| x["g"][0].as_str()).collect();
    let mut conta = BTreeMap::<&str, usize>::new(); for x in &m.marcas { *conta.entry(x["g"][0].as_str().unwrap()).or_default() += 1; }
    println!("marcas {} fora {} tipos {} missões {} itens {} chaves {}\n{conta:?}", m.marcas.len(), m.fora, fora.len(), missoes.len(), m.itens.len(), m.chaves.l.len());

    let feitas: HashSet<String> = crate::icones::gravar(l, &m.figuras, saida)?.into_iter().collect();
    for (k, i) in &mut m.itens { if feitas.contains(k) { i["i"] = json!(k); } }
    println!("figuras {} de {} pedidas, {} itens sem", feitas.len(), m.figuras.len(), m.itens.values().filter(|i| i["i"].is_null() && i["g"] != "fragmento").count());
    let j = json!({ "escala": 1.0 / FOLHA.passo, "todas": true, "camadas": [{ "n": "Night City", "id": "cidade", "x": FOLHA.x, "z": -FOLHA.y, "passo": FOLHA.passo, "w": FOLHA.w, "h": FOLHA.h }], "marcas": m.marcas, "itens": m.itens, "missoes": missoes, "chaves": m.chaves.l });
    std::fs::write(saida.join("mundo.json"), j.to_string()).map_err(|e| e.to_string())
}
/// Em que aba da lista de itens cada coisa entra.
fn grupo(m: &Monta, i: u64) -> Option<&'static str> {
    if m.tem(i, "IconicWeapon") { return Some("iconica"); }
    let c = m.w.c(m.w.c(i, "itemCategory").u(), "name").s();
    let tem = |t: &str| m.tem(i, t);
    Some(if tem("Weapon") || c == "Weapon" { "arma_comum" } else if tem("Clothing") || c == "Clothing" { "roupa" } else if tem("Cyberware") || c == "Cyberware" { "cibernetica" } else if tem("Recipe") { "receita" } else if ["Gadget", "Consumable"].contains(&c) || tem("Consumable") || tem("Grenade") { return None } else { "outro" })
}
/// As armas icônicas: uma por nome, com todas as versões, de onde saem e em que missão.
fn armas(m: &mut Monta, missoes: &[Value], objetivos: &[([f64; 3], String, String, usize)]) {
    let w = m.w;
    let mut por: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    for r in w.registros.keys() { if m.tem(*r, "IconicWeapon") { let n = m.nome(*r); if !n.is_empty() { por.entry(n).or_default().push(*r); } } }
    let ids: HashSet<u64> = por.values().flatten().copied().collect();
    // Quem carrega ou vende cada uma.
    let (mut quem, mut loja, mut dele): (HashMap<u64, BTreeSet<String>>, HashMap<u64, BTreeSet<String>>, HashMap<u64, BTreeSet<String>>) = Default::default();
    let mut de: HashMap<u64, HashSet<u64>> = HashMap::new();
    for r in w.registros.keys() { for f in ["itemID", "item"] { let v = w.c(*r, f).u(); if ids.contains(&v) { de.entry(*r).or_default().insert(v); } } }
    for _ in 0..7 {
        let mut novo = vec![];
        for r in w.registros.keys() { for f in ["lootItems", "lootTableInclusions", "itemStock", "lootDrop", "primaryEquipment", "secondaryEquipment", "equipmentItems", "craftingResult", "itemID"] {
            let v = w.c(*r, f);
            let mut l: HashSet<u64> = HashSet::new();
            for x in std::iter::once(v.u()).chain(v.l().iter().map(|x| x.u())) { if let Some(i) = de.get(&x) { l.extend(i); } }
            if l.is_empty() { continue; }
            let nome = |c: &str| m.t.de(w.c(*r, c)).to_string();
            match f { "itemStock" => { let n = nome("localizedName"); if !n.is_empty() { for i in &l { loja.entry(*i).or_default().insert(n.clone()); } } } "lootDrop" => { let n = nome("fullDisplayName"); if !n.is_empty() { for i in &l { quem.entry(*i).or_default().insert(n.clone()); } } } "primaryEquipment" | "secondaryEquipment" => { let n = nome("fullDisplayName"); if !n.is_empty() { for i in &l { dele.entry(*i).or_default().insert(n.clone()); } } } _ => {} }
            novo.push((*r, l));
        } }
        let mut mudou = false;
        for (r, l) in novo { let e = de.entry(r).or_default(); for i in l { mudou |= e.insert(i); } }
        if !mudou { break; }
    }
    for (n, mut v) in por {
        v.sort_unstable();
        // A melhor versão tem a descrição mais completa.
        let id = v.iter().copied().max_by_key(|i| (m.itens.contains_key(&i.to_string()), w.c(*i, "gameplayDescription").u() != 0, std::cmp::Reverse(*i))).unwrap();
        let Some(k) = m.item(id, "iconica") else { continue };
        let ing = v.iter().find_map(|i| iconicas::ingles(w.c(*i, "displayName").u()));
        let c = m.chaves.de(v.iter().map(|i| format!("a:{i}")).collect::<Vec<_>>().join("|"));
        let sabe = ing.and_then(|e| iconicas::LISTA.iter().find(|x| x.0 == e));
        let junta = |h: &HashMap<u64, BTreeSet<String>>| v.iter().filter_map(|i| h.get(i)).flatten().cloned().collect::<BTreeSet<_>>().into_iter().take(3).collect::<Vec<_>>().join(", ");
        let (q, l, e) = (junta(&quem), junta(&loja), junta(&dele));
        let mut como = vec![];
        if let Some(s) = sabe { como.push(if idioma::ingles() { s.2 } else { s.1 }.to_string()); } else if !q.is_empty() { como.push(format!("{} {q}.", tr("Quem carrega:"))); } else if !e.is_empty() { como.push(format!("{} {e}.", tr("É a arma de:"))); }
        if !l.is_empty() { como.push(format!("{} {l}.", tr("À venda com:"))); }
        let no_mapa = m.marcas.iter().any(|x| x["i"].as_array().is_some_and(|l| l.iter().any(|i| i[0] == k.as_str())));
        if como.is_empty() && !no_mapa { como.push(tr("Os arquivos do jogo não dizem de onde ela sai.").into()); }
        let i = m.itens.get_mut(&k).unwrap();
        i["ids"] = json!(v.iter().map(|x| x.to_string()).collect::<Vec<_>>());
        i["g"] = json!("iconica"); i["n"] = json!(n); i["k"] = json!(c); i["como"] = json!(como.join(" "));
        if let Some(s) = sabe && !s.3.is_empty() && let Some(x) = missoes.iter().position(|x| x["id"].as_str().is_some_and(|c| c.ends_with(&format!("/{}", s.3)))) && let Some((p, ..)) = objetivos.iter().find(|o| o.3 == x) {
            let como = m.itens[&k]["como"].clone();
            let f = m.chaves.l[c - 1].clone();
            m.marca(&["iconica"], *p, n, vec![f], json!({ "i": [[k, 1, c]], "d": como, "da": missoes[x]["n"] }));
        }
    }
}
fn veiculos(m: &mut Monta) {
    let w = m.w;
    // O preço está na oferta do Autofixer, que só repete o nome do veículo.
    let mut preco: HashMap<String, u64> = HashMap::new();
    for r in w.registros.keys() { let (n, p) = (w.c(*r, "name"), w.c(*r, "price").u()); if p != 0 && !n.s().is_empty() { let v = w.c(p, "overrideValue").n(); if v > 0.0 { preco.insert(m.t.de(n).to_string(), v as u64); } } }
    let mut vistos: HashMap<String, String> = HashMap::new();
    for v in w.n("Vehicle.vehicle_list.list").l() {
        let id = v.u();
        let n = m.nome(id);
        if n.is_empty() { continue; }
        if let Some(i) = vistos.get(&n) { let i = m.itens.get_mut(i as &str).unwrap(); i["ids"].as_array_mut().unwrap().push(json!(format!("c{id}"))); let c = i["k"].as_u64().unwrap() as usize; m.chaves.l[c - 1] += &format!("|c:{id}"); continue; }
        let k = format!("c{id}");
        vistos.insert(n.clone(), k.clone());
        let moto = m.tem(id, "Motorcycle") || m.tem(id, "Bike");
        let p = preco.get(&n).copied();
        let c = m.chaves.de(format!("c:{id}"));
        figura(m, &k, w.c(id, "icon").u());
        let fab = m.t.de(w.c(w.c(id, "manufacturer").u(), "localizedName")).to_string();
        m.itens.insert(k.clone(), json!({ "n": n, "g": if moto { "moto" } else { "carro" }, "tp": if moto { tr("Moto") } else { tr("Carro") }, "ids": [k], "k": c, "pr": p, "fab": fab, "como": if p.is_some() { tr("À venda em qualquer terminal AUTOFIXER.") } else { tr("Não está à venda: vem de uma missão.") } }));
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn lugar_sem_lista_nao_vira_ponto() {
        let w = Tweak { valores: HashMap::new(), registros: HashMap::new(), consultas: HashMap::from([(1, vec![10, 11]), (2, vec![])]) };
        assert!(sem_sorteio(&w, 0, 9), "a lista não existe mais");
        assert!(sem_sorteio(&w, 0, 2), "a lista ficou vazia");
        assert!(!sem_sorteio(&w, 0, 1), "arma solta: ainda há o que sortear");
        assert_eq!(recipiente("grenade_token").unwrap().0, "granada");
        assert!(!sem_sorteio(&w, 7, 9), "item fixo não depende da lista");
        assert!(!sem_sorteio(&w, 0, 0), "recipiente comum não sorteia");
    }
}
