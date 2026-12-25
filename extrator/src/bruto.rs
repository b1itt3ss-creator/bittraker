//! Leitura das tabelas, dos mapas, dos roteiros e das conversas para estruturas simples.
use crate::jogo::*;
use eldenring::param::*;
use fromsoft_formats::{mapid::MapId, emevd::Script, msb::{MapLayout, PartKind}, param::Param};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::num::NonZeroUsize;

pub type Tab<T> = BTreeMap<i32, T>;
/// Linhas de uma tabela na estrutura do tipo dela.
pub fn tabela<T: ParamDef + Clone>(ps: &BTreeMap<String, Param>, nome: &str) -> R<Tab<T>> {
    let p = ps.get(nome).ok_or(format!("sem a tabela {nome}"))?;
    if p.param_type != T::NAME && p.param_type.trim_end_matches("_ST") != T::NAME.trim_end_matches("_ST") { return Err(format!("{nome}: tipo {}", p.param_type).into()); }
    if p.row_size != size_of::<T>() { return Err(format!("{nome}: linha de {} bytes, esperava {}", p.row_size, size_of::<T>()).into()); }
    // SAFETY: T é uma estrutura C só de números e o tamanho da linha confere.
    Ok(p.rows.iter().map(|r| (r.id, unsafe { r.data.as_ptr().cast::<T>().read_unaligned() })).collect())
}

pub struct Parte { pub nome: String, pub modelo: String, pub inimigo: bool, pub npc: i32, pub fala: i32, pub pos: [f32; 3], pub ent: i32, pub grupos: Vec<i32> }
pub struct Mapa { pub id: MapId, pub partes: Vec<Parte>, pub tesouros: Vec<(i32, Option<usize>)>, pub regioes: Vec<(i32, [f32; 3])>,
    /// Estacas de Marika (a peça de cada ponto de retorno) e saltos de espírito, com `true` nos que nascem selados.
    pub estacas: Vec<usize>, pub saltos: Vec<([f32; 3], bool)> }

pub fn nomes_de_mapa(j: &Jogo, f: impl Fn(&str) -> String) -> Vec<(MapId, String)> {
    let mut v = vec![];
    for a in 10u8..=62 { for x in 0..100u8 { for z in 0..100u8 { for d in [0u8, 1, 2, 10, 11, 12] {
        let n = format!("m{a:02}_{x:02}_{z:02}_{d:02}"); let p = f(&n);
        if j.arq.contains(&p) { v.push((MapId::from_name(&n).unwrap(), p)); }
    } } } }
    v
}
fn fios() -> NonZeroUsize { std::thread::available_parallelism().unwrap_or(NonZeroUsize::MIN) }

pub fn mapas(j: &Jogo) -> R<Vec<Mapa>> {
    let v = nomes_de_mapa(j, |n| format!("/map/mapstudio/{n}.msb.dcx"));
    let r = j.arq.read_each(v.iter().map(|x| &x.1), &j.dec(), fios(), |p, b| -> Result<Mapa, String> {
        let e = |e: fromsoft_formats::Error| format!("{p}: {e}");
        let id = v.iter().find(|x| x.1 == p).unwrap().0;
        let l = MapLayout::read(b.map_err(e)?).map_err(e)?;
        let partes = l.parts.iter().map(|q| Parte {
            nome: q.name.clone(), modelo: q.model.map(|i| l.models[i].name.clone()).unwrap_or_default(), inimigo: matches!(q.kind, PartKind::Enemy | PartKind::DummyEnemy),
            npc: q.npc_param.unwrap_or(0), fala: if q.kind == PartKind::Enemy { fala(&l, q.index) } else { 0 }, pos: q.position, ent: q.entity_id, grupos: q.entity_group_ids.iter().copied().filter(|&g| g > 0).collect(),
        }).collect();
        let i32a = |d: &[u8], o: usize| d.get(o..o + 4).map_or(-1, |b| i32::from_le_bytes(b.try_into().unwrap()));
        let tesouros = l.map_events().map_err(e)?.iter().filter(|x| x.type_code == 4).map(|x| (i32a(&x.type_data, 0x10), usize::try_from(i32a(&x.type_data, 8)).ok())).filter(|t| t.0 > 0).collect();
        let estacas = l.map_events().map_err(e)?.iter().filter(|x| x.type_code == 24).filter_map(|x| usize::try_from(i32a(&x.type_data, 0)).ok()).collect();
        let saltos = l.map_regions().map_err(e)?.iter().filter(|r| matches!(r.type_code, 46 | 54)).map(|r| (r.position, r.type_code == 54)).collect();
        let regioes = l.map_regions().map_err(e)?.iter().filter(|r| r.entity_id > 0).map(|r| (r.entity_id, r.position)).collect();
        Ok(Mapa { id, partes, tesouros, regioes, estacas, saltos })
    }).map_err(|_| "falha ao ler os mapas")?;
    Ok(r.into_iter().collect::<Result<_, _>>()?)
}
/// TalkID: 4 bytes depois do NPCParamID nos dados do tipo (desvio 104 do registro aponta para eles).
fn fala(l: &MapLayout, i: usize) -> i32 {
    let Some(r) = l.sections.get(5).and_then(|s| s.records.get(i)) else { return 0 };
    let le = |o: usize| r.get(o..o + 8).map(|b| u64::from_le_bytes(b.try_into().unwrap()) as usize);
    le(104).and_then(|o| r.get(o + 16..o + 20)).map_or(0, |b| i32::from_le_bytes(b.try_into().unwrap()))
}
pub fn roteiros(j: &Jogo) -> R<Vec<(String, Script)>> {
    let mut v: Vec<String> = ["common", "common_func", "common_macro"].iter().map(|n| format!("/event/{n}.emevd.dcx")).filter(|p| j.arq.contains(p)).collect();
    v.extend(nomes_de_mapa(j, |n| format!("/event/{n}.emevd.dcx")).into_iter().map(|x| x.1));
    let r = j.arq.read_each(&v, &j.dec(), fios(), |p, b| -> Result<(String, Script), String> {
        let n = p.trim_start_matches("/event/").trim_end_matches(".emevd.dcx").to_string();
        Ok((n, Script::read(b.map_err(|e| e.to_string())?).map_err(|e| format!("{p}: {e}"))?))
    }).map_err(|_| "falha ao ler os roteiros")?;
    Ok(r.into_iter().collect::<Result<_, _>>()?)
}
/// Conversas: (mapa, nome do arquivo ESD, bytes).
pub fn conversas(j: &Jogo) -> R<Vec<(String, String, Vec<u8>)>> {
    let v = nomes_de_mapa(j, |n| format!("/script/talk/{n}.talkesdbnd.dcx"));
    let r = j.arq.read_each_binder(v.iter().map(|x| &x.1), &j.dec(), fios(), |p, b| -> Vec<(String, String, Vec<u8>)> {
        let m = p.trim_start_matches("/script/talk/").trim_end_matches(".talkesdbnd.dcx").to_string();
        b.map(|b| b.files.into_iter().filter_map(|f| Some((m.clone(), f.name?.rsplit(['\\', '/']).next()?.trim_end_matches(".esd").to_string(), f.bytes))).collect()).unwrap_or_default()
    }).map_err(|_| "falha ao ler as conversas")?;
    Ok(r.into_iter().flatten().collect())
}

macro_rules! dump { ($o:ident, $ps:ident, $n:literal, $t:ty, $($c:ident),+) => {{
    let t: Tab<$t> = tabela($ps, $n)?; $o.insert($n.into(), t.iter().map(|(i, r)| json!([i, $(r.$c()),+])).collect::<Vec<_>>().into());
}} }
/// Despejo para estudo.
pub fn despejar(j: &Jogo, saida: &std::path::Path) -> R<()> {
    let ps = &j.params()?;
    let mut o = serde_json::Map::new();
    for n in ["ItemLotParam_map", "ItemLotParam_enemy"] {
        let t: Tab<ITEMLOT_PARAM_ST> = tabela(ps, n)?;
        o.insert(n.into(), t.iter().map(|(i, r)| {
            let it = [(r.lot_item_id01(), r.lot_item_category01(), r.lot_item_base_point01(), r.lot_item_num01(), r.get_item_flag_id01()), (r.lot_item_id02(), r.lot_item_category02(), r.lot_item_base_point02(), r.lot_item_num02(), r.get_item_flag_id02()), (r.lot_item_id03(), r.lot_item_category03(), r.lot_item_base_point03(), r.lot_item_num03(), r.get_item_flag_id03()), (r.lot_item_id04(), r.lot_item_category04(), r.lot_item_base_point04(), r.lot_item_num04(), r.get_item_flag_id04()), (r.lot_item_id05(), r.lot_item_category05(), r.lot_item_base_point05(), r.lot_item_num05(), r.get_item_flag_id05()), (r.lot_item_id06(), r.lot_item_category06(), r.lot_item_base_point06(), r.lot_item_num06(), r.get_item_flag_id06()), (r.lot_item_id07(), r.lot_item_category07(), r.lot_item_base_point07(), r.lot_item_num07(), r.get_item_flag_id07()), (r.lot_item_id08(), r.lot_item_category08(), r.lot_item_base_point08(), r.lot_item_num08(), r.get_item_flag_id08())];
            json!([i, r.get_item_flag_id(), it.iter().filter(|x| x.0 > 0).collect::<Vec<_>>()])
        }).collect::<Vec<Value>>().into());
    }
    dump!(o, ps, "BonfireWarpParam", BONFIRE_WARP_PARAM_ST, eventflag_id, bonfire_entity_id, icon_id, area_no, grid_x_no, grid_z_no, pos_x, pos_y, pos_z, text_id1, bonfire_sub_category_id, cleared_event_flag_id, disp_mask00, disp_mask01, disp_mask02, text_enable_flag_id1, text_disable_flag_id1, text_enable_flag2_id1, text_disable_flag2_id1, forbidden_icon_id, alt_icon_id);
    dump!(o, ps, "WorldMapPointParam", WORLD_MAP_POINT_PARAM_ST, event_flag_id, icon_id, area_no, grid_x_no, grid_z_no, pos_x, pos_y, pos_z, text_id1, text_enable_flag_id1, text_disable_flag_id1, text_id2, text_enable_flag_id2, text_disable_flag_id2, text_id3, text_enable_flag_id3, text_type1, text_type2, cleared_event_flag_id, dist_view_icon_id, disp_min_zoom_step, select_min_zoom_step, entry_fe_type, alt_icon_id, disp_mask00, disp_mask01, disp_mask02);
    dump!(o, ps, "WorldMapLegacyConvParam", WORLD_MAP_LEGACY_CONV_PARAM_ST, src_area_no, src_grid_x_no, src_grid_z_no, src_pos_x, src_pos_y, src_pos_z, dst_area_no, dst_grid_x_no, dst_grid_z_no, dst_pos_x, dst_pos_y, dst_pos_z);
    dump!(o, ps, "GameAreaParam", GAME_AREA_PARAM_ST, bonus_soul_single, defeat_boss_flag_id, found_boss_flag_id, boss_pos_x, boss_pos_y, boss_pos_z, boss_map_area_no, boss_map_block_no, boss_map_map_no);
    dump!(o, ps, "ShopLineupParam", SHOP_LINEUP_PARAM, equip_id, equip_type, value, cost_type, event_flag_for_stock, event_flag_for_release, sell_quantity, mtrl_id, set_num);
    dump!(o, ps, "ShopLineupParam_Recipe", SHOP_LINEUP_PARAM, equip_id, equip_type, value, cost_type, event_flag_for_stock, event_flag_for_release, sell_quantity, mtrl_id, set_num);
    dump!(o, ps, "SignPuddleParam", SIGN_PUDDLE_PARAM_ST, match_area_id, area_no, grid_x_no, grid_z_no, pos_x, pos_y, pos_z, location_text_id);
    dump!(o, ps, "EquipParamGoods", EQUIP_PARAM_GOODS_ST, icon_id, goods_type, sort_group_id, sort_id, rarity, max_num);
    dump!(o, ps, "EquipParamGem", EQUIP_PARAM_GEM_ST, icon_id, sort_group_id, sort_id, rarity);
    dump!(o, ps, "EquipParamAccessory", EQUIP_PARAM_ACCESSORY_ST, icon_id, sort_group_id, sort_id, rarity, accessory_group);
    dump!(o, ps, "EquipParamWeapon", EQUIP_PARAM_WEAPON_ST, icon_id, wep_type, sort_group_id, sort_id, rarity);
    dump!(o, ps, "EquipParamProtector", EQUIP_PARAM_PROTECTOR_ST, icon_id_m, protector_category, sort_group_id, sort_id, rarity);
    dump!(o, ps, "AssetEnvironmentGeometryParam", ASSET_GEOMETORY_PARAM_ST, pick_up_item_lot_param_id, repick_item_lot_param_id, break_item_lot_param_id, pick_up_replacement_item_lot_param_id, pick_up_replacement_event_flag);
    dump!(o, ps, "NpcParam", NPC_PARAM_ST, name_id, item_lot_id_enemy, item_lot_id_map, team_type, npc_type, get_soul, role_name_id);
    dump!(o, ps, "BonfireWarpSubCategoryParam", BONFIRE_WARP_SUB_CATEGORY_PARAM_ST, text_id, tab_id, sort_id);
    let coleta: std::collections::HashSet<i32> = tabela::<ASSET_GEOMETORY_PARAM_ST>(ps, "AssetEnvironmentGeometryParam")?.iter().filter(|(_, r)| r.pick_up_item_lot_param_id() > 0 || r.repick_item_lot_param_id() > 0).map(|x| *x.0).collect();
    std::fs::write(saida.join("tabelas.json"), Value::Object(o).to_string())?;
    std::fs::write(saida.join("textos.json"), json!(j.textos("porbr")?).to_string())?;
    std::fs::write(saida.join("textos_en.json"), json!(j.textos("engus")?).to_string())?;
    let ms = mapas(j)?;
    std::fs::write(saida.join("mapas.json"), json!(ms.iter().map(|m| {
        let usados: std::collections::HashSet<usize> = m.tesouros.iter().filter_map(|t| t.1).collect();
        json!({ "id": m.id.name(), "t": m.tesouros, "r": m.regioes, "p": m.partes.iter().enumerate().filter(|(i, p)| p.inimigo || p.ent > 0 || !p.grupos.is_empty() || usados.contains(i) || modelo(&p.modelo).is_some_and(|n| coleta.contains(&n)))
            .map(|(i, p)| json!([i, p.nome, p.modelo, p.inimigo, p.npc, p.fala, p.pos, p.ent, p.grupos])).collect::<Vec<_>>() })
    }).collect::<Vec<_>>()).to_string())?;
    std::fs::write(saida.join("eventos.json"), json!(roteiros(j)?.iter().map(|(n, s)| json!([n, s.events.iter().map(|e| json!([e.id, e.instructions.iter().map(|i| json!([i.bank, i.id, i.args_i32().unwrap_or_default()])).collect::<Vec<_>>(), e.parameters.iter().map(|p| json!([p.instruction, p.target, p.source, p.bytes])).collect::<Vec<_>>()])).collect::<Vec<_>>()])).collect::<Vec<_>>()).to_string())?;
    let d = saida.join("esd"); std::fs::create_dir_all(&d)?;
    for (m, n, b) in conversas(j)? { std::fs::write(d.join(format!("{m}-{n}.esd")), b)?; }
    Ok(())
}
/// AEG099_610 → 99610.
pub fn modelo(n: &str) -> Option<i32> { let (a, b) = n.strip_prefix("AEG")?.split_once('_')?; Some(a.parse::<i32>().ok()? * 1000 + b.parse::<i32>().ok()?) }
