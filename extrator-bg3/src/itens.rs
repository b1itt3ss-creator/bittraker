//! Descreve um item: categoria, raridade, tipo e efeitos em português.
use idioma::{tf, tr};
use crate::jogo::{Jogo, Obj};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};

#[derive(Default)]
pub struct Itens { pub m: BTreeMap<String, Value>, pub icones: Vec<String>, i: HashMap<String, usize>, /** Objeto colocado no mundo → chave do item. */ pub objetos: BTreeMap<String, String> }

fn tipo_dano(t: &str) -> &str { match t { "Slashing" => tr("cortante"), "Piercing" => tr("perfurante"), "Bludgeoning" => tr("contundente"), "Fire" => tr("de fogo"), "Cold" => tr("de frio"), "Lightning" => tr("elétrico"), "Thunder" => tr("trovejante"), "Acid" => tr("ácido"), "Poison" => tr("de veneno"), "Necrotic" => tr("necrótico"), "Radiant" => tr("radiante"), "Psychic" => tr("psíquico"), "Force" => tr("de força"), _ => "" } }
fn atributo(t: &str) -> &str { match t { "Strength" => tr("Força"), "Dexterity" => tr("Destreza"), "Constitution" => tr("Constituição"), "Intelligence" => tr("Inteligência"), "Wisdom" => tr("Sabedoria"), "Charisma" => tr("Carisma"), x => x } }
fn pericia(t: &str) -> &str { match t { "Deception" => tr("Enganação"), "Intimidation" => tr("Intimidação"), "Performance" => tr("Atuação"), "Persuasion" => tr("Persuasão"), "Acrobatics" => tr("Acrobacia"), "SleightOfHand" => tr("Prestidigitação"), "Stealth" => tr("Furtividade"), "Arcana" => tr("Arcanismo"), "History" => tr("História"), "Investigation" => tr("Investigação"), "Nature" => tr("Natureza"), "Religion" => tr("Religião"), "Athletics" => tr("Atletismo"), "AnimalHandling" => tr("Adestrar Animais"), "Insight" => tr("Intuição"), "Medicine" => tr("Medicina"), "Perception" => tr("Percepção"), "Survival" => tr("Sobrevivência"), x => x } }
fn sinal(n: &str) -> String { if n.starts_with(['-', '+']) { n.into() } else { format!("+{n}") } }
fn chamada(t: &str) -> Option<(&str, Vec<&str>)> {
    let (f, a) = t.trim().split_once('(')?;
    let (mut v, mut n, mut i) = (vec![], 0, 0);
    let a = a.strip_suffix(')').unwrap_or(a);
    for (k, c) in a.char_indices() { match c { '(' => n += 1, ')' => n -= 1, ',' if n == 0 => { v.push(a[i..k].trim()); i = k + 1; } _ => {} } }
    v.push(a[i..].trim());
    Some((f, v))
}
/// Separa por `;` só fora de parênteses.
fn partes(t: &str) -> Vec<&str> {
    let (mut v, mut n, mut i) = (vec![], 0, 0);
    for (k, c) in t.char_indices() { match c { '(' => n += 1, ')' => n -= 1, ';' if n == 0 => { v.push(t[i..k].trim()); i = k + 1; } _ => {} } }
    v.push(t[i..].trim());
    v.retain(|x| !x.is_empty());
    v
}
fn valor(p: &str) -> String {
    let Some((f, a)) = chamada(p) else { return p.replace("max(1,", "").trim_end_matches(')').to_string() };
    let n = |i: usize| a.get(i).map_or(String::new(), |x| if x.contains('(') { valor(x) } else { x.to_string() });
    match f {
        "DealDamage" => tf!("{} de dano {}", n(0), tipo_dano(a.get(1).unwrap_or(&""))).trim().to_string(),
        "RegainHitPoints" => tf!("{} pontos de vida", n(0)), "GainTemporaryHitPoints" => tf!("{} pontos de vida temporários", n(0)),
        "Distance" => format!("{} m", n(0)), "LevelMapValue" => tr("um valor que sobe com o nível").into(), _ => n(0),
    }
}
/// Troca [1], [2]… do texto pelos valores da ficha.
pub fn preenche(t: &str, params: &str) -> String {
    let mut s = t.to_string();
    for (i, p) in partes(params).iter().enumerate() { s = s.replace(&format!("[{}]", i + 1), &valor(p)); }
    s
}
impl Jogo {
    fn frase(&self, b: &str) -> Option<String> {
        let (f, a) = chamada(b)?;
        let x = |i: usize| a.get(i).copied().unwrap_or("");
        Some(match f {
            "AC" => tf!("{} na Classe de Armadura", sinal(x(0))),
            "Ability" => tf!("{} de {}", sinal(x(1)), atributo(x(0))),
            "AbilityOverrideMinimum" => tf!("{} passa a ser {}", atributo(x(0)), x(1)),
            "WeaponEnchantment" => tf!("{} no ataque e no dano da arma", sinal(x(0))),
            "WeaponDamage" => tf!("{} de dano {} com a arma", sinal(x(0)), tipo_dano(x(1))),
            "Skill" => tf!("{} em {}", sinal(x(1)), pericia(x(0))),
            "Initiative" => tf!("{} de Iniciativa", sinal(x(0))),
            "Resistance" if !tipo_dano(x(0)).is_empty() => tf!("{} a dano {}", match x(1) { r if r.contains("Immune") => tr("Imunidade"), "Vulnerable" => tr("Vulnerabilidade"), _ => tr("Resistência") }, tipo_dano(x(0))),
            "RollBonus" => match x(0) { "SavingThrow" if a.len() > 2 => tf!("{} em testes de resistência de {}", sinal(x(1)), atributo(x(2))), "SavingThrow" => tf!("{} em testes de resistência", sinal(x(1))), "Attack" => tf!("{} nas jogadas de ataque", sinal(x(1))), "MeleeSpellAttack" | "RangedSpellAttack" => tf!("{} nos ataques com magia", sinal(x(1))), _ => return None },
            "SpellSaveDC" => tf!("{} na dificuldade das suas magias", sinal(x(0))),
            "UnlockSpell" => tf!("Dá a magia ou ação: {}", self.texto(self.stat(x(0), "DisplayName")?)?),
            "IncreaseMaxHP" => tf!("{} pontos de vida máximos", sinal(x(0))),
            "ActionResource" if x(0) == "Movement" => tf!("{} m de deslocamento", sinal(x(1))),
            "ActionResource" if x(0) == "SpellSlot" => tf!("{} espaço de magia de nível {}", sinal(x(1)), x(2)),
            "DarkvisionRange" | "DarkvisionRangeMin" => tf!("Visão no escuro até {} m", x(0)),
            "Advantage" => match x(0) { "SavingThrow" | "AllSavingThrows" | "Concentration" | "AttackRoll" | "Ability" | "Skill" => match x(0) { "Concentration" => tr("Vantagem para manter a concentração").into(), "AllSavingThrows" => tr("Vantagem em todos os testes de resistência").into(), "AttackRoll" => tr("Vantagem nas jogadas de ataque").into(), "Skill" => tf!("Vantagem em {}", pericia(x(1))), "Ability" => tf!("Vantagem em testes de {}", atributo(x(1))), _ => tf!("Vantagem em testes de resistência de {}", atributo(x(1))) }, _ => return None },
            "ProficiencyBonus" if x(0) == "SavingThrow" => tf!("Proficiência em testes de resistência de {}", atributo(x(1))),
            "Proficiency" => return None,
            _ => return None,
        })
    }
    fn efeitos(&self, s: &str) -> Vec<String> {
        let mut v = vec![];
        for c in ["DefaultBoosts", "Boosts", "BoostsOnEquipMainHand", "BoostsOnEquipOffHand"] { for b in partes(self.stat(s, c).unwrap_or("")) { v.extend(self.frase(b)); } }
        for c in ["PassivesOnEquip", "PassivesMainHand", "PassivesOffHand"] { for p in partes(self.stat(s, c).unwrap_or("")) {
            let nome = self.stat(p, "DisplayName").and_then(|h| self.texto(h));
            let texto = self.stat(p, "Description").and_then(|h| self.texto(h)).map(|t| preenche(&t, self.stat(p, "DescriptionParams").unwrap_or("")));
            match (nome, texto) { (Some(n), Some(t)) => v.push(format!("{n}: {t}")), (None, Some(t)) => v.push(t), _ => for b in partes(self.stat(p, "Boosts").unwrap_or("")) { v.extend(self.frase(b)); } }
        } }
        for b in partes(self.stat(s, "Spells").unwrap_or("")) { let b = b.split(',').next().unwrap_or(b); v.extend(self.stat(b, "DisplayName").and_then(|h| self.texto(h)).map(|n| tf!("Dá a magia: {}", n))); }
        let mut u = vec![]; for x in v { if !u.contains(&x) { u.push(x); } }
        u
    }
}

/// Lugar em que o item é usado, em português.
fn lugar(j: &Jogo, s: &str) -> &'static str {
    match j.stat(s, "Slot").unwrap_or("") {
        "Breast" => if j.stat(s, "ArmorType").is_some_and(|t| t == "Cloth" || t == "None") { "Roupa" } else { "Armadura" }, "Helmet" => "Capacete", "Gloves" => "Luvas", "Boots" => "Botas", "Cloak" => "Capa", "Amulet" => "Amuleto", "Ring" | "Ring2" => "Anel",
        "VanityBody" => "Traje de acampamento", "VanityBoots" => "Calçado de acampamento", "Underwear" => "Roupa de baixo", "MusicalInstrument" => "Instrumento",
        "Melee Main Weapon" => "Arma corpo a corpo", "Ranged Main Weapon" => "Arma à distância", "Melee Offhand Weapon" => if j.stat(s, "Shield") == Some("Yes") { "Escudo" } else { "Arma secundária" }, "Ranged Offhand Weapon" => "Besta de mão", _ => "",
    }
}
pub const RARIDADES: [&str; 5] = ["", "Uncommon", "Rare", "VeryRare", "Legendary"];

pub struct Achado { pub chave: String, pub cat: &'static str }

impl Itens {
    pub fn icone(&mut self, n: &str) -> usize { if let Some(i) = self.i.get(n) { return *i; } let k = self.icones.len(); self.icones.push(n.into()); self.i.insert(n.into(), k); k }
    /// Um item pela estatística, como nas tabelas de tesouro.
    pub fn stat(&mut self, j: &Jogo, s: &str) -> Option<Achado> { let m = j.modelos.get(j.stat(s, "RootTemplate")?)?; self.registra(j, m, s, s.into()) }
    /// Um objeto colocado no mundo.
    pub fn objeto(&mut self, j: &Jogo, o: &Obj) -> Option<Achado> {
        let s = j.campo(o, "Stats").unwrap_or("");
        let raiz = if j.modelos.contains_key(&o.id) { &o.id } else { &o.pai };
        // Muitos livros e chaves dividem a mesma ficha: só ela não diz qual é.
        let chave = if !s.is_empty() && j.stats.get(s).is_some_and(|x| x.1.get("RootTemplate").is_some_and(|r| r == raiz)) { s } else { raiz };
        // O exemplar pode ter nome e texto próprios, diferentes dos do modelo: aí é outro item.
        let (nome, livro) = (j.nome(o)?, j.sobe(o, |o| o.livro.as_ref()));
        // Arma e roupa seguem na ficha delas, que é a que a rota e as lojas citam, a não ser que o nome já seja outro.
        let modelo = j.modelos.get(raiz).filter(|_| lugar(j, s).is_empty()).and_then(|m| Some((j.nome(m)?, j.sobe(m, |o| o.livro.as_ref()))));
        let outro = if let Some(m) = modelo { m != (nome.clone(), livro) } else { self.m.get(chave).is_some_and(|x| x["n"] != nome.as_str()) };
        let chave = if outro { format!("{raiz}:{nome}:{}", livro.map_or("", |l| l)) } else { chave.into() };
        let a = self.registra(j, o, s, chave)?;
        if &o.id != raiz { self.objetos.insert(o.id.clone(), a.chave.clone()); }
        Some(a)
    }
    fn registra(&mut self, j: &Jogo, o: &Obj, s: &str, chave: String) -> Option<Achado> {
        let nome = j.nome(o)?;
        let rar = RARIDADES.iter().position(|r| *r == j.stat(s, "Rarity").unwrap_or("")).unwrap_or(0);
        let livro = j.sobe(o, |o| o.livro.as_ref());
        let lug = lugar(j, s);
        let interno = j.campo(o, "Name").unwrap_or("");
        let tem = |l: &[&str]| l.iter().any(|x| s.starts_with(x) || interno.starts_with(x));
        let historia = j.campo(o, "StoryItem") == Some("1");
        let cat = if livro.is_some() || tem(&["BOOK_"]) { "livro" }
            else if j.campo(o, "IsKey") == Some("1") || s == "PUZ_Key" || s.ends_with("_Key") { "chave" }
            else if interno.contains("SoulCoin") || s.contains("SoulCoin") { "moeda_alma" }
            else if interno.contains("InfernalIron") || s.contains("InfernalIron") { "ferro" }
            else if interno.contains("Tadpole") || s.contains("Tadpole") { "larva" }
            else if tem(&["DYE_", "OBJ_Dye"]) { "tinta" }
            else if !lug.is_empty() && rar > 0 { ["", "incomum", "raro", "muito_raro", "lendario"][rar] }
            else if !lug.is_empty() { if lug.contains("acampamento") || lug == "Roupa de baixo" || lug == "Roupa" { "traje" } else { "comum" } }
            else if tem(&["OBJ_Scroll"]) { "pergaminho" }
            else if tem(&["OBJ_Potion", "OBJ_Elixir", "ALCH_Solution", "OBJ_Drink_Potion", "CONS_Potion", "OBJ_Poison"]) { "pocao" }
            else if tem(&["ARR_", "OBJ_Arrow", "OBJ_BarbedArrow"]) { "flecha" }
            else if tem(&["GRN_", "OBJ_Grenade", "OBJ_Bomb", "OBJ_AlchemistFire"]) { "granada" }
            else if tem(&["ALCH_"]) { "ingrediente" }
            else if historia || rar > 0 || tem(&["QUEST_", "UNI_"]) { "especial" }
            else { return None };
        if !self.m.contains_key(&chave) {
            let mut x = json!({ "n": nome, "g": cat, "r": rar });
            if let Some(i) = j.campo(o, "Icon") { x["i"] = self.icone(i).into(); }
            if let Some(d) = j.campo(o, "Description").and_then(|h| j.texto(h)) { x["d"] = d.into(); }
            let mut tp = vec![];
            if !lug.is_empty() { tp.push(tr(lug).to_string()); }
            if let Some(d) = j.stat(s, "Damage").filter(|d| !d.is_empty() && *d != "0") { tp.push(format!("{d} {}", tipo_dano(j.stat(s, "Damage Type").unwrap_or(""))).trim().into()); }
            if lug.starts_with("Armadura") || lug == "Escudo" { if let Some(c) = j.stat(s, "ArmorClass") { tp.push(tf!("CA {}", c)); } }
            if !tp.is_empty() { x["tp"] = tp.join(", ").into(); }
            let ef = if lug.is_empty() { j.campo(o, "TechnicalDescription").and_then(|h| j.texto(h)).filter(|t| !t.contains("[1]")).into_iter().collect() } else { j.efeitos(s) };
            if !ef.is_empty() { x["ef"] = ef.into(); }
            if j.stat(s, "Unique") == Some("1") { x["u"] = 1.into(); }
            if chave != s && !s.is_empty() { x["s"] = s.into(); }
            if chave == s && let Some(r) = j.stat(s, "RootTemplate") { x["m"] = r.into(); }
            if let Some(b) = livro { x["l"] = b.as_str().into(); }
            self.m.insert(chave.clone(), x);
        }
        Some(Achado { chave, cat })
    }
}
