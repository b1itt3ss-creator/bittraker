//! Cruza tabelas, mapas, roteiros e conversas do jogo e grava `mundo.json`: itens, onde cada um está e a flag que diz se já foi pego.
use crate::{bruto::*, jogo::*};
use eldenring::param::*;
use fromsoft_formats::{Game, emevd::Script, mapid::MapId, overworld::{ConvParam, Placements, tile_origin}};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

type Item = (u8, i32); // (categoria do lote, id): 1 item, 2 arma, 3 armadura, 4 talismã, 5 cinza da guerra
#[derive(Clone, Copy, PartialEq)]
pub struct Ponto { pub x: f64, pub y: f64, pub alt: f32, pub camada: u8 }

/// Posição no desenho do mapa. A tela tem 41 azulejos de 256 m; o canto dela fica no meio do quadro 27 (x) e do 64 (y).
struct Mundo { lugares: Placements }
impl Mundo {
    fn ponto(&self, m: MapId, p: [f32; 3]) -> Option<Ponto> {
        let ([gx, gz], alt) = match tile_origin(m) {
            Some((_, o)) => (o, 0.),
            None => { let (_, o) = self.lugares.get(MapId { variant: 0, ..m })?.global_origin()?; ([o[0], o[2]], o[1]) }
        };
        let camada = match m.area { 12 => 1, 20..=28 | 40..=49 | 61 => 2, _ => 0 };
        Some(Ponto { x: gx + p[0] as f64 - 27.5 * 256., y: 64.5 * 256. - gz - p[2] as f64, alt: p[1] + alt as f32, camada })
    }
}

struct Lote { flag: u32, itens: Vec<(Item, u8, u32, u16)> } // item, quantidade, flag própria, peso
fn lotes(ps: &BTreeMap<String, fromsoft_formats::param::Param>, nome: &str, custom: &Tab<EQUIP_PARAM_CUSTOM_WEAPON_ST>) -> R<Tab<Lote>> {
    Ok(tabela::<ITEMLOT_PARAM_ST>(ps, nome)?.into_iter().map(|(i, r)| {
        macro_rules! l { ($($a:ident $b:ident $c:ident $d:ident $e:ident),+) => { [$((r.$a(), r.$b(), r.$c(), r.$d(), r.$e())),+] } }
        let v = l!(lot_item_id01 lot_item_category01 lot_item_num01 get_item_flag_id01 lot_item_base_point01, lot_item_id02 lot_item_category02 lot_item_num02 get_item_flag_id02 lot_item_base_point02, lot_item_id03 lot_item_category03 lot_item_num03 get_item_flag_id03 lot_item_base_point03, lot_item_id04 lot_item_category04 lot_item_num04 get_item_flag_id04 lot_item_base_point04, lot_item_id05 lot_item_category05 lot_item_num05 get_item_flag_id05 lot_item_base_point05, lot_item_id06 lot_item_category06 lot_item_num06 get_item_flag_id06 lot_item_base_point06, lot_item_id07 lot_item_category07 lot_item_num07 get_item_flag_id07 lot_item_base_point07, lot_item_id08 lot_item_category08 lot_item_num08 get_item_flag_id08 lot_item_base_point08);
        let itens = v.iter().map(|x| (normal(x.1 as i32, x.0, custom), x.2, x.3, x.4)).collect();
        (i, Lote { flag: r.get_item_flag_id(), itens })
    }).collect())
}
/// Arma com melhoria ou afinidade vale como a arma base; arma pronta (categoria 6) aponta para outra tabela.
fn normal(c: i32, id: i32, custom: &Tab<EQUIP_PARAM_CUSTOM_WEAPON_ST>) -> Item {
    match c { 2 => (2, id / 10000 * 10000), 6 => (2, custom.get(&id).map_or(0, |w| w.base_wep_id() / 10000 * 10000)), _ => (c.clamp(0, 9) as u8, id) }
}

/// Instruções que interessam: entregar lote (2003:4, 2003:36) e barra de vida de chefe (2003:11: entidade no 2º argumento, nome no 4º).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Papel { Lote, Chefe, Nome }
fn papel(b: i32, i: i32, arg: usize) -> Option<Papel> { match (b, i, arg) { (2003, 4 | 36, 0) => Some(Papel::Lote), (2003, 11, 1) => Some(Papel::Chefe), (2003, 11, 3) => Some(Papel::Nome), _ => None } }

/// Uma chamada de roteiro já com os papéis dos argumentos resolvidos, e todos os números que aparecem nela.
struct Chamada { arquivo: String, papeis: Vec<(Papel, i32)>, numeros: Vec<i32> }
fn chamadas(rs: &[(String, Script)]) -> Vec<Chamada> {
    // Evento modelo → quais dos seus argumentos têm papel. Um modelo pode chamar outro, daí as voltas.
    let mut modelos: HashMap<(&str, i64), HashSet<(usize, Papel)>> = HashMap::new();
    let acha = |m: &HashMap<(&str, i64), HashSet<(usize, Papel)>>, arq: &str, ev: i64| -> Vec<(usize, Papel)> {
        [arq, "common_func", "common"].iter().find_map(|a| m.get(&(*a, ev))).map(|s| s.iter().copied().collect()).unwrap_or_default()
    };
    for _ in 0..3 { for (arq, s) in rs { for e in &s.events { for p in &e.parameters {
        let Some(i) = e.instructions.get(p.instruction) else { continue };
        let arg = p.target / 4;
        let mut v = vec![];
        if i.bank == 2000 && matches!(i.id, 0 | 6) && arg >= 2 {
            let ev = i.args_i32().and_then(|a| a.get(1).copied()).unwrap_or(0);
            v = acha(&modelos, arq, ev as i64).into_iter().filter(|x| x.0 == arg - 2).map(|x| x.1).collect();
        } else if let Some(q) = papel(i.bank, i.id, arg) { v.push(q); }
        for q in v { modelos.entry((arq, e.id)).or_default().insert((p.source / 4, q)); }
    } } } }
    let mut out = vec![];
    for (arq, s) in rs { for e in &s.events {
        let (mut fixos, mut numeros) = (vec![], vec![]);
        for (k, i) in e.instructions.iter().enumerate() {
            let a = i.args_i32().unwrap_or_default();
            if i.bank == 2000 && matches!(i.id, 0 | 6) {
                let pp: Vec<_> = a.get(1).map(|&ev| acha(&modelos, arq, ev as i64)).unwrap_or_default().into_iter().filter_map(|(n, q)| Some((q, *a.get(n + 2)?))).filter(|x| x.1 > 0).collect();
                if !pp.is_empty() { out.push(Chamada { arquivo: arq.clone(), papeis: pp, numeros: a[2..].to_vec() }); }
                continue;
            }
            fixos.extend(a.iter().enumerate().filter(|(n, v)| **v > 0 && !e.parameters.iter().any(|p| p.instruction == k && p.target / 4 == *n)).filter_map(|(n, v)| Some((papel(i.bank, i.id, n)?, *v))));
            numeros.extend(a);
        }
        if !fixos.is_empty() { numeros.push(e.id as i32); out.push(Chamada { arquivo: arq.clone(), papeis: fixos, numeros }); }
    } }
    out
}

/// O besouro que rola bolas e derruba Cinzas da Guerra e materiais (modelo c4191).
fn escaravelho(npc: i32) -> bool { npc / 10000 == 4191 }

/// Constantes inteiras de uma conversa compilada (0x82 seguido do número), na ordem em que aparecem.
fn constantes(b: &[u8]) -> Vec<i32> { (0..b.len().saturating_sub(4)).filter(|&i| b[i] == 0x82).map(|i| i32::from_le_bytes(b[i + 1..i + 5].try_into().unwrap())).collect() }

fn limpo(t: &str) -> String {
    let mut o = String::new(); let mut tag = false;
    for c in t.chars() { match c { '<' => tag = true, '>' => tag = false, _ if tag => {} , '\r' => {}, c => o.push(c) } }
    o.trim().into()
}

/// Leyndell existe duas vezes no jogo, antes e depois de queimar, com graças, chefes e itens próprios no mesmo lugar.
/// A flag 118 diz qual vale; é por ela que o jogo troca o nome para Capital Cinzenta. Devolve (flag, valor em que o mapa existe).
fn versao(m: MapId) -> Option<(u32, bool)> { match (m.area, m.x) { (11, 0) => Some((118, false)), (11, 5) => Some((118, true)), _ => None } }

#[derive(Default)]
struct Marca { /** O item está nas duas versões do lugar. */ nas_duas: bool, apx: bool, tipo: &'static str, p: Option<Ponto>, mapa: Option<MapId>, nome: String, flags: Vec<u32>, itens: Vec<(Item, u8, u32)>, como: &'static str, quem: String,
    /// O que está escrito, quantas chaves pede ou se nasce selado, e para onde leva.
    texto: String, extra: u8, para: Option<(Option<Ponto>, MapId)> }

/// Chamadas de um evento comum: (roteiro, argumentos).
fn chama(rs: &[(String, Script)], ev: i32) -> Vec<(&str, Vec<i32>)> {
    rs.iter().flat_map(|(a, s)| s.events.iter().flat_map(|e| &e.instructions).filter(|i| i.bank == 2000 && i.id == 6).filter_map(|i| i.args_i32()).filter(|x| x.get(1) == Some(&ev)).map(move |x| (a.as_str(), x[2..].to_vec()))).collect()
}

pub fn gerar(j: &Jogo, idioma: &str, saida: &std::path::Path) -> R<BTreeSet<(String, u32)>> {
    let ps = &j.params()?;
    let (ms, rs, cs, tx) = std::thread::scope(|s| {
        let a = s.spawn(|| mapas(j).map_err(|e| e.to_string()));
        let b = s.spawn(|| roteiros(j).map_err(|e| e.to_string()));
        let c = s.spawn(|| conversas(j).map_err(|e| e.to_string()));
        let d = j.textos(idioma).map_err(|e| e.to_string());
        (a.join(), b.join(), c.join(), d)
    });
    let (ms, rs, cs, tx) = (ms.map_err(|_| "mapas")??, rs.map_err(|_| "roteiros")??, cs.map_err(|_| "conversas")??, tx?);
    let texto = |f: &str, id: i32| tx.get(f).and_then(|t| t.get(&id)).map(|t| limpo(t)).filter(|t| !t.is_empty() && !t.contains("[ERROR]"));
    let mundo = Mundo { lugares: Placements::from_conv(&ConvParam::from_param(ps.get("WorldMapLegacyConvParam").ok_or("sem WorldMapLegacyConvParam")?, &Game::EldenRing.legacy_conv().unwrap())?) };
    let custom = tabela::<EQUIP_PARAM_CUSTOM_WEAPON_ST>(ps, "EquipParamCustomWeapon")?;
    let (lm, le) = (lotes(ps, "ItemLotParam_map", &custom)?, lotes(ps, "ItemLotParam_enemy", &custom)?);
    let npcs = tabela::<NPC_PARAM_ST>(ps, "NpcParam")?;
    let gestos = tabela::<GESTURE_PARAM_ST>(ps, "GestureParam")?;
    let nome_npc = |n: i32| npcs.get(&n).and_then(|r| texto("NpcName", r.name_id()));

    // Entidade → lugar. O mesmo id pode estar em mais de um mapa (variantes do mesmo quadro): vale o primeiro, inimigos antes de objetos.
    let mut ents: HashMap<i32, (u8, usize, [f32; 3], i32)> = HashMap::new();
    for (k, m) in ms.iter().enumerate() {
        let mut poe = |e: i32, prio: u8, p: [f32; 3], npc: i32| { if e > 0 && ents.get(&e).is_none_or(|x| prio < x.0) { ents.insert(e, (prio, k, p, npc)); } };
        for p in &m.partes { let pr = if p.inimigo { 0 } else { 2 }; poe(p.ent, pr, p.pos, p.npc); for &g in &p.grupos { poe(g, pr + 1, p.pos, p.npc); } }
        for (e, p) in &m.regioes { poe(*e, 4, *p, 0); }
    }
    let chs = chamadas(&rs);

    // Chefes: posição e flag vêm da tabela de áreas; o nome, da barra de vida.
    let mut barra: HashMap<i32, i32> = HashMap::new();
    for c in &chs {
        let (e, n): (Vec<_>, Vec<_>) = (c.papeis.iter().filter(|p| p.0 == Papel::Chefe).collect(), c.papeis.iter().filter(|p| p.0 == Papel::Nome).collect());
        for (e, n) in e.iter().zip(&n) { barra.entry(e.1).or_insert(n.1); }
    }
    let mut marcas: Vec<Marca> = vec![];
    let mut chefe_por_flag: HashMap<i32, (Ponto, MapId, String)> = HashMap::new();
    for (id, a) in tabela::<GAME_AREA_PARAM_ST>(ps, "GameAreaParam")? {
        let flag = a.defeat_boss_flag_id(); if flag == 0 { continue; }
        let ent = ents.get(&id);
        let nome = barra.get(&id).or_else(|| barra.get(&(flag as i32))).and_then(|n| texto("NpcName", *n)).or_else(|| ent.and_then(|e| nome_npc(e.3)));
        let m = MapId { area: a.boss_map_area_no(), x: a.boss_map_block_no(), z: a.boss_map_map_no(), variant: 0 };
        // A criatura posta no mapa vale mais que a tabela, que tem áreas velhas (Messmer aparece na Árvore Sacra).
        let da_tabela = (m.area > 0).then(|| mundo.ponto(m, [a.boss_pos_x(), a.boss_pos_y(), a.boss_pos_z()])).flatten().map(|p| (m, p));
        let Some((m, p)) = ent.filter(|e| e.0 < 2).and_then(|e| Some((ms[e.1].id, mundo.ponto(ms[e.1].id, e.2)?))).or(da_tabela).or_else(|| ent.and_then(|e| Some((ms[e.1].id, mundo.ponto(ms[e.1].id, e.2)?)))) else { continue };
        let Some(nome) = nome else { eprintln!("chefe sem nome: {id}"); continue };
        for k in [id, flag as i32, a.found_boss_flag_id() as i32] { if k > 0 { chefe_por_flag.entry(k).or_insert((p, m, nome.clone())); } }
        marcas.push(Marca { apx: false, tipo: "chefe", p: Some(p), mapa: Some(m), nome, flags: vec![flag], itens: vec![], como: "", ..Default::default() });
    }

    // Os chefes principais são premiados pelo roteiro comum, que espera uma flag própria (9100…): ela é ligada (2003:66) no mesmo evento do mapa que declara o chefe derrotado (2003:12).
    for (arq, s) in &rs { if arq.starts_with("common") { continue; } for e in &s.events {
        let arg = |id: i32, n: usize| e.instructions.iter().filter(move |i| i.bank == 2003 && i.id == id).filter_map(move |i| i.args_i32().unwrap_or_default().get(n).copied());
        // Nos mapas grandes a tabela usa o mesmo id com 200 milhões a mais.
        let Some(c) = arg(12, 0).find_map(|b| chefe_por_flag.get(&b).or_else(|| chefe_por_flag.get(&(b + 200_000_000)))).cloned() else { continue };
        for n in arg(66, 1) { if (9100..=9299).contains(&n) { chefe_por_flag.entry(n).or_insert(c.clone()); } }
    } }

    // De onde sai cada lote. A primeira origem encontrada vale, da mais exata para a menos.
    #[derive(Clone)]
    struct Origem { p: Option<Ponto>, mapa: Option<MapId>, como: &'static str, quem: String }
    let mut origem: BTreeMap<(bool, i32), Vec<Origem>> = BTreeMap::new();
    let mut coleta: BTreeMap<Item, Vec<Ponto>> = BTreeMap::new();
    let assets = tabela::<ASSET_GEOMETORY_PARAM_ST>(ps, "AssetEnvironmentGeometryParam")?;
    let mut derruba: BTreeMap<(bool, i32), Vec<Ponto>> = BTreeMap::new();
    let base = |id: MapId| id.variant == 0;
    let mut ordem: Vec<usize> = (0..ms.len()).collect(); ordem.sort_by_key(|&k| !base(ms[k].id));
    for &k in &ordem {
        let m = &ms[k];
        for &(l, parte) in &m.tesouros {
            let p = parte.and_then(|i| m.partes.get(i)).and_then(|q| mundo.ponto(m.id, q.pos));
            let modelo = parte.and_then(|i| m.partes.get(i)).map_or("", |q| q.modelo.as_str());
            let como = if modelo.contains("_63") { "bau" } else if modelo.starts_with('c') { "corpo" } else { "chao" };
            origem.entry((false, l)).or_default().push(Origem { p, mapa: Some(m.id), como, quem: String::new() });
        }
        for q in &m.partes {
            if q.inimigo { if let Some(n) = npcs.get(&q.npc) { for (en, l) in [(true, n.item_lot_id_enemy()), (false, n.item_lot_id_map())] { if l > 0 {
                let p = mundo.ponto(m.id, q.pos);
                origem.entry((en, l)).or_default().push(Origem { p, mapa: Some(m.id), como: if escaravelho(q.npc) { "escaravelho" } else { "inimigo" }, quem: nome_npc(q.npc).unwrap_or_default() });
                if let Some(p) = p && base(m.id) { derruba.entry((en, l)).or_default().push(p); }
            } } } }
            else if let Some(a) = modelo(&q.modelo).and_then(|n| assets.get(&n)) {
                for l in [a.pick_up_item_lot_param_id(), a.repick_item_lot_param_id()] { if let Some(r) = lm.get(&l) && let Some(p) = mundo.ponto(m.id, q.pos) {
                    for i in &r.itens { if i.0.1 > 0 { let v = coleta.entry(i.0).or_default(); if !v.iter().any(|o| (o.x - p.x).abs() < 1. && (o.y - p.y).abs() < 1.) { v.push(p); } } }
                } }
            }
        }
    }
    // Quando a entrega não cita ninguém, serve quem aparece junto da mesma flag em outra parte do mesmo roteiro.
    let mut grupos: HashMap<&str, Vec<Vec<i32>>> = HashMap::new();
    for (arq, s) in &rs { for e in &s.events {
        let mut todos = vec![e.id as i32];
        for i in &e.instructions { let a = i.args_i32().unwrap_or_default(); if i.bank == 2000 { grupos.entry(arq).or_default().push(a.get(2..).unwrap_or(&[]).to_vec()); } else { todos.extend(a); } }
        if e.id >= 10_000 { grupos.entry(arq).or_default().push(todos); }
    } }
    let acha_ent = |ns: &[i32], arq: &str| ns.iter().filter(|n| **n >= 1_000_000).filter_map(|n| ents.get(n)).filter(|e| ms[e.1].id.name().is_some_and(|n| arq.starts_with("common") || n[..6] == arq[..6])).min_by_key(|e| e.0);
    for c in &chs { for (q, l) in &c.papeis { if *q != Papel::Lote || !lm.contains_key(l) { continue; }
        let ns: Vec<i32> = c.numeros.iter().copied().filter(|n| n != l).collect();
        let e = acha_ent(&ns, &c.arquivo).or_else(|| ns.iter().filter(|n| **n >= 1_000_000).find_map(|n| grupos.get(c.arquivo.as_str())?.iter().filter(|g| g.contains(n)).find_map(|g| acha_ent(g, &c.arquivo))));
        let pe = e.and_then(|e| mundo.ponto(ms[e.1].id, e.2));
        // Vale o chefe do próprio mapa ou quem está perto da entrega: a torre divina, por exemplo, só espera a flag de um chefe de outro lugar.
        let chefe = c.numeros.iter().filter_map(|n| chefe_por_flag.get(n)).find(|x| c.arquivo.starts_with("common") || x.1.name().is_some_and(|n| c.arquivo.starts_with(&n[..6]) && x.1.area < 60) || pe.is_none_or(|p| p.camada == x.0.camada && (p.x - x.0.x).hypot(p.y - x.0.y) < 200.));
        let o = if let Some((p, m, n)) = chefe { Origem { p: Some(*p), mapa: Some(*m), como: "chefe", quem: n.clone() } } else {
            Origem { p: pe, mapa: e.map(|e| ms[e.1].id).or_else(|| MapId::from_name(&c.arquivo)), como: if e.is_some_and(|e| escaravelho(e.3)) { "escaravelho" } else if e.is_some_and(|e| e.0 < 2 && e.3 > 0) { "inimigo" } else { "evento" }, quem: e.and_then(|e| nome_npc(e.3)).unwrap_or_default() }
        };
        origem.entry((false, *l)).or_default().push(o);
    } }

    // Conversas: quem fala, onde fica, o que entrega e o que vende.
    let mut falas: HashMap<i32, Vec<(usize, &Parte)>> = HashMap::new();
    for &k in &ordem { for p in &ms[k].partes { if p.fala > 0 { falas.entry(p.fala).or_default().push((k, p)); } } }
    let venda = tabela::<SHOP_LINEUP_PARAM>(ps, "ShopLineupParam")?;
    struct Loja { quem: String, p: Option<Ponto>, mapa: Option<MapId>, linhas: BTreeSet<i32> }
    let mut lojas: BTreeMap<String, Loja> = BTreeMap::new();
    let mut visto: HashSet<String> = HashSet::new();
    for (_, nome, b) in &cs {
        if !visto.insert(nome.clone()) { continue; }
        // t302001000 = personagem 302 no mapa 10_00: se essa fala não está em nenhum mapa, serve outro lugar do mesmo personagem.
        let Some(v) = nome.trim_start_matches('t').parse::<i32>().ok().and_then(|t| falas.get(&t).or_else(|| falas.iter().filter(|f| f.0 / 1_000_000 == t / 1_000_000).min_by_key(|f| f.0).map(|f| f.1))) else { continue };
        let (k, parte) = v[0];
        let quem = v.iter().find_map(|x| nome_npc(x.1.npc)).unwrap_or_default();
        let (p, mapa) = (mundo.ponto(ms[k].id, parte.pos), Some(ms[k].id));
        let ns = constantes(b);
        for l in ns.iter().filter(|l| **l >= 100000 && lm.contains_key(l)).collect::<BTreeSet<_>>() { origem.entry((false, *l)).or_default().push(Origem { p, mapa, como: "conversa", quem: quem.clone() }); }
        for w in ns.windows(2) { if w[0] >= 100000 && !(112000..113000).contains(&w[0]) && w[1] > w[0] && w[1] - w[0] < 1000 {
            let l: Vec<i32> = venda.range(w[0]..=w[1]).map(|x| *x.0).collect();
            if !l.is_empty() && !quem.is_empty() { lojas.entry(format!("{quem}@{}", p.map_or(0, |p| p.x as i64))).or_insert(Loja { quem: quem.clone(), p, mapa, linhas: BTreeSet::new() }).linhas.extend(l); }
        } }
    }

    // Personagens que só aparecem durante missões: o lote está na ficha deles, e o lugar é o de outra aparição com o mesmo nome.
    let mut por_nome: HashMap<String, (usize, [f32; 3])> = HashMap::new();
    for &k in &ordem { for q in &ms[k].partes { if q.inimigo && let Some(n) = nome_npc(q.npc) { por_nome.entry(n).or_insert((k, q.pos)); } } }
    for (id, n) in &npcs { for (en, l) in [(true, n.item_lot_id_enemy()), (false, n.item_lot_id_map())] { if l > 0 && !origem.contains_key(&(en, l)) && let Some(quem) = nome_npc(*id) {
        let o = por_nome.get(&quem);
        origem.insert((en, l), vec![Origem { p: o.and_then(|o| mundo.ponto(ms[o.0].id, o.1)), mapa: o.map(|o| ms[o.0].id), como: "inimigo", quem }]);
    } } }

    // Último recurso: o centro do quadro (ou da masmorra) de onde vem o roteiro. Fica marcado como aproximado.
    let centro = |m: MapId| if m.area >= 60 { mundo.ponto(m, [0.; 3]) } else { ms.iter().find(|x| x.id == m).and_then(|x| { let v: Vec<Ponto> = x.partes.iter().filter(|p| p.inimigo).filter_map(|p| mundo.ponto(m, p.pos)).collect(); let n = v.len() as f64; v.first().map(|p| Ponto { x: v.iter().map(|p| p.x).sum::<f64>() / n, y: v.iter().map(|p| p.y).sum::<f64>() / n, ..*p }) }) };

    // Itens ganhos uma vez só: lote base mais os seguintes, até começar outro lote conhecido.
    let mut feito: HashSet<(bool, i32)> = HashSet::new();
    let mut perdidos: Vec<(bool, i32)> = vec![];
    let bases: Vec<((bool, i32), Vec<Origem>)> = origem.iter().map(|(k, v)| (*k, v.clone())).collect();
    for ((en, l), os) in bases {
        let t = if en { &le } else { &lm };
        let o = os.iter().find(|o| o.p.is_some()).or(os.first()).unwrap();
        let (mut itens, mut n) = (vec![], l);
        while let Some(r) = t.get(&n) && (n == l || !origem.contains_key(&(en, n))) {
            if feito.insert((en, n)) { for i in &r.itens { let f = if i.2 > 0 { i.2 } else { r.flag }; if i.0.1 > 0 && f > 0 { itens.push((i.0, i.1, f)); } } }
            n += 1;
        }
        if itens.is_empty() { continue; }
        let p = o.p.or_else(|| o.mapa.and_then(centro));
        marcas.push(Marca { nas_duas: os.iter().any(|x| x.mapa.and_then(versao) != o.mapa.and_then(versao)), apx: o.p.is_none() && p.is_some(), tipo: "item", p, mapa: o.mapa, nome: String::new(), flags: itens.iter().map(|i| i.2).collect::<BTreeSet<_>>().into_iter().collect(), itens, como: o.como, quem: o.quem.clone(), ..Default::default() });
    }
    for (en, t) in [(false, &lm), (true, &le)] { for (l, r) in t { if !feito.contains(&(en, *l)) && r.itens.iter().any(|i| i.0.1 > 0 && (i.2 > 0 || r.flag > 0)) { perdidos.push((en, *l)); } } }

    // Graças, locais do mapa e efígies de invocação.
    let sub = tabela::<BONFIRE_WARP_SUB_CATEGORY_PARAM_ST>(ps, "BonfireWarpSubCategoryParam")?;
    let mut gracas: Vec<(Ponto, MapId, String, String)> = vec![];
    for g in tabela::<BONFIRE_WARP_PARAM_ST>(ps, "BonfireWarpParam")?.values() {
        let m = MapId { area: g.area_no(), x: g.grid_x_no(), z: g.grid_z_no(), variant: 0 };
        let (Some(nome), Some(p)) = (texto("PlaceName", g.text_id1()), mundo.ponto(m, [g.pos_x(), g.pos_y(), g.pos_z()]).or((m.area == 11 && m.x == 10).then_some(MESA))) else { continue };
        let reg = sub.get(&(g.bonfire_sub_category_id() as i32)).and_then(|s| texto("PlaceName", g.bonfire_sub_category_id() as i32).or_else(|| texto("GR_MenuText", s.text_id()))).unwrap_or_default();
        gracas.push((p, m, nome.clone(), reg));
        marcas.push(Marca { apx: false, tipo: "graca", p: Some(p), mapa: Some(m), nome, flags: vec![g.eventflag_id()], itens: vec![], como: "", ..Default::default() });
    }
    let mut icones: BTreeSet<(String, u32)> = BTreeSet::new();
    let mut icone_local: Vec<(usize, u16)> = vec![];
    for g in tabela::<WORLD_MAP_POINT_PARAM_ST>(ps, "WorldMapPointParam")?.values() {
        let m = MapId { area: g.area_no(), x: g.grid_x_no(), z: g.grid_z_no(), variant: 0 };
        if matches!(g.icon_id(), 80..=88) { continue; }
        let (Some(nome), Some(p)) = (texto("PlaceName", g.text_id1()), mundo.ponto(m, [g.pos_x(), g.pos_y(), g.pos_z()])) else { continue };
        icone_local.push((marcas.len(), g.icon_id())); icones.insert(("local".into(), g.icon_id() as u32));
        marcas.push(Marca { apx: false, tipo: "local", p: Some(p), mapa: Some(m), nome, flags: vec![g.event_flag_id()], itens: vec![], como: "", ..Default::default() });
    }
    for (id, g) in tabela::<SIGN_PUDDLE_PARAM_ST>(ps, "SignPuddleParam")? {
        let m = MapId { area: g.area_no(), x: g.grid_x_no(), z: g.grid_z_no(), variant: 0 };
        let Some(p) = mundo.ponto(m, [g.pos_x(), g.pos_y(), g.pos_z()]) else { continue };
        marcas.push(Marca { apx: false, tipo: "efigie", p: Some(p), mapa: Some(m), nome: texto("PlaceName", g.location_text_id()).unwrap_or_default(), flags: vec![id as u32], itens: vec![], como: "", ..Default::default() });
    }
    // Personagens com nome e fala, um por lugar.
    let mut ja: HashSet<(String, i64, i64)> = HashSet::new();
    for &k in &ordem { for q in &ms[k].partes { if q.fala > 0 && let Some(n) = nome_npc(q.npc) && let Some(p) = mundo.ponto(ms[k].id, q.pos) && ja.insert((n.clone(), p.x as i64 / 24, p.y as i64 / 24)) {
        marcas.push(Marca { apx: false, tipo: "npc", p: Some(p), mapa: Some(ms[k].id), nome: n, flags: vec![], itens: vec![], como: "", ..Default::default() });
    } } }

    // O que não tem tabela própria: vem das peças dos mapas e das chamadas de roteiro.
    let mut poe = |tipo: &'static str, p: Option<Ponto>, m: MapId, junto: f64, r: Marca| {
        let Some(p) = p else { return };
        // O mesmo objeto se repete nas variantes e nas versões distantes de cada quadro.
        if marcas.iter().any(|o| o.tipo == tipo && o.p.is_some_and(|q| q.camada == p.camada && (q.x - p.x).hypot(q.y - p.y) < junto && (q.alt - p.alt).abs() < junto as f32 + 4.) && (r.flags.is_empty() || o.flags == r.flags)) { return; }
        marcas.push(Marca { tipo, p: Some(p), mapa: Some(m), ..r });
    };
    for &k in &ordem {
        let m = &ms[k];
        for &i in &m.estacas { if let Some(q) = m.partes.get(i) { poe("estaca", mundo.ponto(m.id, q.pos), m.id, 6., Marca::default()); } }
        for &(p, selado) in &m.saltos { poe("salto", mundo.ponto(m.id, p), m.id, 12., Marca { extra: selado as u8, ..Default::default() }); }
        for q in &m.partes { if q.modelo == "AEG099_130" { poe("telescopio", mundo.ponto(m.id, q.pos), m.id, 6., Marca::default()); } }
    }
    let lugar_de = |e: i32| ents.get(&e).map(|e| (mundo.ponto(ms[e.1].id, e.2), ms[e.1].id));
    let nome_flag: HashMap<u32, String> = tabela::<WORLD_MAP_POINT_PARAM_ST>(ps, "WorldMapPointParam")?.values().filter(|g| g.event_flag_id() > 0).filter_map(|g| Some((g.event_flag_id(), texto("PlaceName", g.text_id1())?))).collect();
    // Evento comum → tipo, qual argumento é o objeto e qual é a flag (ou nenhuma).
    for (ev, tipo, obj, flag) in [(90005500, "elevador", 3, None), (90005525, "parede", 1, Some(0)), (90005620, "selo", 2, Some(0)), (90005683, "guia", 1, Some(0)), (90005631, "monumento", 0, None), (90005792, "invasor", 3, Some(0)), (90005605, "portal", 0, None), (90005450, "mausoleu", 0, None), (90005570, "gesto", 2, Some(0))] {
        for (_, a) in chama(&rs, ev) {
            let n = |i: usize| a.get(i).copied().unwrap_or(0);
            let Some((p, m)) = lugar_de(n(obj)) else { continue };
            let mut r = Marca { flags: flag.map(|i| n(i) as u32).into_iter().collect(), ..Default::default() };
            match tipo {
                "selo" => r.extra = if n(3) > 0 { 2 } else { 1 },
                "guia" => r.nome = nome_flag.get(&r.flags[0]).cloned().unwrap_or_default(),
                "monumento" => r.texto = texto("EventTextForMap", n(1)).unwrap_or_default(),
                "invasor" => r.nome = nome_npc(ents[&n(3)].3).unwrap_or_default(),
                "portal" => r.para = lugar_de(n(2)),
                "gesto" => r.nome = gestos.get(&n(1)).and_then(|g| texto("GoodsName", g.item_id())).unwrap_or_default(),
                _ => {}
            }
            if matches!(tipo, "invasor" | "gesto") && r.nome.is_empty() { continue; }
            poe(tipo, p, m, if tipo == "invasor" { 2000. } else { 3. }, r);
        }
    }

    // Lugar e região: o nome da masmorra, ou a graça mais próxima.
    let onde = |p: Option<Ponto>, m: Option<MapId>| -> (String, String) {
        let Some(m) = m else { return Default::default() };
        let mesma: Vec<_> = gracas.iter().filter(|g| g.1.area == m.area && g.1.x == m.x && (m.area >= 60 || g.1.z == m.z) && m.area < 60).collect();
        
        let g = if mesma.is_empty() { perto(gracas.iter().filter(|g| p.is_none_or(|p| g.0.camada == p.camada)).collect(), p) } else { perto(mesma.clone(), p).or(mesma.first().copied()) };
        let id = m.area as i32 * 1000 + m.x as i32 * 10 + m.z as i32;
        let masmorra = (m.area < 60).then(|| texto("PlaceName", id).or_else(|| texto("PlaceName", id / 10 * 10))).flatten();
        let regiao = g.map(|g| g.3.clone()).unwrap_or_default();
        (masmorra.unwrap_or_else(|| g.map(|g| g.2.clone()).unwrap_or_default()), regiao)
    };

    // Catálogo: tudo que tem nome e alguma origem.
    let mut usados: BTreeSet<Item> = coleta.keys().copied().collect();
    for m in &marcas { usados.extend(m.itens.iter().map(|i| i.0)); }
    for l in &perdidos { for i in &(if l.0 { &le } else { &lm })[&l.1].itens { if i.0.1 > 0 { usados.insert(i.0); } } }
    let mut sorte: BTreeMap<Item, (f32, Vec<Ponto>)> = BTreeMap::new();
    for ((en, l), pts) in &derruba {
        let (t, mut n) = (if *en { &le } else { &lm }, *l);
        while let Some(r) = t.get(&n) && (n == *l || !origem.contains_key(&(*en, n))) {
            let total: u32 = r.itens.iter().map(|i| i.3 as u32).sum();
            for i in &r.itens { if i.0.1 > 0 && i.2 == 0 && r.flag == 0 && i.3 > 0 {
                let e = sorte.entry(i.0).or_default(); e.0 = e.0.max(i.3 as f32 * 100. / total as f32); e.1.extend(pts); usados.insert(i.0);
            } }
            n += 1;
        }
    }
    let mut vendas: BTreeMap<Item, Vec<(usize, i32, u8, i16, u32)>> = BTreeMap::new();
    let lojas: Vec<Loja> = lojas.into_values().collect();
    for (k, l) in lojas.iter().enumerate() { for i in &l.linhas { let v = &venda[i];
        let c = match v.equip_type() { 0 => 2, 1 => 3, 2 => 4, 3 => 1, 4 => 5, 5 => 6, _ => continue };
        let it = normal(c, v.equip_id(), &custom); if it.1 <= 0 { continue; }
        usados.insert(it); vendas.entry(it).or_default().push((k, v.value(), v.cost_type(), v.sell_quantity(), v.event_flag_for_stock()));
    } }
    let (bens, armas, armaduras, talis, gemas) = (tabela::<EQUIP_PARAM_GOODS_ST>(ps, "EquipParamGoods")?, tabela::<EQUIP_PARAM_WEAPON_ST>(ps, "EquipParamWeapon")?, tabela::<EQUIP_PARAM_PROTECTOR_ST>(ps, "EquipParamProtector")?, tabela::<EQUIP_PARAM_ACCESSORY_ST>(ps, "EquipParamAccessory")?, tabela::<EQUIP_PARAM_GEM_ST>(ps, "EquipParamGem")?);
    let mut itens = serde_json::Map::new();
    for i in &usados {
        let (arq, d) = match i.0 {
            1 => ("Goods", bens.get(&i.1).map(|r| (r.icon_id() as u32, grupo_bem(i.1, r.goods_type(), &texto("GoodsName", i.1).unwrap_or_default()), r.sort_id()))),
            2 => ("Weapon", armas.get(&i.1).map(|r| (r.icon_id() as u32, match r.wep_type() { 81..=86 => "municao", 65..=69 | 90 => "escudo", _ => "arma" }, r.sort_id()))),
            3 => ("Protector", armaduras.get(&i.1).map(|r| (r.icon_id_m() as u32, "armadura", r.sort_id()))),
            4 => ("Accessory", talis.get(&i.1).map(|r| (r.icon_id() as u32, "talisma", r.sort_id()))),
            5 => ("Gem", gemas.get(&i.1).map(|r| (r.icon_id() as u32, "cinza_guerra", r.sort_id()))),
            _ => continue,
        };
        let (Some(nome), Some((ic, g, ord))) = (texto(&format!("{arq}Name"), i.1), d) else { continue };
        // A runa ativada na torre tem o mesmo nome da que o chefe dá.
        let nome = if i.0 == 1 && (191..=196).contains(&i.1) { format!("{nome} ({})", if idioma == "porbr" { "restaurada" } else { "restored" }) } else { nome };
        icones.insert(("item".into(), ic));
        let sub = match i.0 { 2 => armas[&i.1].wep_type() as i32, 3 => armaduras[&i.1].protector_category() as i32, _ => 0 };
        let mut o = json!({ "n": nome, "g": g, "i": ic, "o": ord });
        if sub > 0 || i.0 == 3 { o["s"] = sub.into(); }
        for (k, f) in [("r", "Info"), ("d", "Caption")] { if let Some(t) = texto(&format!("{arq}{f}"), i.1) { o[k] = t.into(); } }
        if let Some(v) = vendas.get(i) { o["v"] = json!(v); }
        if let Some(v) = coleta.get(i) { o["c"] = pontos(v, 100000); }
        if let Some((c, v)) = sorte.get(i) { o["q"] = json!((c * 100.).round() / 100.); o["e"] = pontos(v, 150); }
        itens.insert(chave(i), o);
    }
    // Chefe principal: quem dá Lembrança ou Grande Runa. Os outros se dividem entre mundo aberto e masmorras.
    let grandes: HashSet<&str> = marcas.iter().filter(|m| m.como == "chefe" && m.itens.iter().any(|i| i.0.0 == 1 && bens.get(&i.0.1).is_some_and(|r| matches!(grupo_bem(i.0.1, r.goods_type(), ""), "lembranca" | "grande_runa")))).map(|m| m.quem.as_str()).collect();
    let marcas_json: Vec<Value> = marcas.iter().enumerate().filter_map(|(n, m)| {
        let its: Vec<Value> = m.itens.iter().filter(|i| itens.contains_key(&chave(&i.0))).map(|i| json!([chave(&i.0), i.1, i.2])).collect();
        if m.tipo == "item" && its.is_empty() { return None; }
        let (lugar, regiao) = onde(m.p, m.mapa);
        let mut o = json!({ "t": m.tipo, "f": m.flags, "l": lugar, "r": regiao });
        if let Some(p) = m.p { o["p"] = json!([(p.x * 10.).round() / 10., (p.y * 10.).round() / 10., p.camada, p.alt.round()]); }
        if m.tipo == "chefe" { o["c"] = if grandes.contains(m.nome.as_str()) { "principal" } else if m.mapa.is_some_and(|m| m.area >= 60) { "campo" } else { "masmorra" }.into(); }
        if m.apx { o["apx"] = true.into(); }
        if !m.nome.is_empty() { o["n"] = m.nome.clone().into(); }
        if !its.is_empty() { o["i"] = its.into(); }
        if !m.como.is_empty() { o["como"] = m.como.into(); }
        if !m.texto.is_empty() { o["d"] = m.texto.clone().into(); }
        if m.extra > 0 { o["x"] = m.extra.into(); }
        if let Some((p, d)) = m.para { let (l, r) = onde(p, Some(d)); o["para"] = if l.is_empty() { r } else { l }.into(); if let Some(p) = p { o["ate"] = json!([p.x.round(), p.y.round(), p.camada]); } }
        if !m.quem.is_empty() { o["q"] = m.quem.clone().into(); }
        if let Some(x) = icone_local.iter().find(|x| x.0 == n) { o["ic"] = x.1.into(); }
        if let Some((f, on)) = m.mapa.and_then(versao).filter(|_| !m.nas_duas) { o["so"] = json!([f, on as u8]); }
        if let Some(x) = m.mapa.and_then(|m| m.name()) { o["m"] = x.into(); }
        Some(o)
    }).collect();
    let lojas_json: Vec<Value> = lojas.iter().map(|l| { let (lugar, regiao) = onde(l.p, l.mapa); json!({ "n": l.quem, "p": l.p.map(|p| json!([p.x.round(), p.y.round(), p.camada])), "l": lugar, "r": regiao }) }).collect();
    let sem_lugar: Vec<Value> = perdidos.iter().flat_map(|l| { let r = &(if l.0 { &le } else { &lm })[&l.1]; r.itens.iter().filter(|i| itens.contains_key(&chave(&i.0))).map(|i| json!([chave(&i.0), i.1, if i.2 > 0 { i.2 } else { r.flag }, l.1])).collect::<Vec<_>>() }).collect();
    let lugares: serde_json::Map<String, Value> = mundo.lugares.maps.keys().filter_map(|m| { let p = mundo.ponto(*m, [0.; 3])?; Some((format!("{}_{}_{}", m.area, m.x, m.z), json!([p.x, p.y, p.camada, p.alt]))) }).collect();
    // Ícones de graça, efígie e afins, que o jogo usa sem texto.
    for i in 0..=99 { icones.insert(("local".into(), i)); }
    println!("itens {} · marcas {} (sem posição {}) · lojas {} · sem lugar {} · coletas {}", itens.len(), marcas_json.len(), marcas_json.iter().filter(|m| m.get("p").is_none()).count(), lojas_json.len(), sem_lugar.len(), coleta.values().map(|v| v.len()).sum::<usize>());
    gravar(&saida.join("mundo.json"), json!({ "formato": 4, "lado": crate::mapa::LADO, "lugares": lugares, "itens": itens, "marcas": marcas_json, "lojas": lojas_json, "sem_lugar": sem_lugar }).to_string().as_bytes())?;
    Ok(icones)
}
/// A Mesa Redonda não fica em lugar nenhum do mundo; o mapa do jogo a mostra no canto do mar, a oeste de Limgrave.
const MESA: Ponto = Ponto { x: 2150., y: 8050., alt: 0., camada: 0 };
type Graca = (Ponto, MapId, String, String);
fn perto(v: Vec<&Graca>, p: Option<Ponto>) -> Option<&Graca> { let p = p?; v.into_iter().min_by(|a, b| dist(a.0, p).total_cmp(&dist(b.0, p))) }
fn dist(a: Ponto, b: Ponto) -> f64 { (a.x - b.x).powi(2) + (a.y - b.y).powi(2) }
fn chave(i: &Item) -> String { format!("{}:{}", i.0, i.1) }
/// Lista enxuta [x, y, camada, …], espalhada quando passa do limite.
fn pontos(v: &[Ponto], limite: usize) -> Value { let passo = v.len().div_ceil(limite).max(1); v.iter().step_by(passo).flat_map(|p| [p.x.round() as i64, p.y.round() as i64, p.camada as i64]).collect::<Vec<_>>().into() }

fn grupo_bem(id: i32, tipo: u8, _nome: &str) -> &'static str {
    match (id, tipo) {
        (8148..=8153 | 10080 | 2008000, _) => "grande_runa", (10010, _) => "semente", (10020, _) => "lagrima", (10030, _) => "memoria", (10040, _) => "bolsa", (2010000, _) => "umbra", (2010100, _) => "umbra_espirito",
        (8200..=8206 | 2008200..=2008202, _) => "pintura", (8185 | 2008033, _) => "larval", (8600..=8699 | 2008600..=2008699, _) => "mapa", (8000, _) => "chave_pedra",
        (9300..=9499 | 2009300..=2009499, _) => "receita", (8910..=8990 | 2008910..=2008990, _) => "sino", (2900..=2919 | 2002950..=2002969, _) => "runa",
        (10100..=10199, _) => "forja", (10900..=10919, _) => "lirio",
        (_, 1) => "chave", (_, 2) => "material", (_, 3) => "lembranca", (_, 5 | 17) => "feitico", (_, 16 | 18) => "encantamento", (_, 7 | 8) => "espirito",
        (_, 10) => "cristal", (_, 11) => "pote", (_, 12) => "nota", (_, 14) => "forja", (_, 15) => "grande_runa", _ => "consumivel",
    }
}
