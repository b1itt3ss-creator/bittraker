//! Monta o `mundo.json`: regiões, pontos, itens, lojas e missões.
use idioma::tr;
use crate::itens::Itens;
use crate::jogo::{Jogo, Lsx, Obj};
use crate::niveis::{dentro, ler, Nivel, NIVEIS};
use larian::Lsf;
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};


/// Pontos do mapa por metro.
pub const ESCALA: f32 = 10.0;
/// Uma imagem de mapa do jogo: a região inteira ou um andar de uma construção.
pub struct Mapa { pub textura: String, pub x: f32, pub z: f32, pub l: f32, pub a: f32, pub andar: i32, pub predio: String, pub gatilho: String }
pub struct Camada { pub nivel: usize, pub base: Mapa, pub andares: Vec<Mapa>, pub nome: String }
impl Mapa { pub fn tem(&self, x: f32, z: f32) -> bool { (x - self.x).abs() <= self.l / 2.0 && (z - self.z).abs() <= self.a / 2.0 } }

/// Regiões sem nome no jogo, ou com o nome de um pedaço delas. Vazio tira a região: são salas de apoio que o jogador não visita.
const NOMES: [(&str, &str); 34] = [("d7bc3548", ""), ("95402fc1", "Nautiloide"), ("2aa360e3", "Bosque Esmeralda: interior"), ("06a2eb27", "Terras Selvagens"), ("d0a6f37b", "Acampamento: porão"), ("583dd435", "Acampamento: abadia"), ("9d3c2f9b", "Acampamento: Terras Selvagens"),
    ("23407f36", "Covil da Tia Ethel"), ("a1c8c0d8", "Porão da Casa de Pedágio"), ("73f3f938", "Porão do Moinho"), ("754e7b05", "Porão do Boticário"), ("55c17115", "Acampamento: Mosteiro"), ("1d38f1e1", "Porão da Casa de Pedágio de Reithwin"), ("446da5cb", "Acampamento: Terras Sombrias"), ("4fd9cdc6", "Acampamento: Última Luz"),
    ("4a2aa81a", "Entrada pelo Subterrâneo"), ("9d0f1273", "Acampamento: Torres do Luar"), ("ffd2b73f", "Porão da Guilda dos Pedreiros"), ("1e6772c6", ""), ("c9d986c3", "Terras Amaldiçoadas pelas Sombras"), ("acccfe65", "Acampamento: Rivington"), ("5de942e4", "Porão do Templo da Mão Espalmada"), ("80f3a6d4", "Caverna dos Contrabandistas"), ("7fff9dc0", "Fundo do Poço"), ("04682bde", "Selva de Chult"),
    ("c2b58060", "Sortidos Encantados: cofre de Mystryl"), ("66f30283", "Porão do Thrumbo"), ("86d9c303", "Porão da Vila"), ("4cf7840f", "Acampamento: Cidade Baixa"), ("d4be5dc9", "Sortidos Encantados: cofre de Karsus"), ("348ccb15", "Sortidos Encantados: cofre de Mystra"), ("31851c1b", "Sortidos Encantados: antecâmara dos cofres"), ("b24b9241", "Palácio de Szarr: sótão"), ("689d193b", "Sortidos Encantados: cofre do Tharquiato")];
const NOMES2: [(&str, &str); 5] = [("786dbac8", "Forjatroz"), ("7c19d8d4", "Porão da Sé do Diabo"), ("640e57f4", "Palácio de Szarr: subsolo"), ("3bb97a68", "Epílogo"), ("ffb859f7", "Acampamento: esconderijo")];

struct Area { o: Obj, nome: String }
/// Sinais que o leitor do save responde, e o nível em que cada um mora: sem ter ido lá, nada está pego.
pub struct Chaves { pub v: Vec<String>, m: HashMap<String, usize>, pub niveis: Vec<usize>, nivel: usize }
impl Chaves { fn n(&mut self, k: String) -> usize { if let Some(i) = self.m.get(&k) { return *i; } self.v.push(k.clone()); self.niveis.push(self.nivel); self.m.insert(k, self.v.len()); self.v.len() } }

fn mapas(j: &Jogo, nivel: &str) -> Vec<Mapa> {
    let mut v = vec![];
    for n in j.nomes(|n| n.starts_with("Mods/") && n.contains(&format!("/Levels/{nivel}/WorldMap/")) && n.ends_with(".lsf")) {
        let Some(l) = j.arq(&n).and_then(|b| Lsf::ler(&b)) else { continue };
        for m in l.todos().filter(|x| x.nome() == "WorldMapMetaData") {
            let f = |k: &str| m.n(k).unwrap_or(0.0) as f32;
            let m = Mapa { textura: m.s("TextureFilePath").unwrap_or_default(), x: f("WorldX"), z: f("WorldZ"), l: f("WorldWidth"), a: f("WorldHeight"), andar: f("Floor") as i32, predio: m.s("BuildingUUID").unwrap_or_default(), gatilho: m.s("TriggerId").unwrap_or_default() };
            // Os sem identificador são sobras das ferramentas do jogo.
            if m.textura.len() == 36 && m.l > 12.0 && m.a > 12.0 { v.push(m); }
        }
    }
    v
}
/// Largura do mapa inteiro do nível: o registro sem textura. O overlay reconhece o nível por ela.
fn lado(j: &Jogo, nivel: &str) -> Option<f64> {
    j.nomes(|n| n.starts_with("Mods/") && n.contains(&format!("/Levels/{nivel}/WorldMap/")) && n.ends_with(".lsf")).into_iter().filter_map(|n| Lsf::ler(&j.arq(&n)?)).find_map(|l| l.todos().find(|m| m.nome() == "WorldMapMetaData" && m.s("TextureFilePath").unwrap_or_default().is_empty()).and_then(|m| m.n("WorldWidth")))
}
/// `NOME_guid` → guid.
fn guid(t: &str) -> &str { let t = t.trim(); let t = t.rsplit(')').next().unwrap_or(t); if t.len() >= 36 { &t[t.len() - 36..] } else { t } }
/// Fatos `DB_X(a,b,…)` declarados nas regras do jogo.
fn fatos(j: &Jogo, banco: &str) -> Vec<Vec<String>> {
    let mut v = vec![];
    for n in j.nomes(|n| n.starts_with("Mods/") && n.contains("/Story/RawFiles/Goals/") && (n.contains("ubregion") || n.contains("aypoint"))) {
        let Some(b) = j.arq(&n) else { continue };
        for l in String::from_utf8_lossy(&b).lines() {
            let Some(a) = l.trim().strip_prefix(banco).and_then(|a| a.trim_start().strip_prefix('(')).and_then(|a| a.rsplit_once(");")) else { continue };
            v.push(a.0.replace("(ITEM)", "").replace("(TRIGGER)", "").split(',').map(|x| x.trim().trim_matches('"').to_string()).collect());
        }
    }
    v
}

pub fn montar(j: &Jogo) -> Result<(Vec<Camada>, Vec<String>, String), String> {
    let mut chaves = Chaves { v: vec![], m: HashMap::new(), niveis: vec![], nivel: 0 };
    let mut itens = Itens::default();
    let trocas = j.trocas();
    let (mut camadas, mut marcas, mut lojas) = (Vec::<Camada>::new(), Vec::<Value>::new(), Vec::<Value>::new());
    let nomes_sub: HashMap<String, String> = fatos(j, "DB_Subregion").into_iter().filter(|f| f.len() > 1).filter_map(|f| Some((guid(&f[0]).to_string(), j.chave(&f[1])?))).collect();
    let mut fechos: BTreeMap<String, Value> = BTreeMap::new();
    let lugares: BTreeMap<String, String> = fatos(j, "DB_Subregion").into_iter().filter(|f| f.len() > 1).filter_map(|f| { let g = guid(&f[0]); Some((f[0].strip_suffix(g)?.trim_end_matches('_').trim_start_matches("S_").into(), j.chave(&f[1])?)) }).collect();
    let viagens: HashMap<String, (String, String)> = fatos(j, "DB_WaypointInfo").into_iter().filter(|f| f.len() > 3).map(|f| (guid(&f[2]).to_string(), (f[1].clone(), guid(&f[3]).to_string()))).collect();
    let mut onde: HashMap<String, Value> = HashMap::new();
    let mut vende: BTreeMap<String, Vec<(usize, u8)>> = BTreeMap::new();

    for (k, (nivel, _)) in NIVEIS.iter().enumerate() {
        chaves.nivel = k;
        let n: Nivel = ler(j, nivel);
        let primeira = camadas.len();
        let (bases, mut andares): (Vec<Mapa>, Vec<Mapa>) = mapas(j, nivel).into_iter().partition(|m| m.predio.is_empty());
        let gatilhos: HashMap<&str, &Obj> = n.gatilhos.iter().map(|g| (g.id.as_str(), g)).collect();
        let areas: Vec<Area> = n.gatilhos.iter().filter_map(|g| Some(Area { nome: nomes_sub.get(&g.id)?.clone(), o: g.clone() })).collect();
        for b in bases {
            // A região leva o nome da maior área que cabe nela.
            let nome = areas.iter().filter(|a| b.tem(a.o.pos[0], a.o.pos[2])).max_by(|a, c| tamanho(&a.o).total_cmp(&tamanho(&c.o))).map(|a| a.nome.clone()).unwrap_or_default();
            let nome = match NOMES.iter().chain(&NOMES2).find(|n| b.textura.starts_with(n.0)) { Some((_, "")) => continue, Some((_, n)) => tr(n).to_string(), None => nome };
            camadas.push(Camada { nivel: k, base: b, andares: vec![], nome });
        }
        for a in andares.drain(..) {
            let c = camadas[primeira..].iter_mut().filter(|c| c.base.tem(a.x, a.z)).min_by(|x, y| (x.base.l * x.base.a).total_cmp(&(y.base.l * y.base.a)));
            if let Some(c) = c { c.andares.push(a); }
        }
        // Camada, ponto no mapa, altura, andar e nome da área.
        let lugar = |p: [f32; 3]| -> Option<(Vec<Value>, String)> {
            let area = |c: &Camada| c.base.l * c.base.a;
            let certo = |c: &Camada| gatilhos.get(c.base.gatilho.as_str()).is_none_or(|g| dentro(g, p, 8.0).is_some());
            let (i, c) = camadas.iter().enumerate().skip(primeira).filter(|(_, c)| c.base.tem(p[0], p[2])).min_by(|a, b| (!certo(a.1)).cmp(&!certo(b.1)).then(area(a.1).total_cmp(&area(b.1))))?;
            let andar = c.andares.iter().filter(|a| a.tem(p[0], p[2]) && gatilhos.get(a.gatilho.as_str()).is_some_and(|g| dentro(g, p, 0.3).is_some())).min_by(|a, b| (a.l * a.a).total_cmp(&(b.l * b.a))).map(|a| a.andar);
            let nome = areas.iter().filter_map(|a| Some((dentro(&a.o, p, 6.0)?, &a.nome))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|a| a.1.clone()).unwrap_or_else(|| c.nome.clone());
            let r = |x: f32| (x * 10.0).round() / 10.0;
            Some((vec![json!(((p[0] - c.base.x + c.base.l / 2.0) * ESCALA).round()), json!(((c.base.z + c.base.a / 2.0 - p[2]) * ESCALA).round()), json!(i), json!(r(p[1])), json!(andar)], nome))
        };
        // Sem mapa do jogo (a Casa da Esperança, por exemplo) sobra o nome da área; prêmio guardado pelas regras não tem lugar certo.
        let fora = |p: [f32; 3]| areas.iter().filter_map(|a| Some((dentro(&a.o, p, 20.0)?, &a.nome))).min_by(|a, b| a.0.total_cmp(&b.0)).map(|a| a.1.clone()).unwrap_or_default();
        let entregue = |n: &str| n.starts_with("S_GLO_") || n.starts_with("S_ORI_") || ["Reward", "Prize", "Tressym", "GaleItem", "GaleMagic", "_NoGhost", "_AfterCombat"].iter().any(|x| n.contains(x));
        for o in n.itens.iter().chain(&n.gente).chain(&n.gatilhos) { if let Some((p, l)) = lugar(o.pos) { onde.entry(o.id.clone()).or_insert_with(|| json!({ "p": p, "l": l, "n": j.nome(o) })); } }

        // O que um baú, corpo ou personagem guarda.
        let carga = |itens: &mut Itens, o: &Obj, gente: bool| -> Vec<(String, u32, bool)> {
            let (mut v, mut t) = (vec![], vec![]);
            for x in j.sobe(o, |o| o.tesouro.as_ref()).into_iter().flatten() { j.tesouro(x, true, 0, &mut t); }
            for (s, id, q) in j.sobe(o, |o| (!o.leva.is_empty()).then_some(&o.leva)).into_iter().flatten() {
                if j.stats.contains_key(s) { t.push((s.clone(), *q, true)); } else if let Some(m) = j.modelos.get(id) && let Some(a) = itens.objeto(j, m) { v.push((a.chave, *q, true)); }
            }
            if gente { for s in j.campo(o, "Equipment").and_then(|e| j.roupas.get(e)).into_iter().flatten() { t.push((s.clone(), 1, true)); } }
            let sorte = t.iter().filter(|x| !x.2).map(|x| &x.0).collect::<HashSet<_>>().len();
            for (s, q, certo) in t {
                // Tabela com muita coisa possível não diz nada sobre este baú.
                if !certo && sorte > 6 { continue; }
                let Some(a) = itens.stat(j, &s) else { continue };
                if a.cat == "comum" || a.cat == "traje" && gente || !certo && !matches!(a.cat, "incomum" | "raro" | "muito_raro" | "lendario" | "livro" | "especial") { continue; }
                if let Some(e) = v.iter_mut().find(|e: &&mut (String, u32, bool)| e.0 == a.chave) { e.2 |= certo; } else { v.push((a.chave, q, certo)); }
            }
            v
        };
        for o in &n.itens {
            let interno = j.campo(o, "Name").unwrap_or("").to_string();
            let (p, l) = match lugar(o.pos).filter(|_| !entregue(&interno)) { Some((p, l)) => (Value::from(p), l), None => (Value::Null, fora(o.pos)) };
            let sem = p.is_null();
            let modelo = j.modelos.get(&o.pai).and_then(|m| m.a.get("Name")).map_or("", |x| x);
            if let Some((nome, _)) = viagens.get(&o.id) {
                let f = chaves.n(format!("w:{nome}"));
                marcas.push(json!({ "g": ["viagem"], "f": [f], "n": j.chave(nome).or_else(|| j.nome(o)), "p": p, "l": l, "w": nome }));
                continue;
            }
            if j.campo(o, "IsKey") == Some("1") && let Some(k) = j.campo(o, "Key").filter(|k| !k.is_empty()) && let Some(n) = j.nome(o) { fechos.insert(k.to_string(), json!([n, l])); }
            let tranca = j.campo(o, "LockDifficultyClassID").is_some_and(|x| x.len() == 36 && !x.starts_with("00000000")) || j.campo(o, "Key").is_some_and(|k| !k.is_empty() && j.campo(o, "IsKey") != Some("1"));
            let arma = j.campo(o, "DisarmDifficultyClassID").is_some_and(|x| x.len() == 36 && !x.starts_with("00000000")) || j.campo(o, "IsTrap") == Some("1");
            let guarda = j.sobe(o, |o| o.tesouro.as_ref()).is_some_and(|t| !t.is_empty()) || j.sobe(o, |o| (!o.leva.is_empty()).then_some(&o.leva)).is_some() || modelo.starts_with("CONT_");
            if guarda {
                let c = carga(&mut itens, o, false);
                let bau = ["Chest", "Coffer", "Safe", "Strongbox", "Gilded", "Sarcophagus", "Coffin", "Casket", "Reliquary"].iter().any(|x| modelo.contains(x) || interno.contains(x));
                let terra = ["Dirt_Mound", "Digging", "BuriedChest", "Buried"].iter().any(|x| modelo.contains(x) || interno.contains(x));
                if (sem || !bau && !terra && !tranca) && c.is_empty() { continue; }
                let f = chaves.n(format!("o:{}", o.id));
                let mut g = vec![if terra { "enterrado" } else if bau { "bau" } else { "recipiente" }];
                if tranca { g.push("trancado"); } if arma { g.push("armadilha"); }
                let mut m = json!({ "g": g, "f": [f], "n": j.nome(o), "p": p, "l": l, "como": "bau" });
                if !c.is_empty() { m["i"] = c.iter().map(|x| json!([x.0, x.1, f, if x.2 { 1 } else { 0 }])).collect(); }
                if let Some(k) = j.campo(o, "Key").filter(|k| !k.is_empty() && tranca) { m["key"] = k.into(); }
                marcas.push(m);
                continue;
            }
            if arma && sem { continue; }
            if arma { let f = chaves.n(format!("i:{}", o.id)); marcas.push(json!({ "g": ["armadilha"], "f": [f], "n": j.nome(o), "p": p, "l": l })); continue; }
            if j.campo(o, "CanBePickedUp") == Some("0") && j.sobe(o, |o| o.livro.as_ref()).is_none() { continue; }
            let Some(a) = itens.objeto(j, o) else { continue };
            if a.cat == "comum" { continue; }
            // Livro que não sai do lugar também conta como lido.
            let f = if a.cat == "livro" && let Some(b) = j.sobe(o, |o| o.livro.as_ref()) { chaves.n(format!("b:{b}|i:{}", o.id)) } else { chaves.n(format!("i:{}", o.id)) };
            marcas.push(json!({ "g": [], "f": [], "p": p, "l": l, "como": "chao", "i": [[a.chave, 1, f, 1]] }));
        }
        for o in &n.gente {
            let (p, l) = match lugar(o.pos) { Some((p, l)) => (Value::from(p), l), None => (Value::Null, fora(o.pos)) };
            let sem = p.is_null();
            let interno = o.a.get("Name").map_or("", |x| x);
            let Some(nome) = j.nome(o) else { continue };
            let f = format!("d:{}", o.id);
            // Quase todo mundo tem alguma tabela de troca; comerciante é quem tem ouro de comerciante.
            // As regras da história trocam o estoque de alguns ao longo da campanha.
            let mut venda: Vec<String> = j.sobe(o, |o| o.venda.as_ref()).cloned().unwrap_or_default();
            venda.extend(trocas.get(&o.id).into_iter().flatten().cloned());
            venda.retain(|t| j.comercio(t, 0) || j.tesouros.get(t).into_iter().flatten().flat_map(|s| &s.itens).any(|i| i.0.strip_prefix("I_").and_then(|x| j.stat(x, "Rarity")).is_some_and(|r| !matches!(r, "" | "Common"))));
            let mut feito = false;
            if !venda.is_empty() {
                let mut t = vec![]; for x in &venda { let mut u = vec![]; j.tesouro(x, true, 0, &mut u); t.extend(u.into_iter().map(|(s, _, c)| (s, ato_da_tabela(x), c))); }
                let loja = lojas.len();
                let mut tem = HashSet::new();
                for (s, ato, certo) in t {
                    let Some(a) = itens.stat(j, &s) else { continue };
                    // Só o que é próprio desta loja: o resto é sorteado das tabelas gerais.
                    if !(certo || matches!(a.cat, "lendario" | "muito_raro")) || !matches!(a.cat, "incomum" | "raro" | "muito_raro" | "lendario" | "especial" | "livro" | "larva" | "moeda_alma" | "ferro" | "tinta") || !tem.insert(a.chave.clone()) { continue; }
                    vende.entry(a.chave).or_default().push((loja, ato));
                }
                lojas.push(json!({ "n": nome, "p": p, "l": l, "id": o.id }));
                marcas.push(json!({ "g": ["loja"], "f": [], "n": nome, "p": p, "l": l, "loja": loja, "vivo": chaves.n(f.clone()) }));
                feito = true;
            }
            if sem && !chefe_ou_carga(j, o) { continue; }
            if interno.starts_with("S_Player_") { marcas.push(json!({ "g": ["companheiro"], "f": [chaves.n(format!("t:{}", o.id))], "n": nome, "p": p, "l": l })); feito = true; }
            let chefe = j.campo(o, "IsBoss") == Some("1");
            let c = carga(&mut itens, o, true);
            let morto = matches!(j.campo(o, "DefaultState"), Some("2" | "11"));
            if chefe && !sem || !c.is_empty() {
                let f = chaves.n(f);
                let mut m = json!({ "g": if chefe { vec!["chefe"] } else { vec![] }, "f": [f], "n": nome, "p": p, "l": l, "como": if morto { "corpo" } else { "inimigo" }, "q": nome });
                if !c.is_empty() { m["i"] = c.iter().map(|x| json!([x.0, x.1, f, if x.2 { 1 } else { 0 }])).collect(); }
                marcas.push(m);
            } else if !feito && !sem && interno.starts_with("S_") && o.a.contains_key("DefaultDialog") && o.a.contains_key("DisplayName") { marcas.push(json!({ "g": ["npc"], "f": [], "n": nome, "p": p, "l": l })); }
        }
    }
    let com_lugar: HashSet<String> = marcas.iter().filter(|m| !m["p"].is_null()).flat_map(|m| m["i"].as_array().into_iter().flatten()).filter_map(|i| i[0].as_str().map(String::from)).collect();
    let bom = |g: &str| matches!(g, "incomum" | "raro" | "muito_raro" | "lendario" | "especial");
    let mut ja = HashSet::new();
    marcas.retain_mut(|m| {
        if !m["p"].is_null() { return true; }
        if let Some(i) = m["i"].as_array_mut() { i.retain(|x| x[0].as_str().is_some_and(|k| !com_lugar.contains(k) && itens.m[k]["g"].as_str().is_some_and(bom) && ja.insert(k.to_string()))); return !i.is_empty(); }
        m["loja"].is_u64()
    });
    // O que só sai por escolha, forja ou recompensa, escrito à mão.
    let ditas: HashSet<&str> = crate::extras::ONDE.iter().map(|x| x.0).collect();
    marcas.retain_mut(|m| { if m["p"].is_null() && let Some(i) = m["i"].as_array_mut() { i.retain(|x| !x[0].as_str().is_some_and(|k| ditas.contains(k))); return !i.is_empty() || m["loja"].is_u64(); } true });
    for (k, l, como) in crate::extras::ONDE {
        if com_lugar.contains(*k) { continue; }
        let a = if j.stats.contains_key(*k) { itens.stat(j, k) } else { j.modelos.get(*k).and_then(|o| itens.objeto(j, o)) };
        // Já visto com a chave que a lista cita: é esse, mesmo que o modelo tenha outro nome.
        if let Some(a) = a { let c = if itens.m.contains_key(*k) { k.to_string() } else { a.chave }; marcas.push(json!({ "g": [a.cat], "f": [], "n": itens.m[&c]["n"], "p": null, "l": tr(l), "nota": tr(como), "i": [[c, 1, null, 1]] })); }
    }
    let missoes = missoes(j, &mut itens, &onde, &mut chaves, &mut marcas);
    for (k, v) in vende { itens.m.get_mut(&k).unwrap()["v"] = v.into_iter().map(|(l, a)| json!([l, a])).collect(); }
    for (k, x) in &itens.m { let o = x["m"].as_str().and_then(|m| j.modelos.get(m)).or_else(|| j.modelos.get(k)); if let Some(c) = o.and_then(|o| j.campo(o, "Key")).filter(|c| !c.is_empty()) { fechos.entry(c.into()).or_insert_with(|| json!([x["n"], ""])); } }
    // Região vazia não ajuda ninguém. Os números das camadas mudam junto.
    let usadas: HashSet<u64> = marcas.iter().filter_map(|m| m["p"][2].as_u64()).collect();
    let novo: Vec<Option<usize>> = { let mut n = 0; (0..camadas.len()).map(|i| usadas.contains(&(i as u64)).then(|| { n += 1; n - 1 })).collect() };
    for m in marcas.iter_mut().chain(&mut lojas) { if let Some(c) = m["p"][2].as_u64() { m["p"][2] = json!(novo[c as usize]); } }
    let camadas: Vec<Camada> = camadas.into_iter().enumerate().filter(|(i, _)| novo[*i].is_some()).map(|x| x.1).collect();
    let usados: HashSet<String> = marcas.iter().flat_map(|m| m["i"].as_array().into_iter().flatten()).filter_map(|i| i[0].as_str().map(String::from)).collect();
    let usados: HashSet<String> = usados.into_iter().chain(missoes.iter().flat_map(|m| m["premios"].as_array().into_iter().flatten()).filter_map(|p| p[0].as_str().map(String::from))).collect();
    itens.m.retain(|k, x| usados.contains(k) || !x["v"].is_null());
    let r = |x: f32| (x * 100.0).round() / 100.0;
    let cam: Vec<Value> = camadas.iter().map(|c| json!({ "n": c.nome, "ato": tr(NIVEIS[c.nivel].1), "nivel": NIVEIS[c.nivel].0, "x": r(c.base.x - c.base.l / 2.0), "z": r(c.base.z + c.base.a / 2.0), "w": (c.base.l * ESCALA).round(), "h": (c.base.a * ESCALA).round(),
        "tex": c.base.textura, "andares": c.andares.iter().map(|a| a.andar).collect::<std::collections::BTreeSet<_>>() })).collect();
    let texto = json!({ "escala": ESCALA, "camadas": cam, "marcas": marcas, "itens": itens.m, "lojas": lojas, "missoes": missoes, "sem_lugar": [], "chaves": chaves.v, "nivel_da_chave": chaves.niveis, "niveis": NIVEIS.iter().map(|n| n.0).collect::<Vec<_>>(), "lados": NIVEIS.iter().filter_map(|n| Some((n.0.to_string(), json!(lado(j, n.0)?)))).collect::<serde_json::Map<_, _>>(), "objetos": itens.objetos, "lugares": lugares, "fechos": fechos });

    Ok((camadas, itens.icones, texto.to_string()))
}
/// Em que ato vale um estoque, pelo começo do nome da tabela. 0 quando não dá para saber.
fn ato_da_tabela(t: &str) -> u8 { match t.split('_').next().unwrap_or("") { "DEN" | "FOR" | "PLA" | "GOB" | "UND" | "HAG" | "CRE" | "WLD" => 1, "HAV" | "MOO" | "SHA" | "TWN" | "SCL" => 2, "WYR" | "LOW" | "CTY" | "END" => 3, _ => 0 } }
fn chefe_ou_carga(j: &Jogo, o: &Obj) -> bool { j.campo(o, "IsBoss") == Some("1") || j.sobe(o, |o| o.tesouro.as_ref()).is_some_and(|t| !t.is_empty()) || j.sobe(o, |o| o.venda.as_ref()).is_some() || !o.leva.is_empty() || j.campo(o, "Equipment").is_some() }
fn tamanho(o: &Obj) -> f32 { o.meia.map_or_else(|| { let (mut a, c) = (0.0, &o.contorno); for i in 0..c.len() { let b = c[(i + 1) % c.len()]; a += c[i][0] * b[1] - b[0] * c[i][1]; } a.abs() / 2.0 }, |m| m[0] * m[2] * 4.0) }

/// Missões do diário e os pontos que o jogo marca para elas.
fn missoes(j: &Jogo, itens: &mut Itens, onde: &HashMap<String, Value>, chaves: &mut Chaves, marcas: &mut Vec<Value>) -> Vec<Value> {
    let abre = |n: &str| { let mut v = vec![]; for m in ["Gustav", "GustavDev", "GustavX"] { if let Some(b) = j.arq(&format!("Mods/{m}/Story/Journal/{n}.lsx")) { v.push(Lsx::ler(&String::from_utf8_lossy(&b))); } } v };
    let (q, o, c) = (abre("quest_prototypes"), abre("objective_prototypes"), abre("questcategory_prototypes"));
    let junta = |l: &[Lsx], n: &str| -> Vec<(String, HashMap<String, String>, Vec<String>, Vec<HashMap<String, String>>)> { l.iter().flat_map(|x| { let mut v = vec![]; x.todos(n, &mut v); v.into_iter().map(|x| { let mut m = vec![]; x.todos("Markers", &mut m); let mut s = vec![]; x.todos("QuestStep", &mut s); (x.nome.clone(), x.a.clone(), m.iter().map(|m| m.s("Markers").to_string()).collect(), s.iter().map(|s| { let mut a = s.a.clone(); let mut r = vec![]; s.todos("QuestRewardTables", &mut r); s.todos("QuestRewardOptionalTables", &mut r); a.insert("premios".into(), r.iter().flat_map(|r| r.a.values().cloned()).chain(Some(s.s("RewardAdditionalTreasureTable").to_string())).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(";")); a }).collect()) }).collect::<Vec<_>>() }).collect() };
    let t = |a: &HashMap<String, String>, k: &str| a.get(k).and_then(|h| j.texto(h));
    let cats: HashMap<String, String> = junta(&c, "QuestCategory").into_iter().filter_map(|x| Some((x.1.get("CategoryID")?.clone(), t(&x.1, "Description")?))).collect();
    let mut alvo: HashMap<String, String> = HashMap::new();
    for n in j.nomes(|n| n.contains("/Story/Journal/Markers/") && n.ends_with(".lsx")) { if let Some(b) = j.arq(&n) { let x = Lsx::ler(&String::from_utf8_lossy(&b)); let mut v = vec![]; x.todos("Marker", &mut v); for m in v { alvo.insert(m.s("MarkerID").into(), m.s("MarkerTargetObjectUUID").into()); } } }
    let mut l: Vec<Value> = vec![];
    let objetivos = junta(&o, "Objective");
    let mut vistas = HashSet::new();
    for (_, a, _, passos) in junta(&q, "Quest") {
        let (Some(id), Some(n)) = (a.get("QuestID").cloned(), t(&a, "QuestTitle")) else { continue };
        if !vistas.insert(id.clone()) { continue; }
        let f = chaves.n(format!("q:{id}"));
        let k = l.len();
        let mut pontos: BTreeMap<String, (Value, Vec<String>)> = BTreeMap::new();
        for (_, o, m, _) in objetivos.iter().filter(|x| x.1.get("QuestID") == Some(&id)) {
            for m in m { if let Some(p) = alvo.get(m).and_then(|u| onde.get(u)) { let e = pontos.entry(p["p"].to_string()).or_insert_with(|| (p.clone(), vec![])); if let Some(d) = t(o, "Description") && !e.1.contains(&d) { e.1.push(d); } } }
        }
        for (_, (p, d)) in pontos { marcas.push(json!({ "g": ["missao"], "f": [f], "n": n, "p": p["p"], "l": p["l"], "q": p["n"], "d": d.join("\n"), "mi": k })); }
        let mut premios: Vec<(String, bool)> = vec![];
        for t in passos.iter().flat_map(|s| s["premios"].split(';')).filter(|t| !t.is_empty()) {
            let mut v = vec![]; j.tesouro(t, true, 0, &mut v);
            for (s, _, certo) in v { if let Some(a) = itens.stat(j, &s) && !matches!(a.cat, "comum" | "traje" | "ingrediente" | "flecha" | "granada") { if let Some(p) = premios.iter_mut().find(|p| p.0 == a.chave) { p.1 |= certo; } else { premios.push((a.chave, certo)); } } }
        }
        // Prêmio sorteado de uma tabela enorme não é prêmio desta missão.
        if premios.iter().filter(|p| !p.1).count() > 12 { premios.retain(|p| p.1); }
        l.push(json!({ "id": id, "premios": premios.iter().map(|p| json!([p.0, if p.1 { 1 } else { 0 }])).collect::<Vec<_>>(), "n": n, "c": a.get("CategoryID").and_then(|c| cats.get(c)), "cid": a.get("CategoryID"), "pai": a.get("ParentQuestID").filter(|p| !p.is_empty()), "f": f, "passos": passos.iter().filter_map(|s| Some(json!([s.get("ID")?, t(s, "Description")?]))).collect::<Vec<_>>() }));
    }
    l
}
