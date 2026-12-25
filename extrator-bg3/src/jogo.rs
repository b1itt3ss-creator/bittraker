//! Junta o que está espalhado nos `.pak`: textos, modelos de objeto, estatísticas e tabelas de tesouro.
use idioma::tr;
use larian::{loca, Lsf, No, Pak};
use std::collections::HashMap;
use std::path::Path;

/// A ordem importa: o que vem depois substitui o que veio antes.
pub const MODULOS: [&str; 5] = ["Shared", "SharedDev", "Gustav", "GustavDev", "GustavX"];
const CAMPOS: [&str; 32] = ["Name", "DisplayName", "Description", "TechnicalDescription", "Icon", "Stats", "Type", "Key", "IsKey", "LockDifficultyClassID", "DisarmDifficultyClassID", "IsTrap", "IsBoss", "StoryItem", "CanBePickedUp", "InventoryType", "IsPortal", "SubLevelName", "Title", "DefaultDialog", "Faction", "DefaultState", "Destroyed", "owner", "IsPublicDomain", "Tooltip", "LevelName", "Equipment", "Archetype", "UnknownDescription", "IsPlayer", "BookType"];

/// Modelo ou objeto colocado no mundo. Só os campos usados.
#[derive(Default, Clone)]
pub struct Obj { pub id: String, pub pai: String, pub a: HashMap<&'static str, String>, pub tesouro: Option<Vec<String>>, pub venda: Option<Vec<String>>, pub leva: Vec<(String, String, u32)>, pub livro: Option<String>, pub pos: [f32; 3], pub giro: [f32; 4], pub escala: f32, /** Área de um gatilho: meia medida da caixa, ou contorno e altura. */ pub meia: Option<[f32; 3]>, pub contorno: Vec<[f32; 2]>, pub altura: f32 }

fn lista(n: &No, nome: &str, item: &str) -> Option<Vec<String>> {
    let l: Vec<String> = n.varios(nome).flat_map(|x| x.varios(item).filter_map(|i| i.s("Object")).collect::<Vec<_>>()).collect();
    (!l.is_empty()).then(|| l.into_iter().filter(|x| x != "Empty").collect())
}
fn livro(n: &No) -> Option<String> {
    n.s("BookId").filter(|b| !b.is_empty()).or_else(|| n.filhos().find_map(|f| livro(&f)))
}
pub fn objeto(n: &No, pai: &str) -> Option<Obj> {
    let mut o = Obj { id: n.s("MapKey")?, pai: n.s(pai).unwrap_or_default(), escala: 1.0, giro: [0.0, 0.0, 0.0, 1.0], ..Default::default() };
    for (k, v) in n.atributos() { if let Some(c) = CAMPOS.iter().find(|c| **c == k) { let t = v.texto(); if !t.is_empty() { o.a.insert(c, t); } } }
    o.tesouro = lista(n, "InventoryList", "InventoryItem").or_else(|| lista(n, "Treasures", "TreasureItem"));
    o.venda = lista(n, "TradeTreasures", "TreasureItem");
    o.livro = n.filhos().filter(|f| f.nome().starts_with("OnUse")).find_map(|f| livro(&f));
    for i in n.varios("ItemList").flat_map(|l| l.varios("Item").collect::<Vec<_>>()) { o.leva.push((i.s("ItemName").unwrap_or_default(), i.s("TemplateID").unwrap_or_default(), i.n("Amount").unwrap_or(1.0) as u32)); }
    o.meia = n.vec("Extents").filter(|p| p.len() == 3).map(|p| [p[0], p[1], p[2]]);
    o.contorno = n.varios("Points").filter_map(|p| p.vec("Object").filter(|p| p.len() == 2).map(|p| [p[0], p[1]])).collect();
    o.altura = n.n("Height").unwrap_or(0.0) as f32;
    if let Some(t) = n.filho("Transform") {
        if let Some(p) = t.vec("Position").filter(|p| p.len() == 3) { o.pos = [p[0], p[1], p[2]]; }
        if let Some(p) = t.vec("RotationQuat").filter(|p| p.len() == 4) { o.giro = [p[0], p[1], p[2], p[3]]; }
        o.escala = t.n("Scale").unwrap_or(1.0) as f32;
    }
    Some(o)
}

/// Nó de um arquivo `.lsx`.
pub struct Lsx { pub nome: String, pub a: HashMap<String, String>, pub filhos: Vec<Lsx> }
impl Lsx {
    pub fn ler(t: &str) -> Lsx {
        let mut p = vec![Lsx { nome: String::new(), a: HashMap::new(), filhos: vec![] }];
        for tag in t.split('<').skip(1) {
            let v = |n: &str| tag.split_once(&format!(" {n}=\"")).and_then(|x| x.1.split_once('"')).map(|x| x.0.replace("&amp;", "&").replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">"));
            if tag.starts_with("node ") {
                p.push(Lsx { nome: v("id").unwrap_or_default(), a: HashMap::new(), filhos: vec![] });
                if !tag.contains("/>") { continue; }
            } else if tag.starts_with("attribute ") {
                if let (Some(k), Some(x)) = (v("id"), v("handle").or_else(|| v("value"))) { p.last_mut().unwrap().a.insert(k, x); }
                continue;
            } else if !tag.starts_with("/node") { continue; }
            if p.len() > 1 { let n = p.pop().unwrap(); p.last_mut().unwrap().filhos.push(n); }
        }
        p.swap_remove(0)
    }
    pub fn s(&self, k: &str) -> &str { self.a.get(k).map_or("", |x| x) }
    pub fn todos<'a>(&'a self, nome: &str, v: &mut Vec<&'a Lsx>) { for f in &self.filhos { if f.nome == nome { v.push(f); } f.todos(nome, v); } }
}

pub struct Sub { pub rolagens: Vec<(i32, u32)>, pub itens: Vec<(String, u32)> }
pub struct Jogo { pub paks: Vec<Pak>, pub textos: HashMap<String, String>, pub chaves: HashMap<String, String>, pub modelos: HashMap<String, Obj>, pub stats: HashMap<String, (String, HashMap<String, String>)>, pub tesouros: HashMap<String, Vec<Sub>>, pub roupas: HashMap<String, Vec<String>> }

impl Jogo {
    pub fn abrir(data: &Path, idioma: &str) -> Result<Jogo, String> {
        let mut nomes: Vec<String> = std::fs::read_dir(data).map_err(|_| tr("Não achei a pasta Data do jogo."))?.flatten().map(|f| f.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with("Patch") && n.ends_with(".pak")).collect();
        // HotFix9 vem antes de HotFix10.
        nomes.sort_by_key(|n| n.split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse::<u32>().ok()).collect::<Vec<_>>());
        let paks: Vec<Pak> = ["Shared.pak", "Gustav.pak", "GustavX.pak", "Game.pak", "Icons.pak"].iter().map(|s| s.to_string()).chain(nomes).filter_map(|n| Pak::abrir(&data.join(n))).collect();
        if paks.len() < 5 { return Err(tr("Os arquivos do jogo não abriram.").into()); }
        let mut j = Jogo { paks, textos: HashMap::new(), chaves: HashMap::new(), modelos: HashMap::new(), stats: HashMap::new(), tesouros: HashMap::new(), roupas: HashMap::new() };
        let l = data.join("Localization");
        for id in ["English", idioma] {
            let p = [l.join(format!("{id}.pak")), l.join(id).join(format!("{id}.pak"))].into_iter().find_map(|f| Pak::abrir(&f));
            let Some(p) = p else { continue };
            if let Some(t) = p.ler(&format!("Localization/{id}/{}.loca", id.to_lowercase())).and_then(|b| loca::ler(&b)) { j.textos.extend(t.into_iter().filter(|x| !x.1.is_empty())); }
        }
        if j.textos.is_empty() { return Err(tr("Não achei os textos do jogo.").into()); }
        for p in &j.paks { for n in p.nomes().filter(|n| n.starts_with("Mods/") && n.contains("/Localization/") && n.ends_with(".lsf")) {
            let Some(l) = p.ler(n).and_then(|b| Lsf::ler(&b)) else { continue };
            for x in l.todos().filter(|x| x.nome() == "TranslatedStringKey") { if let (Some(k), Some(c)) = (x.s("UUID"), x.s("Content")) { j.chaves.insert(k, c); } }
        } }
        for m in MODULOS {
            if let Some(l) = j.arq(&format!("Public/{m}/RootTemplates/_merged.lsf")).and_then(|b| Lsf::ler(&b)) {
                for o in l.todos().filter(|x| x.nome() == "GameObjects").filter_map(|n| objeto(&n, "ParentTemplateId")) { j.modelos.insert(o.id.clone(), o); }
            }
            for f in j.nomes(|n| n.strip_prefix("Public/").and_then(|n| n.strip_prefix(m)).is_some_and(|n| n.starts_with("/Stats/Generated/Data/") && n.ends_with(".txt"))) { if let Some(b) = j.arq(&f) { j.ler_stats(&String::from_utf8_lossy(&b)); } }
            if let Some(b) = j.arq(&format!("Public/{m}/Stats/Generated/Equipment.txt")) { let mut n = String::new(); for l in String::from_utf8_lossy(&b).lines() { let q: Vec<&str> = l.split('"').collect(); if q.len() < 2 { continue; } if l.starts_with("new equipment") && !l.starts_with("new equipmentgroup") { n = q[1].into(); j.roupas.insert(n.clone(), vec![]); } else if l.starts_with("add equipment entry") && let Some(v) = j.roupas.get_mut(&n) { v.push(q[1].into()); } } }
            if let Some(b) = j.arq(&format!("Public/{m}/Stats/Generated/TreasureTable.txt")) { j.ler_tesouros(&String::from_utf8_lossy(&b)); }
        }
        Ok(j)
    }
    pub fn arq(&self, nome: &str) -> Option<Vec<u8>> { self.paks.iter().rev().find(|p| p.tamanho(nome).is_some())?.ler(nome) }
    pub fn nomes(&self, filtro: impl Fn(&str) -> bool) -> Vec<String> { let mut v: Vec<String> = self.paks.iter().flat_map(|p| p.nomes()).filter(|n| filtro(n)).map(String::from).collect(); v.sort(); v.dedup(); v }

    fn ler_stats(&mut self, t: &str) {
        let mut atual = String::new();
        for l in t.lines() {
            let q: Vec<&str> = l.split('"').collect();
            if l.starts_with("new entry") && q.len() > 1 { atual = q[1].into(); let velho = self.stats.remove(&atual); self.stats.insert(atual.clone(), (String::new(), HashMap::new()));
                // Entrada que herda de si mesma só emenda a anterior.
                if let Some(v) = velho { self.stats.insert(format!("{atual}\u{1}"), v); } }
            else if l.starts_with("using") && q.len() > 1 { if q[1] == atual { if let Some(v) = self.stats.get(&format!("{atual}\u{1}")).cloned() { self.stats.insert(atual.clone(), v); } } else if let Some(s) = self.stats.get_mut(&atual) { s.0 = q[1].into(); } }
            else if l.starts_with("data") && q.len() > 3 && let Some(s) = self.stats.get_mut(&atual) { s.1.insert(q[1].into(), q[3].into()); }
        }
    }
    fn ler_tesouros(&mut self, t: &str) {
        let (mut nome, mut junta) = (String::new(), false);
        for l in t.lines() {
            let q: Vec<&str> = l.split('"').collect();
            if l.starts_with("new treasuretable") && q.len() > 1 { nome = q[1].into(); junta = false; if !self.tesouros.contains_key(&nome) { junta = true; self.tesouros.insert(nome.clone(), vec![]); } }
            else if l.starts_with("CanMerge") { junta = true; }
            else if l.starts_with("new subtable") && q.len() > 1 {
                let v = self.tesouros.get_mut(&nome).unwrap();
                if !junta { v.clear(); junta = true; }
                v.push(Sub { rolagens: q[1].split(';').filter_map(|p| { let mut n = p.split(',').map(|x| x.trim().parse::<i32>()); Some((n.next()?.ok()?, n.next().and_then(|x| x.ok()).unwrap_or(1) as u32)) }).collect(), itens: vec![] });
            } else if l.starts_with("object category") && q.len() > 2 && let Some(s) = self.tesouros.get_mut(&nome).and_then(|v| v.last_mut()) {
                s.itens.push((q[1].into(), q[2].split(',').nth(1).and_then(|x| x.trim().parse().ok()).unwrap_or(1)));
            }
        }
    }

    /// Campo de um objeto, subindo pelos modelos de que ele herda.
    pub fn campo<'a>(&'a self, o: &'a Obj, c: &str) -> Option<&'a str> { self.sobe(o, |o| o.a.get(c).map(|s| s.as_str())) }
    pub fn sobe<'a, T>(&'a self, o: &'a Obj, f: impl Fn(&'a Obj) -> Option<T>) -> Option<T> {
        let mut o = o;
        for _ in 0..24 { if let Some(x) = f(o) { return Some(x); } o = self.modelos.get(&o.pai)?; }
        None
    }
    pub fn stat(&self, nome: &str, c: &str) -> Option<&str> {
        let mut n = nome;
        for _ in 0..24 { let s = self.stats.get(n)?; if let Some(v) = s.1.get(c) { return Some(v); } n = &s.0; }
        None
    }
    /// Texto do jogo sem as marcas de formatação.
    pub fn texto(&self, h: &str) -> Option<String> { Some(limpa(self.textos.get(h.split(';').next()?)?)).filter(|t| !t.is_empty() && !t.starts_with("%%%")) }
    pub fn chave(&self, k: &str) -> Option<String> { self.texto(self.chaves.get(k)?) }
    pub fn nome(&self, o: &Obj) -> Option<String> { self.texto(self.campo(o, "DisplayName")?) }

    /// Estoques que as regras da história dão a um personagem: guid → tabelas.
    pub fn trocas(&self) -> HashMap<String, Vec<String>> {
        let mut m: HashMap<String, Vec<String>> = HashMap::new();
        for n in self.nomes(|n| n.contains("/Story/RawFiles/Goals/") && n.ends_with(".txt")) {
            let Some(b) = self.arq(&n) else { continue };
            for l in String::from_utf8_lossy(&b).split("PROC_SetCustomTradeTreasure(").skip(1) {
                let Some((quem, resto)) = l.split_once(',') else { continue };
                let (quem, tab) = (quem.trim(), resto.split('"').nth(1).unwrap_or(""));
                let Some(id) = quem.len().checked_sub(36).and_then(|i| quem.get(i..)).filter(|x| x.matches('-').count() == 4) else { continue };
                let v = m.entry(id.into()).or_default();
                if !tab.is_empty() && !v.iter().any(|x| x == tab) { v.push(tab.into()); }
            }
        }
        m
    }
    /// A tabela inclui o ouro de um comerciante?
    pub fn comercio(&self, t: &str, fundo: u32) -> bool { fundo < 4 && (t.starts_with("Gold_Trader") || self.tesouros.get(t).into_iter().flatten().flat_map(|s| &s.itens).any(|i| i.0.strip_prefix("T_").is_some_and(|x| self.comercio(x, fundo + 1)))) }
    /// O que uma tabela pode dar: (estatística, quantidade, garantido).
    pub fn tesouro(&self, tabela: &str, certo: bool, fundo: u32, v: &mut Vec<(String, u32, bool)>) {
        if fundo > 8 { return; }
        for s in self.tesouros.get(tabela).into_iter().flatten() {
            let tudo = s.rolagens.iter().all(|r| r.0 < 0);
            let sempre = s.rolagens.iter().all(|r| r.0 != 0 || r.1 == 0);
            let validos: Vec<_> = s.itens.iter().filter(|i| i.1 > 0).collect();
            let certo = certo && sempre && (tudo || validos.len() == 1);
            let q = s.rolagens.first().map_or(1, |r| r.0.unsigned_abs());
            for (n, _) in validos {
                if let Some(i) = n.strip_prefix("I_") { v.push((i.into(), q, certo)); } else if let Some(t) = n.strip_prefix("T_") { self.tesouro(t, certo, fundo + 1, v); }
            }
        }
    }
}

pub fn limpa(t: &str) -> String {
    let (mut s, mut dentro) = (String::with_capacity(t.len()), false);
    let t = t.replace("<br>", "\n").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&");
    for c in t.chars() { match c { '<' => dentro = true, '>' if dentro => dentro = false, _ if !dentro => s.push(c), _ => {} } }
    while s.contains("\n\n") { s = s.replace("\n\n", "\n"); }
    s.trim().to_string()
}
