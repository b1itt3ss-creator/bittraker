//! Monta o `mundo.json`: camadas, pontos, itens, receitas, lojas, missões e coleções.
//! Cada chave de `chaves` é um sinal que o leitor do save responde: `w:` marco do mundo, `a:` objeto do nível,
//! `e:` e-mail, `c:` compêndio, `f:` peixe, `m:` mapa, `r:` receita, `i:` item, `x:` conquista.
use crate::cena::{self, Ator, Mat};
use crate::mapa::Folha;
use idioma::{tf, tr};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use unreal::pacote::Jogo;

/// Os textos do jogo num idioma, com o inglês de reserva.
pub struct Textos { l: HashMap<(String, String), String>, en: HashMap<(String, String), String> }
impl Textos {
    pub fn abrir(pasta: &Path, idioma: &str) -> Result<Textos, String> {
        let p = unreal::loja::Pak::abrir(&pasta.join("Content/Paks/pakchunk0-Windows.pak"))?;
        let le = |i: &str| p.ler(&format!("AbioticFactor/Content/Localization/Game/{i}/Game.locres")).ok_or_else(|| format!("sem os textos em {i}")).and_then(unreal::loja::locres);
        Ok(Textos { l: le(idioma)?, en: if idioma == "en" { HashMap::new() } else { le("en").unwrap_or_default() } })
    }
    /// `tabela, código e original` separados por \u{1f}, ou um texto solto.
    pub fn t(&self, v: &Value) -> String {
        let s = v.as_str().unwrap_or("");
        let mut p = s.split('\u{1f}');
        let (g, Some(k)) = (p.next().unwrap_or(""), p.next()) else { return s.trim().into() };
        let k = (g.rsplit('.').next().unwrap_or("").to_string(), k.to_string());
        self.l.get(&k).or_else(|| self.en.get(&k)).map(|t| t.as_str()).or(p.next()).unwrap_or("").replace("\r\n", "\n").trim().into()
    }
}
fn linha<'a>(v: &'a Value) -> &'a str { v["RowName"].as_str().filter(|s| *s != "None").unwrap_or("") }
fn lista<'a>(v: &'a Value) -> impl Iterator<Item = &'a Value> { v.as_array().into_iter().flatten() }
/// Todas as linhas citadas sob `campo`, em qualquer profundidade.
fn cata(v: &Value, campo: &str, o: &mut Vec<String>) {
    match v {
        Value::Object(m) => for (k, x) in m { if k == campo { match x { Value::Array(l) => o.extend(l.iter().map(|x| linha(x).to_string())), x => o.push(linha(x).into()) } } else { cata(x, campo, o); } },
        Value::Array(l) => l.iter().for_each(|x| cata(x, campo, o)),
        _ => {}
    }
    o.retain(|s| !s.is_empty());
}
type Tab = BTreeMap<String, Value>;
/// Uma tabela pelo nome: as pastas delas mudam de uma versão do jogo para outra.
fn tab(j: &Jogo, n: &str) -> Result<Tab, String> {
    let fim = format!("/{}", n.to_lowercase());
    let c = j.loja.nomes.keys().find(|k| k.contains("/content/blueprints/") && k.ends_with(&fim)).ok_or_else(|| format!("tabela {n} não existe"))?;
    Ok(j.tabela(&format!("/Game{}", &c[c.find("/content/").ok_or("tabela fora do conteúdo")? + 8..]))?.into_iter().collect())
}

/// O que se guarda de cada objeto do nível: o resto pesa e não é usado.
const CAMPOS: [&str; 39] = ["DropRow", "ItemsGrantedOnPickup", "InitialContainerLoot", "InteractionLoot", "WorldFlagToAppear", "WorldFlagToDisappear", "NarrativeNPC_ConversationRow", "TradeRow", "Emails", "MapRow", "CompendiumRow", "QuestRow", "Achievement", "AchievementWhenUnlocked", "KeyItem", "RequiredFixItItem", "Item Name", "WorldFlag", "NPCSpawnTags", "NPCRow", "MyTeleporterID", "DestinationTeleporterID", "StationName", "FishingZone", "ButtonName", "WorldFlagRequirements", "ItemsInStock", "ObjectDisplayText", "DeconstructedItemData", "DisablePermanentlyFlag", "WorldFlagRequiredToSpawnAnything", "bHidden", "KeypadSecurityLevel", "bShouldSave", "AllowRespawnAfterDays", "WorldFlagToTriggerOnUse", "AchievementOnInteract", "CustomizationUnlocks", "IsInteractable"];
pub fn poda(mut a: Vec<Ator>) -> Vec<Ator> {
    a.retain(|a| !matches!(curta(&a.classe), "SimpleDoor_ParentBP" | "BuildZone" | "ElevatorZone" | "CableActor" | "DebugTeleport"));
    for x in &mut a { x.v.retain(|k, _| CAMPOS.contains(&k.as_str())); }
    a
}
/// `/Game/Blueprints/…/Nome.Nome_C` ou `/Game/…/Nome` -> `Nome`.
fn curta(c: &str) -> &str { let c = c.rsplit('/').next().unwrap_or(c); c.split('.').next().unwrap_or(c) }

/// O nome de cada nível dentro do setor. Os que são o setor inteiro ficam de fora.
const AREAS: [(&str, &str); 27] = [("Facility_Office1", "Escritórios, nível 1"), ("Facility_Office2", "Escritórios, nível 2"), ("Facility_Office3", "Escritórios, nível 3"), ("Facility_Office4", "Escritórios, nível 4"), ("Facility_MFWest", "Fabricação"), ("Facility_MFMines", "Minas"), ("Facility_MFFoundry", "Fundição"), ("Facility_MFHQ", "Administração da fabricação"), ("Facility_MFMaggot", "Intrusão"),
    ("Facility_Labs", "Laboratórios"), ("Facility_Labs_Adjustment", "Ala de ajuste"), ("Facility_Labs_Control", "Centro de controle"), ("Facility_Containment", "Contenção"), ("Facility_Pens", "Celas de contenção"), ("Facility_Parking", "Depósito de veículos"), ("Facility_Dam", "Barragem"), ("Facility_Dam_Central", "Central da barragem"), ("Facility_Dam_Waterfall", "Cachoeira"),
    ("Facility_Dam_Hydroplant", "Usina"), ("Facility_Dam_Lower", "Câmara inferior"), ("Facility_Reservoir", "Reservatório"), ("Facility_Pool", "Piscina"), ("Facility_DarkFusion", "Entrada dos reatores"), ("Facility_DF_Central", "Central dos reatores"), ("Facility_Botanical", "Ala Botânica"), ("Facility_Fracture", "Fragmentos"), ("Facility_Plant", "Serviços de energia")];
/// Setores e mundos: o grupo de cada um na lista da página. A ordem é a da história.
const SETORES: [(&str, &str, &str); 35] = [("vignette_intro", "Instalação", ""), ("sector_office_label", "Instalação", ""), ("sector_manufacturing", "Instalação", ""), ("sector_labs", "Instalação", ""), ("sector_security", "Instalação", ""), ("sector_dam", "Instalação", ""), ("sector_plant", "Instalação", ""), ("sector_fusion", "Instalação", ""), ("sector_residence", "Instalação", ""), ("sector_fracture", "Instalação", ""),
    ("vignette_anteverse", "Anteversos", ""), ("vignette_anteverse_b", "Anteversos", ""), ("vignette_anteverse_c", "Anteversos", ""), ("vignette_flathill", "Mundos dos portais", ""), ("vignette_warehouse", "Mundos dos portais", ""), ("vignette_train", "Mundos dos portais", ""), ("vignette_mirrorworld", "Mundos dos portais", ""), ("vignette_voussoir", "Mundos dos portais", "Voussoir"), ("vignette_salem", "Mundos dos portais", ""), ("vignette_nightrealm", "Mundos dos portais", ""),
    ("vignette_rise", "Mundos dos portais", ""), ("vignette_distantshore", "Mundos dos portais", ""), ("V_Tile", "Mundos dos portais", "O salão de azulejos"), ("vignette_thewall", "Mundos dos portais", ""), ("staff_processing", "Mundos dos portais", ""), ("vignette_arcade", "Mundos dos portais", "Cordilheira Real"), ("vignette_shadowgate", "Mundos dos portais", "Shadowgate"), ("vignette_inquisition", "Mundos dos portais", ""), ("vignette_botanical", "Mundos dos portais", ""), ("vignette_signal", "Mundos dos portais", ""),
    ("vignette_snowglobe", "Mundos dos portais", ""), ("H_Cabin", "Mundos dos portais", "Cabana"), ("vignette_h_garden", "Mundos dos portais", ""), ("vignette_h_torii", "Mundos dos portais", "Santuário Torii"), ("vignette_southisland", "Mundos dos portais", "")];

/// Classes que viram ponto com nome próprio: `[começo da classe, grupo, nome]`.
const CLASSES: &[(&str, &str, &str)] = &[
    ("Deployed_TheRedChair", "conquista", "IS-0018, a cadeira vermelha"), ("Deployable_IS0083", "conquista", "IS-0083, o fliperama"),
    ("Elevator_", "elevador", "Elevador"), ("BucketElevator_Spline_BP", "elevador", "Elevador"), ("SecurityDoor", "porta", "Porta de segurança"), ("CinematicSecurityDoor", "porta", "Porta de segurança"), ("BlastDoor", "porta", "Porta blindada"), ("Button_ValveWheel", "botao", "Válvula"), ("Button_Generic", "botao", "Botão"), ("Button_ORDER", "botao", "Botão da Ordem"), ("Button_DFWarReactor", "botao", "Botão do reator"),
    ("VehicleSpawn_Forklift", "veiculo", "Empilhadeira"), ("VehicleSpawn_SUV", "veiculo", "Utilitário"), ("VehicleSpawn_SecurityCart", "veiculo", "Carrinho da segurança"), ("VehicleSpawn_VOTV_ATV", "veiculo", "Quadriciclo"), ("VehicleSpawn_", "veiculo", "Veículo"), ("VehicleRecallStation", "veiculo", "Ponto de chamada de veículos"),
    ("Deployed_JumpPad_", "salto", "Trampolim"), ("Teleporter_WaterPipe_BP", "portal", "Cano de água"), ("DistantShorePortal", "portal", "Vaso com portal"), ("VendingMachine_", "maquina", "Máquina de venda"), ("Slushie_Machine_BP", "maquina", "Máquina de raspadinha"), ("CoffeeMachine_", "maquina", "Máquina de café"), ("Deployed_WaterCooler", "agua", "Bebedouro"), ("Deployed_WaterTank", "agua", "Tanque de água"), ("Faucet_", "agua", "Torneira"),
    ("Toilet_", "banheiro", "Banheiro"), ("Deployed_VOTV_Toilet", "banheiro", "Banheiro"), ("Stove_", "fogao", "Fogão"), ("PowerSocket_", "tomada", "Tomada"), ("LeyakSafetyZone", "seguro", "Lugar protegido do Leyak"), ("ReaperSafetyZone", "seguro", "Lugar protegido do Ceifador"), ("RadioactiveZone", "radiacao", "Área com radiação"), ("SectorGenerator_BP", "energia", "Gerador do setor"),
    ("Pickup_VWinter_Coin", "moeda", ""), ("Pickup_VWinter_Star", "moeda", ""), ("ShadowBossSpawn", "chefe", "Sombra"), ("PowerLeechBossSpawn_BP", "chefe", "Sanguessuga de energia"), ("PhoneBoothSpawn_BP", "outro", "Cabine telefônica"), ("SIGNAL_SignPost_BP", "outro", "Placa"), ("Deployed_CraftingBench", "bancada", "Bancada"), ("BP_ContainmentCell_Dropoff", "outro", "Entrega da cela de contenção"),
];
/// Quem conta como chefe entre os pontos de inimigos.
const CHEFES: [&str; 20] = ["WinterSprite_BOSS", "Pillager_Preacher", "Tarasque", "Behemoth", "DarkwaterBeast", "Thespian", "Yeti", "Bigfoot", "DARKLENS", "Heavy_BannerSpeech", "Snowman", "Reaper_S2War", "MusketeerGuard", "Gatekeeper_Heavy", "BogMan", "Pillager_LowRankPreacher", "DARKLENS_Mage", "DARKLENS_Witch", "DARKLENS_Heavy", "DARKLENS_Chieftain"];

#[derive(Default)]
struct Chaves { v: Vec<String>, m: HashMap<String, usize> }
impl Chaves { fn n(&mut self, k: String) -> usize { if let Some(i) = self.m.get(&k) { return *i; } self.v.push(k.clone()); self.m.insert(k, self.v.len()); self.v.len() } }

/// O grupo de um item na página, pela tabela em que ele mora e pelas marcas dele.
fn grupo(x: &Value, tabela: &str) -> &'static str {
    let m: Vec<&str> = lista(&x["GameplayTags"]).filter_map(|t| t.as_str()).collect();
    let tem = |t: &str| m.iter().any(|x| *x == t || x.starts_with(&format!("{t}.")));
    let onde = x["EquipmentData"]["EquipSlot"].as_str().unwrap_or("");
    match tabela {
        _ if tem("Item.Ammo") => "municao",
        _ if tem("Item.BookReadable") => "livro",
        _ if tem("Item.Medical") => "remedio",
        "Pets" => "bicho",
        "Weapons" if tem("Item.Throwable") || tem("Item.grenade") => "arremesso",
        "Weapons" => "arma",
        _ if tem("Item.grenade") || tem("Item.Throwable") => "arremesso",
        "Gear" => if onde.ends_with("_Trinket") { "amuleto" } else if onde.ends_with("_Backpack") { "mochila" } else if ["_Hacker", "_Wristwatch", "_Headlamp"].iter().any(|s| onde.ends_with(s)) || onde == "InventoryBackpack" { "ferramenta" } else { "armadura" },
        "Plants" => "planta",
        _ if tem("Item.Fish") => "peixe",
        "FoodAndGibs" => if tem("Item.Food") || x["ConsumableData"]["HungerFill"].as_f64().unwrap_or(0.0) > 0.0 { "comida" } else { "biologico" },
        "Deployables_CraftingBenches" => "bancadas",
        "Deployables" | "Deployables_Small" => "movel",
        _ if tem("Tool") => "ferramenta",
        _ if tem("Item.Distillation") || tem("Item.Tincture") || tem("Item.WeaponCoating") || tem("Item.Resource.Distillable") && tabela == "Craftables" => "quimica",
        _ => "material",
    }
}

pub fn montar(j: &Jogo, pasta: &Path, folhas: &mut [Folha], idioma: &str) -> Result<(String, Vec<String>), String> {
    let t = Textos::abrir(pasta, idioma)?;
    let mut ch = Chaves::default();

    // ---- itens
    // As linhas vêm das tabelas originais: a que junta todas perde as traduções.
    let mut global = Tab::new();
    let mut de: HashMap<String, &str> = HashMap::new();
    for n in ["Craftables", "Deployables", "Deployables_CraftingBenches", "Deployables_Small", "FoodAndGibs", "Gear", "Pets", "Pickups", "Plants", "Weapons"] { for (k, v) in tab(j, &format!("ItemTable_{n}"))? { de.entry(k.clone()).or_insert(n); global.entry(k).or_insert(v); } }
    let (mut icones, mut icone): (Vec<String>, HashMap<String, usize>) = Default::default();
    let mut itens: BTreeMap<String, Value> = BTreeMap::new();
    let subst = tab(j, "ItemTable_RecipeSubstitutes")?;
    for (k, x) in &global {
        let n = t.t(&x["ItemName"]);
        if n.is_empty() || k == "ITEM_MISSING" { continue; }
        let ic = x["InventoryIcon"].as_str().unwrap_or("").to_string();
        let i = if ic.is_empty() || ic.contains("missing") { None } else { Some(*icone.entry(ic.clone()).or_insert_with(|| { icones.push(ic); icones.len() - 1 })) };
        let f = |c: &str| x[c].as_f64().unwrap_or(0.0);
        let (arma, eq, com) = (&x["WeaponData"], &x["EquipmentData"], &x["ConsumableData"]);
        let mut a: Vec<(&str, f64)> = vec![];
        if x["IsWeapon"] == json!(true) { a.push(("Dano", arma["DamagePerHit"].as_f64().unwrap_or(0.0))); if arma["RequireAmmo"] == json!(true) { a.push(("Pente", arma["MagazineSize"].as_f64().unwrap_or(0.0))); } }
        for (n, c) in [("Armadura", "ArmorBonus"), ("Frio", "ColdResist"), ("Calor", "HeatResist"), ("Espaço", "ContainerCapacity")] { a.push((n, eq[c].as_f64().unwrap_or(0.0))); }
        for (n, c) in [("Fome", "HungerFill"), ("Sede", "ThirstFill"), ("Vida", "HealthChange"), ("Cansaço", "FatigueFill"), ("Sanidade", "SanityFill"), ("Radiação", "RadiationChange")] { a.push((n, com[c].as_f64().unwrap_or(0.0))); }
        a.extend([("Durabilidade", if x["CanLoseDurability"] == json!(true) { f("MaxItemDurability") } else { 0.0 }), ("Peso", f("Weight")), ("Pilha", if f("StackSize") > 1.0 { f("StackSize") } else { 0.0 })]);
        let a: Vec<Value> = a.into_iter().filter(|x| x.1 != 0.0).map(|(n, v)| json!([tr(n), (v * 100.0).round() / 100.0])).collect();
        let mut o = json!({ "n": n, "g": grupo(x, de.get(k).copied().unwrap_or("")), "d": t.t(&x["ItemDescription"]), "a": a });
        if let Some(i) = i { o["i"] = json!(i); }
        let s = t.t(&x["ItemFlavorText"]); if !s.is_empty() { o["fl"] = json!(s); }
        let m = arma["AmmoType"]["RowName"].as_str().unwrap_or(""); if !m.is_empty() { o["mu"] = json!(m); }
        if let Some(m) = Some(linha(&x["SalvageData"])).filter(|s| !s.is_empty()) { o["ds"] = json!(m); }
        let c = &x["CookableData"]; if c["CanBeCooked"] == json!(true) { o["cz"] = json!(linha(&c["CookedItem"])); }
        itens.insert(k.clone(), o);
    }
    let nome = |k: &str| itens.get(k).and_then(|i| i["n"].as_str()).unwrap_or(k).to_string();

    // ---- o que sai de cada lugar
    let saques: BTreeMap<String, Vec<Value>> = tab(j, "DT_Salvage")?.into_iter().map(|(k, v)| (k, lista(&v["SalvageDropItems"]).filter_map(|d| { let i = linha(&d["ItemDataTable"]); itens.contains_key(i).then(|| json!([i, d["QuantityMin"].as_i64().unwrap_or(1).max(1), d["QuantityMax"].as_i64().unwrap_or(1).max(1), (d["ChanceToDrop"].as_f64().unwrap_or(1.0) * 100.0).round() as i64])) }).collect())).collect();
    let mut usados: BTreeSet<String> = itens.values().filter_map(|i| i["ds"].as_str().map(String::from)).collect();

    // ---- missões e marcos
    let missoes = tab(j, "DT_Quests")?;
    let linhas = tab(j, "DT_QuestLines")?;
    let mut pai: HashMap<String, String> = HashMap::new();
    for (k, q) in &missoes { for s in lista(&q["SubQuests"]) { pai.insert(linha(s).into(), k.clone()); } }
    // Marco -> a missão que termina nele: é assim que se diz "aparece depois de".
    let mut marco: HashMap<String, String> = HashMap::new();
    for (k, q) in missoes.iter().filter(|(k, _)| !pai.contains_key(*k)).chain(missoes.iter().filter(|(k, _)| pai.contains_key(*k))) { let f = linha(&q["CompletionWorldFlag"]); if !f.is_empty() { marco.entry(f.into()).or_insert_with(|| { let _ = k; t.t(&q["QuestText"]) }); } }

    // ---- quem ensina cada receita
    let conversas = tab(j, "DT_NPC_Conversations")?;
    let emails = tab(j, "DT_Emails")?;
    let compendio = tab(j, "DT_Compendium")?;
    let mut ensina: BTreeMap<String, Vec<Value>> = BTreeMap::new();
    let mut anota = |r: &str, tipo: &str, quem: &str, n: String| { let l = ensina.entry(r.into()).or_default(); let v = json!([tipo, quem, n]); if !l.contains(&v) { l.push(v); } };
    for (k, c) in &conversas { let mut l = vec![]; cata(c, "RecipesToUnlock", &mut l); for r in l { anota(&r, "npc", k, t.t(&c["NPCName"])); } }
    for (k, e) in &emails { let mut l = vec![]; cata(e, "RecipeToUnlock", &mut l); cata(e, "RecipesToUnlock", &mut l); for r in l { anota(&r, "email", k, t.t(&e["SubjectLineText"])); } }
    for (k, c) in &compendio { let mut l = vec![]; cata(&c["Sections"], "RecipesToUnlock", &mut l); for r in l { anota(&r, "compendio", k, t.t(&c["Title"])); } let mut l = vec![]; if c["bHasKillRequirementSection"] == json!(true) { cata(&c["KillRequirementSection"], "RecipesToUnlock", &mut l); } for r in l { anota(&r, "mata", k, format!("{} ×{}", t.t(&c["Subtitle"]), c["KillRequirementSection"]["RequiredCount"])); } }
    let mut peixes = vec![];
    let tp = tab(j, "DT_Fish")?;
    for (k, p) in &tp { let r = linha(&p["RecipeToUnlock"]); if !r.is_empty() { anota(r, "peixe", k, nome(linha(&p["NormalItemRow"]))); } }
    for (_, s) in tab(j, "DT_SkillRecipes")? { let r = linha(&s["PerkBuffID"]); if !r.is_empty() { anota(r, "pericia", s["Skill"].as_str().unwrap_or(""), s["LevelGainedAt"].to_string()); } }

    // ---- receitas
    let mut receitas: BTreeMap<String, Value> = BTreeMap::new();
    let ing = |v: &Value| -> Vec<Value> { lista(v).filter(|i| !linha(&i["Item"]).is_empty()).map(|i| json!([linha(&i["Item"]), i["Count"].as_i64().unwrap_or(1)])).collect() };
    for (n, tipo) in [("DT_Recipes", ""), ("DT_SoupRecipes", "sopa"), ("DT_ChemistryRecipes", "quimica"), ("DT_BrewingRecipes", "bebida")] {
        for (k, r) in tab(j, n)? {
            let i = linha(&r["ItemToCreate"]);
            if !itens.contains_key(i) { continue; }
            for l in lista(&r["LinkedRecipesToUnlock"]) { let l = linha(l); if !l.is_empty() { ensina.entry(l.into()).or_default().push(json!(["receita", k, nome(i)])); } }
            receitas.insert(k.clone(), json!({ "i": i, "q": r["CountToCreate"].as_i64().unwrap_or(1), "de": ing(&r["RecipeItems"]), "b": lista(&r["BenchesRequired"]).map(linha).filter(|b| itens.contains_key(*b)).collect::<Vec<_>>(), "c": if tipo.is_empty() { r["Category"].as_str().unwrap_or("") } else { tipo }, "s": r["NotUnlockableByPickup"] == json!(true), "k": ch.n(format!("r:{k}")) }));
        }
    }
    for (k, l) in ensina { if let Some(r) = receitas.get_mut(&k) { r["en"] = json!(l); } }
    let melhorias: Vec<Value> = tab(j, "DT_ItemUpgrades")?.values().filter(|u| itens.contains_key(linha(&u["InputItem"])) && itens.contains_key(linha(&u["OutputItem"]))).map(|u| json!([linha(&u["InputItem"]), linha(&u["OutputItem"]), ing(&u["RequiredItems"])])).collect();
    let bancada: Vec<Value> = tab(j, "DT_BenchUpgrades")?.values().map(|u| json!([t.t(&u["DisplayName"]), t.t(&u["DisplayDescription"]), ing(&u["RequiredItems"])])).collect();

    // ---- lojas
    let mut lojas: BTreeMap<String, Value> = BTreeMap::new();
    let tl = tab(j, "DT_NPC_TraderItems")?;
    let vende = |k: &str| tl.get(k).map(|l| json!({ "v": lista(&l["BuyableItems"]).filter(|b| itens.contains_key(linha(&b["Output"]["Item"]))).map(|b| { let f = linha(&b["WorldFlagToMakeAvailable"]); json!([linha(&b["Output"]["Item"]), b["Output"]["Count"].as_i64().unwrap_or(1), b["AvailableStock"].as_i64().unwrap_or(-1), if f.is_empty() { json!(null) } else { json!([f, marco.get(f)]) }]) }).collect::<Vec<_>>(), "a": ing(&l["TradeableItems"]) }));
    let donos = tab(j, "DT_NPC_Traders")?;
    for (k, v) in &donos { if let Some(l) = vende(linha(&v["NPCTradeInventory"])) { lojas.insert(k.clone(), l); } }

    // ---- bichos
    let bichos = tab(j, "DT_NPCList")?;
    let mut marcas_bicho: HashMap<String, Vec<String>> = HashMap::new();
    for s in tab(j, "DT_NPCSpawns")?.values() { let n: Vec<String> = lista(&s["SpawnEntries"]).map(|e| linha(&e["NPCToSpawn"]).to_string()).filter(|x| !x.is_empty()).collect(); for m in lista(&s["SpawnTags"]) { marcas_bicho.insert(m.as_str().unwrap_or("").into(), n.clone()); } }
    let mut fauna: BTreeMap<String, Value> = BTreeMap::new();
    for (k, b) in &bichos {
        let vida: f64 = ["HP_Head", "HP_LeftArm", "HP_LeftLeg", "HP_RightArm", "HP_RightLeg", "HP_Torso"].iter().filter_map(|c| b[*c].as_f64()).sum();
        let mut s: Vec<String> = lista(&b["PotentialLootWhenKilled"]).map(|l| linha(l).to_string()).filter(|l| saques.contains_key(l)).collect();
        let g = linha(&b["GibInfo"]["GibSalvage"]).to_string(); if saques.contains_key(&g) { s.push(g); }
        usados.extend(s.iter().cloned());
        let c = |c: &str| lista(&b[c]["TagDictionary"]).filter_map(|t| t["TagName"].as_str()).map(String::from).collect::<Vec<_>>();
        fauna.insert(k.clone(), json!({ "n": t.t(&b["DisplayName"]), "v": vida, "dano": b["MeleeAttackDamagePerHit"], "s": s, "c": linha(&b["CompendiumKill"]), "fr": c("DamageWeaknesses"), "re": c("DamageResistances"), "im": c("DamageImmunities") }));
    }

    // ---- pontos
    let mut geral = cena::ler(j, "/Game/Maps/Facility", &Mat::NADA)?.atores;
    geral = poda(geral);
    for a in geral { let k = folhas.iter().position(|f| f.dentro(a.p)).or_else(|| folhas.iter().position(|f| f.beira(a.p))); if let Some(k) = k { folhas[k].atores.push(("Facility".into(), a)); } }
    let mut destino: HashMap<String, (usize, [f64; 3])> = HashMap::new();
    for (i, f) in folhas.iter().enumerate() { for (_, a) in &f.atores { if let Some(m) = a.v.get("MyTeleporterID").and_then(|v| v.as_str()).filter(|s| !s.is_empty()) { destino.insert(m.to_lowercase(), (i, a.p)); } } }
    let nome_setor = |f: &Folha| { let x = SETORES.iter().find(|x| x.0 == f.setor); let n = x.map_or("", |x| x.2); if n.is_empty() { t.t(&json!(format!("StringTable_Locations\u{1f}{}\u{1f}", f.setor))) } else { tr(n).to_string() } };
    let nomes: Vec<String> = folhas.iter().map(nome_setor).collect();
    let zonas = tab(j, "DT_FishingZones")?;
    let area = |n: &str| match n { "Facility_DF_Labs" => t.t(&json!("StringTable_Locations\u{1f}sector_reactor_dusk\u{1f}")), "Facility_DF_War" => t.t(&json!("StringTable_Locations\u{1f}sector_reactor_gale\u{1f}")), "Facility_DF_Overgrowth" => t.t(&json!("StringTable_Locations\u{1f}sector_reactor_mist\u{1f}")), "Facility_DF_RadWaste" => t.t(&json!("StringTable_Locations\u{1f}sector_reactor_cloud\u{1f}")), n => AREAS.iter().find(|a| a.0 == n).map_or("", |a| tr(a.1)).to_string() };
    let do_mapa = |k: &str| { let s = |s: &str| t.t(&json!(format!("StringTable_Locations\u{1f}{s}\u{1f}"))); match k { "Map_MF" => area("Facility_MFWest"), "Map_Lab" => area("Facility_Labs"), "Map_Security" => s("sector_security"), "Map_Reactors" => s("sector_fusion"), "Map_Residence" => s("sector_residence"), k => area(&k.replace("Map_", "Facility_")) } };
    // Quem vende: o nome de cada um e as conversas dele.
    let mascate: HashMap<String, &String> = donos.iter().filter_map(|(k, v)| { let n = conversas.get(linha(&v["NPCConversation"])).map(|c| t.t(&c["NPCName"])).filter(|n| !n.is_empty()).unwrap_or_else(|| t.t(&json!(format!("StringTable_Characters\u{1f}trader_{}\u{1f}", k.to_lowercase())))); (!n.is_empty()).then_some((n, k)) }).collect();
    let mut marcas: Vec<Value> = vec![];
    let mut pescas: BTreeSet<(usize, String, i64, i64)> = BTreeSet::new();
    for (i, f) in folhas.iter().enumerate() { for (nivel, a) in &f.atores {
        let c = curta(&a.classe);
        let v = |k: &str| a.v.get(k).unwrap_or(&Value::Null);
        let l = |k: &str| a.v.get(k).map_or("", linha);
        let mut m = Map::new();
        let mut g: Vec<&str> = vec![];
        let mut n = String::new();
        let mut d: Vec<String> = vec![];
        let ator = format!("a:{nivel}.{}", a.nome);
        let mut feito: Vec<usize> = vec![];
        let depois = |f: &str| marco.get(f).cloned();
        if !l("QuestRow").is_empty() {
            let q = l("QuestRow"); let Some(x) = missoes.get(q) else { continue };
            g.push("missao"); n = t.t(&x["QuestText"]); d.push(t.t(&x["QuestDescription"])); m.insert("mi".into(), json!(q));
            let k = linha(&x["CompletionWorldFlag"]); if !k.is_empty() { feito.push(ch.n(format!("w:{k}"))); }
        } else if c == "Trigger_Achievement" {
            let k = l("Achievement"); g.push("conquista"); m.insert("cq".into(), json!(k)); feito.push(ch.n(format!("x:{k}"))); n = tr("Conquista").into();
        } else if c.starts_with("Trigger_Compendium") {
            let k = l("CompendiumRow"); let Some(x) = compendio.get(k) else { continue };
            g.push("compendio"); n = [t.t(&x["Subtitle"]), t.t(&x["Title"])].into_iter().find(|s| !s.is_empty()).unwrap_or_default(); feito.push(ch.n(format!("c:{k}"))); m.insert("cp".into(), json!(k));
        } else if c.starts_with("BP_Teleporter") || c.starts_with("Destructible_PortablePortal") {
            let para = v("DestinationTeleporterID").as_str().unwrap_or("").to_lowercase();
            let Some((k, p)) = destino.get(&para) else { continue };
            g.push("portal"); feito.push(ch.n(ator));
            n = if *k == i { tr("Passagem").into() } else { tf!("Portal para {}", nomes[*k]) };
            let q = folhas[*k].ponto(*p); m.insert("vai".into(), json!([q[0], q[1], k, folhas[*k].andar(p[2])]));
        } else if c == "TramSystem_Station" { g.push("bonde"); n = tf!("Estação de bonde: {}", t.t(v("StationName")));
        } else if c.starts_with("Button_Keypad") {
            g.push("teclado"); feito.push(ch.n(ator)); n = tr("Teclado").into();
            let k = match v("KeypadSecurityLevel").as_i64().unwrap_or(0) { 0 => "keypad_hacker".to_string(), 5 => "Gatekey".into(), n => format!("keypad_hacker_t{}", n + 1) };
            if itens.contains_key(&k) { n = tf!("Teclado: {}", nome(&k)); m.insert("pr".into(), json!([k])); }
        } else if c.starts_with("Fixit_") {
            g.push("conserto"); n = t.t(v("Item Name")); if n.is_empty() { n = tr("Conserto").into(); }
            let p = l("RequiredFixItItem"); if itens.contains_key(p) { d.push(tf!("Precisa de: {}.", nome(p))); m.insert("pr".into(), json!([p])); }
            let k = l("WorldFlag"); if !k.is_empty() { feito.push(ch.n(format!("w:{k}"))); }
        } else if c.starts_with("NPCSpawn_Trader") || c == "Trader_LabDispenser" || c == "TraderDepositBox_ParentBP" {
            g.push("loja");
            let k = if c == "Trader_LabDispenser" { let k = l("TradeRow").to_string(); if let Some(x) = vende(&k) { lojas.entry(k.clone()).or_insert(x); } n = tr("Máquina de troca do laboratório").into(); k } else { let k = l("NPCRow").to_string(); n = mascate.iter().find(|x| *x.1 == &k).map_or(k.clone(), |x| x.0.clone()); if c.starts_with("NPCSpawn") { d.push(tr("Passa por aqui de vez em quando.").into()); } k };
            m.insert("lj".into(), json!(k));
            if let Some(x) = depois(l("WorldFlag")).or_else(|| lista(&donos.get(m["lj"].as_str().unwrap_or(""))?["RequiredWorldFlags"]).find_map(|f| depois(linha(f)))) { d.push(tf!("Aparece depois de: {}.", x)); }
        } else if c.starts_with("NarrativeNPC_") {
            let k = l("NarrativeNPC_ConversationRow"); let Some(x) = conversas.get(k) else { continue };
            if k.starts_with("Night_Soul") || k.starts_with("Intro_") && f.setor != "vignette_intro" { continue; }
            n = t.t(&x["NPCName"]); if n.is_empty() { continue; }
            let holo = c.contains("Hologram"); g.push(if holo { "holograma" } else { "npc" }); feito.push(ch.n(ator)); m.insert("cv".into(), json!(k));
            let mut u = vec![]; cata(x, "CompendiumEntriesToUnlock", &mut u); u.retain(|r| compendio.contains_key(r)); u.sort(); u.dedup(); if !u.is_empty() { m.insert("cu".into(), json!(u)); }
            let mut r = vec![]; cata(x, "RecipesToUnlock", &mut r); r.retain(|r| receitas.contains_key(r)); r.sort(); r.dedup(); if !r.is_empty() { m.insert("rc".into(), json!(r)); }
            if !holo { if let Some(k) = mascate.get(&n) { g.insert(0, "loja"); m.insert("lj".into(), json!(k)); } }
            let (ap, so) = (l("WorldFlagToAppear"), l("WorldFlagToDisappear"));
            if !ap.is_empty() { m.insert("ap".into(), json!(ch.n(format!("w:{ap}")))); if let Some(x) = depois(ap) { d.push(tf!("Aparece depois de: {}.", x)); } }
            if !so.is_empty() { m.insert("so".into(), json!(ch.n(format!("w:{so}")))); if let Some(x) = depois(so) { d.push(tf!("Vai embora depois de: {}.", x)); } }
        } else if c.starts_with("ComputerTerminal_") {
            let e: Vec<&str> = lista(v("Emails")).map(linha).filter(|e| emails.contains_key(*e)).collect(); if e.is_empty() { continue; }
            g.push("terminal"); n = tr("Terminal").into(); for k in &e { feito.push(ch.n(format!("e:{k}"))); } m.insert("em".into(), json!(e));
        } else if c == "MapPamphletBox_BP" {
            let k = l("MapRow"); g.push("mapa"); n = tf!("Mapa de bolso: {}", do_mapa(k)); feito.push(ch.n(format!("m:{k}")));
        } else if c == "InteractableLiquidVolume" {
            let k = l("FishingZone"); let Some(z) = zonas.get(k) else { continue };
            // Um lago tem vários volumes: basta um ponto a cada 30 metros.
            if !pescas.insert((i, k.into(), (a.p[0] / 3000.0) as i64, (a.p[1] / 3000.0) as i64)) { continue; }
            g.push("pesca"); n = tf!("Pesca: {}", t.t(&z["ZoneName"])); m.insert("zn".into(), json!(k));
        } else if c.starts_with("NPCSpawn_") {
            let s: Vec<String> = lista(v("NPCSpawnTags")).filter_map(|x| marcas_bicho.get(x.as_str()?)).flatten().cloned().collect();
            let mut s: Vec<String> = s.into_iter().filter(|x| fauna.contains_key(x)).collect(); s.dedup();
            if s.is_empty() { continue; }
            let chefe = CHEFES.iter().any(|x| c == format!("NPCSpawn_{x}")) || c.contains("DARKLENS");
            g.push(if chefe { "chefe" } else { "inimigo" }); n = fauna[&s[0]]["n"].as_str().unwrap_or("").into(); m.insert("bi".into(), json!(s));
            if chefe { let k = l("DisablePermanentlyFlag"); feito.push(ch.n(if k.is_empty() { ator } else { format!("w:{k}") })); }
        } else {
            // Recursos, recipientes, corpos e o que tem nome fixo.
            let concede: Vec<&str> = lista(v("ItemsGrantedOnPickup")).map(linha).chain([l("DropRow")].into_iter().filter(|x| !saques.contains_key(*x))).filter(|x| itens.contains_key(*x)).collect();
            let saque = [l("InitialContainerLoot"), l("DropRow"), l("InteractionLoot")].into_iter().find(|s| !s.is_empty() && *s != "loot_money" && saques.get(*s).is_some_and(|s| !s.is_empty()));
            let fixo = CLASSES.iter().find(|x| c.starts_with(x.0));
            if a.classe.contains("/Nodes/") || !concede.is_empty() {
                feito.push(ch.n(ator));
                let sx = saque.map(|s| &saques[s]);
                let certo: Vec<Value> = if concede.is_empty() { sx.into_iter().flatten().filter(|s| s[3] == json!(100)).cloned().collect() } else { concede.iter().map(|x| json!([x, 1, 1, 100])).collect() };
                let sozinho = certo.len() == 1 && sx.is_none_or(|s| s.len() == 1);
                if c.starts_with("Resource_") || sozinho && !c.starts_with("ResourceNode_") || !concede.is_empty() {
                    if certo.is_empty() && sx.is_none() { continue; }
                    let mut k: Vec<Value> = certo.iter().map(|x| json!([x[0], x[2], feito[0]])).collect();
                    if k.is_empty() { k = sx.unwrap().iter().take(1).map(|x| json!([x[0], x[2], feito[0]])).collect(); }
                    m.insert("i".into(), json!(k)); if let Some(f) = fixo { g.push(f.1); }
                } else {
                    let caixote = c.contains("Crate") || c.contains("Present");
                    g.push(if caixote { "caixote" } else { "desmonte" });
                    n = tr(match c.trim_start_matches("ResourceNode_") { "DesktopPC" | "DesktopPC_Note" => "Computador", "DesktopMonitor" => "Monitor", "HighTechMonitor" => "Monitor avançado", "Pipes" => "Canos", "HydroPipes" => "Canos da hidrelétrica", "Hydropanel" => "Painel da hidrelétrica", "WoodenPallet" => "Palete de madeira", "CementPallet" => "Palete de cimento", "ReceptorHousing" => "Caixa de receptor", "MetalVent" => "Duto de metal", "OfficePhotocopier" => "Fotocopiadora", "OfficePrinter" => "Impressora", "Barrel" => "Barril", "MilitaryRadio" => "Rádio militar", "AnalysisMachine" | "AnalysisMachine_Gem" | "AnalysisMachine_Transcendium" | "AnalysisMachine_Greyeb" => "Máquina de análise", "Transformer" => "Transformador", "Turbine" => "Turbina", "Transcendium" => "Transcêndio", "BatteryCharger" => "Carregador de baterias", "AlienBeehive" => "Colmeia alienígena", "HexedTree" => "Árvore enfeitiçada", "SpaceLettuce" => "Alface espacial", "AnteverseBug" => "Inseto do anteverso", "ChristmasPresent" => "Presente", "MineCrate" => "Caixote da mina", x if x.starts_with("GymEquipment") => "Aparelho de ginástica", x if x.starts_with("GlassPane") => continue, _ if caixote => "Caixote", _ => "Objeto desmontável" }).into();
                    let Some(s) = saque else { continue }; m.insert("s".into(), json!(s)); usados.insert(s.into());
                }
            } else if a.classe.contains("Corpse") {
                let roupa = lista(v("CustomizationUnlocks")).next().is_some();
                if v("IsInteractable") != &json!(true) || l("InteractionLoot").is_empty() && !roupa { continue; }
                feito.push(ch.n(ator)); g.push(if roupa { "roupa" } else { "corpo" });
                n = if roupa { tr("Corpo com roupa nova") } else { tr("Corpo") }.into();
                if roupa { d.push(tr("Vasculhe para liberar a roupa no guarda-roupa.").into()); }
                if let Some(s) = saque { m.insert("s".into(), json!(s)); usados.insert(s.into()); }
                let k = l("AchievementOnInteract"); if !k.is_empty() { g.push("conquista"); m.insert("cq".into(), json!(k)); }
            } else if c.starts_with("Deployed_Crate_H") {
                g.push("cofre"); feito.push(ch.n(ator)); n = nome(l("DeconstructedItemData")); let k = l("KeyItem");
                if itens.contains_key(k) { d.push(tf!("Abre com: {}.", nome(k))); m.insert("pr".into(), json!([k])); }
                if let Some(s) = saque { m.insert("s".into(), json!(s)); usados.insert(s.into()); }
                let k = l("AchievementWhenUnlocked"); if !k.is_empty() { m.insert("cq".into(), json!(k)); }
            } else if let Some(s) = saque.filter(|_| fixo.is_none()) {
                feito.push(ch.n(ator));
                g.push("recipiente"); n = [nome(l("DeconstructedItemData")), t.t(v("Item Name"))].into_iter().find(|s| !s.is_empty()).unwrap_or_else(|| tr("Recipiente").into());
                m.insert("s".into(), json!(s)); usados.insert(s.into());
            } else if let Some(f) = fixo {
                g.push(f.1); n = tr(f.2).into();
                if matches!(f.1, "porta" | "botao") { feito.push(ch.n(ator)); }
                if f.1 == "conquista" { m.insert("cq".into(), json!(if c == "Deployable_IS0083" { "ACH_WINTER" } else { "ACH_TILE" })); }
                let e: Vec<&str> = lista(v("ItemsInStock")).filter_map(|x| x.get(0).map(linha)).filter(|x| itens.contains_key(*x)).collect(); if !e.is_empty() { m.insert("vd".into(), json!(e)); }
            } else { continue; }
        }
        if v("bHidden") == &json!(true) && !g.contains(&"missao") { continue; }
        for r in lista(v("WorldFlagRequirements")) { if let Some(x) = depois(linha(r)) { d.push(tf!("Só funciona depois de: {}.", x)); } }
        if n.is_empty() && !m.contains_key("i") { continue; }
        let q = f.ponto(a.p);
        m.insert("g".into(), json!(g)); m.insert("f".into(), json!(feito)); m.insert("p".into(), json!([q[0], q[1], i, (a.p[2] / 10.0).round() / 10.0, f.andar(a.p[2])]));
        if !n.is_empty() { m.insert("n".into(), json!(n)); }
        d.retain(|x| !x.is_empty()); if !d.is_empty() { m.insert("d".into(), json!(d.join(" "))); }
        m.insert("l".into(), json!(area(nivel)));
        marcas.push(Value::Object(m));
    } }

    // ---- listas
    let mut qs: Vec<Value> = vec![];
    for (kl, l) in ["QuestLine_Primary", "QuestLine_Grayson", "QuestLine_Kylie", "QuestLine_KylieHint"].iter().filter_map(|k| linhas.get(*k).map(|l| (*k, l))) {
        let nl = Some(t.t(&l["QuestLineName"])).filter(|n| !n.is_empty()).unwrap_or_else(|| tr("História").into());
        for q in lista(&l["Quests"]) { let k = linha(q); let Some(x) = missoes.get(k).filter(|_| !k.starts_with("tutorial_")) else { continue }; let (f, s) = (linha(&x["CompletionWorldFlag"]), linha(&x["StartWorldFlag"]));
            qs.push(json!({ "id": k, "n": t.t(&x["QuestText"]), "d": t.t(&x["QuestDescription"]), "cid": kl, "c": nl, "pai": pai.get(k), "f": if f.is_empty() || f == "DemoNeverSet" { 0 } else { ch.n(format!("w:{f}")) }, "ini": if s.is_empty() { 0 } else { ch.n(format!("w:{s}")) } })); }
    }
    let em: BTreeMap<&String, Value> = emails.iter().map(|(k, e)| (k, json!({ "n": t.t(&e["SubjectLineText"]), "de": lista(&e["EmailSections"]).next().map(|s| t.t(&s["EmailSenderName"])), "cu": lista(&e["Attachments"]).map(|a| linha(&a["CompendiumToUnlock"])).filter(|c| compendio.contains_key(*c)).collect::<Vec<_>>(), "k": ch.n(format!("e:{k}")) }))).collect();
    let cp: BTreeMap<&String, Value> = compendio.iter().map(|(k, c)| (k, json!({ "n": t.t(&c["Title"]), "s": t.t(&c["Subtitle"]), "t": lista(&c["Tags"]).filter_map(|t| t.as_str()).map(|t| t.rsplit('.').next().unwrap_or("")).collect::<Vec<_>>(), "m": if c["bHasKillRequirementSection"] == json!(true) { c["KillRequirementSection"]["RequiredCount"].clone() } else { json!(null) }, "k": ch.n(format!("c:{k}")) }))).collect();
    let mut zp: HashMap<String, Vec<(String, f64)>> = HashMap::new();
    for (k, z) in &zonas { for p in lista(&z["PossibleFish"]) { zp.entry(linha(&p["FishRow"]).into()).or_default().push((k.clone(), p["WeightedChance"].as_f64().unwrap_or(1.0))); } }
    for (k, p) in &tp { let i = linha(&p["NormalItemRow"]); if !itens.contains_key(i) { continue; } peixes.push(json!({ "id": k, "i": i, "raro": k.contains("_rare"), "z": zp.get(k), "isca": lista(&p["TagChanceModifiers"]).filter_map(|t| t[0]["TagName"].as_str()).filter_map(|t| t.strip_prefix("Fishing.Bait.")).collect::<Vec<_>>(), "ob": lista(&p["CatchRequirement"]["TagDictionary"]).any(|t| t["TagName"].as_str().is_some_and(|t| t.starts_with("Fishing.Bait"))), "hora": p["TimeOfDayCatchChance"], "k": ch.n(format!("f:{k}")) })); }
    let zn: BTreeMap<&String, String> = zonas.iter().map(|(k, z)| (k, t.t(&z["ZoneName"]))).collect();
    let mp: Vec<Value> = tab(j, "DT_MapPamphlets")?.iter().filter(|(_, m)| m["StrippedFromBuild"] != json!(true)).map(|(k, _)| json!({ "id": k, "n": do_mapa(k), "k": ch.n(format!("m:{k}")) })).collect();
    let camadas: Vec<Value> = folhas.iter().zip(&nomes).map(|(f, n)| json!({ "id": f.setor, "n": n, "ato": tr(SETORES.iter().find(|x| x.0 == f.setor).map_or("Mundos dos portais", |x| x.1)), "o": SETORES.iter().position(|x| x.0 == f.setor), "x": f.r[0], "z": f.r[1], "w": f.w(), "h": f.h(), "passo": f.passo, "andares": f.andares.iter().map(|a| json!([a.0, a.1])).collect::<Vec<_>>(), "niveis": f.niveis.iter().map(|n| n.rsplit('/').next().unwrap()).collect::<Vec<_>>() })).collect();
    let saques: BTreeMap<&String, &Vec<Value>> = saques.iter().filter(|(k, v)| usados.contains(*k) && !v.is_empty()).collect();
    let o = json!({ "camadas": camadas, "marcas": marcas, "itens": itens, "receitas": receitas, "melhorias": melhorias, "bancada": bancada, "saques": saques, "lojas": lojas, "bichos": fauna, "missoes": qs, "emails": em, "compendio": cp, "peixes": peixes, "zonas": zn, "mapas": mp, "chaves": ch.v, "todas": true,
        "tanto_faz": subst.iter().map(|(k, x)| (k.clone(), json!({ "n": t.t(&x["ItemTypeName"]), "l": lista(&x["ItemsOfType"]).map(linha).filter(|i| itens.contains_key(*i)).collect::<Vec<_>>() }))).collect::<BTreeMap<_, _>>() });
    Ok((o.to_string(), icones))
}

/// As imagens dos itens, em 128 pontos.
pub fn icones(j: &Jogo, nomes: &[String], saida: &Path) -> Result<usize, String> {
    let d = saida.join("icones/item");
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    let mut faltam = 0;
    for (i, n) in nomes.iter().enumerate() {
        let ok = unreal::textura::ler(j, n.split('.').next().unwrap(), 256).ok().and_then(|m| image::RgbaImage::from_raw(m.w as u32, m.h as u32, m.px)).is_some_and(|m| image::imageops::thumbnail(&m, 128, 128).save(d.join(format!("{i}.png"))).is_ok());
        if !ok { faltam += 1; }
        if i % 64 == 0 { j.limpa(); }
    }
    Ok(faltam)
}
