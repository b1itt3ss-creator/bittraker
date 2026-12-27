#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Bittraker: conquistas de vários jogos. Cada pasta em `jogos/` é um jogo (ver docs/DESENVOLVIMENTO.md).
mod abrir;
mod atualizador;
mod bordas;
mod leitores;
mod modulos;
mod mundo;
mod steam;
mod tracker;

use idioma::{tf, tr};
use abrir::{Pedido, Status};
use modulos::Modulo;
use mundo::{Canal, Mundo, Quadro, Vivo};
use serde_json::{json, Map, Value};
use std::cell::RefCell;
use std::sync::{Arc, atomic::{AtomicBool, Ordering::Relaxed}};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{fs, ptr, thread};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::{dpi::LogicalSize, platform::windows::{IconExtWindows, WindowBuilderExtWindows}, window::{Icon, ResizeDirection, Theme, WindowBuilder}};
use tracker::Tracker;
use wry::{WebContext, WebViewBuilder, WebViewBuilderExtWindows};

/// Os mesmos nomes de MODOS e LAYOUTS em visual.js.
const MODOS: [&str; 3] = ["escuro", "claro", "auto"];
const LAYOUTS: [&str; 4] = ["palco", "moldura", "mural", "lateral"];
/// As mesmas chaves de CAMPOS em cores.js: cores em #rrggbb e números com o máximo de cada um.
const CORES: [&str; 7] = ["destaque", "fundo", "cartao", "botao", "vidro", "texto", "suave"];
const NUMEROS: [(&str, u64); 2] = [("opacidade", 100), ("desfoque", 60)];
/// Só passa o que o painel de cores sabe escrever.
fn cores(v: &Value) -> Value {
    let cor = |k: &&str| v[*k].as_str().filter(|c| c.len() == 7 && c.starts_with('#') && c[1..].bytes().all(|b| b.is_ascii_hexdigit())).map(|c| (k.to_string(), json!(c)));
    CORES.iter().filter_map(cor).chain(NUMEROS.iter().filter_map(|(k, max)| v[*k].as_u64().map(|n| (k.to_string(), json!(n.min(*max)))))).collect::<serde_json::Map<_, _>>().into()
}
/// Aparência da janela. `claro` é o modo já resolvido: no automático, quem sabe a cor do Windows é a página.
#[derive(Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Visual { modo: String, layout: String, claro: bool, /** O que foi personalizado em cada modo. */ cores: Value, paletas: Vec<Value>, /** As cores valem também no overlay. */ no_jogo: bool }
impl Visual {
    fn de(v: &Value) -> Visual {
        let um = |c: &str, l: &[&str]| v[c].as_str().filter(|x| l.contains(x)).unwrap_or(l[0]).to_string();
        let modo = um("modo", &MODOS);
        let paletas = v["paletas"].as_array().into_iter().flatten().filter_map(|p| {
            let nome: String = p["nome"].as_str()?.trim().chars().take(24).collect();
            (!nome.is_empty()).then(|| json!({ "nome": nome, "modo": if p["modo"] == "claro" { "claro" } else { "escuro" }, "cores": cores(&p["cores"]) }))
        }).take(24).collect();
        Visual { claro: modo == "claro" || modo == "auto" && v["claro"] == true, layout: um("layout", &LAYOUTS), modo,
            cores: json!({ "escuro": cores(&v["cores"]["escuro"]), "claro": cores(&v["cores"]["claro"]) }), paletas, no_jogo: v["noJogo"] != false }
    }
    fn escolhidas(&self) -> &Value { &self.cores[if self.claro { "claro" } else { "escuro" }] }
    fn fundo(&self) -> (u8, u8, u8, u8) {
        let n = self.escolhidas()["fundo"].as_str().and_then(|c| u32::from_str_radix(&c[1..], 16).ok()).unwrap_or(if self.claro { 0xf7f3ec } else { 0x070708 });
        ((n >> 16) as u8, (n >> 8) as u8, n as u8, 255)
    }
    /// Modo e cores para o overlay do jogo.
    fn para_jogo(&self) -> (bool, Value) { (self.claro, if self.no_jogo { self.escolhidas().clone() } else { json!({}) }) }
    fn moldura(&self) -> Option<Theme> { Some(if self.claro { Theme::Light } else { Theme::Dark }) }
}

enum Msg { Tick, Ipc(String), Jogo(Status), Mundo(String, Result<(), String>), /** O desenho do mapa: quanto já foi e a área, ou como terminou. */ Mapa(String, Result<(f64, String), Result<(), String>>), /** Um jogo terminou de ser instalado. */ Modulo(String, Result<(), String>), /** Andamento da versão nova: estado, versão e texto. */ Atualiza(&'static str, String, String), /** A última versão de cada jogo no GitHub. */ Jogos(BTreeMap<String, Modulo>) }

struct App { root: PathBuf, base: PathBuf, /** "auto", "pt" ou "en". */ idioma: String, visual: Visual, /** Os jogos na ordem em que a pessoa os deixou; os que faltam vêm depois, na do catálogo. */ ordem: Vec<String>, conta: u32, jogos: Vec<Tracker>, avisos: Vec<String>, rodando: Option<Status>, /** O que estava desligado quando o jogo abriu. */ sem_ao_abrir: Vec<String>,
    mundos: BTreeMap<String, Mundo>, preparo: BTreeMap<String, (&'static str, String)>, /** Jogos em que o mapa é desenhado a pedido: estado, quanto já foi e a área ou o erro. */ mapas: BTreeMap<String, (&'static str, f64, String)>, /** Pede para a compilação do mapa de um jogo parar. */ para_mapa: BTreeMap<String, Arc<AtomicBool>>, quadro: Option<Quadro>, canal: Option<Canal>, vivo: Option<Vivo>,
    /** O que está guardado dos jogos que não estão instalados aqui. */ fora: Map<String, Value>, /** Instalação em andamento ou que falhou. */ modulos: BTreeMap<String, (&'static str, String)>, /** Versão nova do programa: estado, número e texto. */ atualiza: (&'static str, String, String), /** A última versão de cada jogo no GitHub. */ novos: BTreeMap<String, Modulo>, /** Para as tarefas em segundo plano avisarem a janela. */ ponte: Option<EventLoopProxy<Msg>>, /** O estado.json como está no disco. */ gravado: RefCell<String> }

/// As marcações guardadas e, se o arquivo estava estragado, o aviso. Faltar luz na hora de gravar não pode virar "nada marcado": vale a cópia da última vez que abriu bem.
fn le_estado(base: &Path) -> Result<(Value, Option<String>), String> {
    let (f, copia) = (base.join("estado.json"), base.join("estado.bak"));
    let b = match fs::read(&f) { Ok(b) => b, Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((json!({}), None)), Err(e) => return Err(tf!("Não consegui ler o estado.json: {}", e)) };
    let bom = |b: &[u8]| serde_json::from_slice::<Value>(b).ok().filter(|v| v.is_object());
    if let Some(v) = bom(&b) { let _ = fs::copy(&f, &copia); return Ok((v, None)); }
    let ruim = base.join("estado-com-defeito.json");
    fs::rename(&f, &ruim).map_err(|e| tf!("Não consegui ler o estado.json: {}", e))?;
    Ok(match fs::read(&copia).ok().and_then(|b| bom(&b)) {
        Some(v) => (v, Some(tf!("O arquivo das suas marcações estava com defeito. Voltou a cópia da última abertura, e o arquivo com defeito ficou em {}.", ruim.display()))),
        None => (json!({}), Some(tf!("O arquivo das suas marcações estava com defeito e não havia uma cópia. Ele ficou guardado em {}.", ruim.display()))),
    })
}
#[cfg(test)]
#[test]
fn estado_com_defeito() {
    let d = std::env::temp_dir().join(format!("bittraker-estado-{}", std::process::id()));
    let _ = fs::remove_dir_all(&d); fs::create_dir_all(&d).unwrap();
    let poe = |t: &str| fs::write(d.join("estado.json"), t).unwrap();
    assert_eq!(le_estado(&d).unwrap(), (json!({}), None));
    poe("\0\0\0"); let (v, a) = le_estado(&d).unwrap(); assert!(v == json!({}) && a.is_some() && !d.join("estado.json").exists());
    poe(r#"{"conta":7}"#); assert_eq!(le_estado(&d).unwrap(), (json!({ "conta": 7 }), None));
    poe(r#"{"conta":"#); let (v, a) = le_estado(&d).unwrap(); assert!(v["conta"] == 7 && a.is_some());
    assert_eq!(fs::read_to_string(d.join("estado-com-defeito.json")).unwrap(), r#"{"conta":"#);
    fs::remove_dir_all(&d).unwrap();
}

fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    b.chunks(3).flat_map(|c| {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        (0..4).map(move |i| if i > c.len() { '=' } else { T[(n >> (18 - 6 * i) & 63) as usize] as char })
    }).collect()
}

fn de_base64(t: &str) -> Vec<u8> {
    let v = |c: u8| match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, _ => 63 } as u32;
    t.trim_end_matches('=').as_bytes().chunks(4).flat_map(|c| { let n = c.iter().fold(0, |a, x| a << 6 | v(*x)) << (6 * (4 - c.len())); (0..c.len() - 1).map(move |i| (n >> (16 - 8 * i)) as u8) }).collect()
}

/// No automático, o Bittraker segue o Windows: português se ele estiver em português, inglês em qualquer outro caso.
fn em_ingles(escolha: &str, windows: u16) -> bool {
    const PORTUGUES: u16 = 0x16;
    match escolha { "pt" => false, "en" => true, _ => windows & 0x3ff != PORTUGUES }
}
#[cfg(test)]
#[test]
fn escolhe_o_idioma() {
    let (brasil, portugal, eua, desconhecido) = (0x0416, 0x0816, 0x0409, 0);
    assert!(!em_ingles("auto", brasil) && !em_ingles("auto", portugal) && em_ingles("auto", eua) && em_ingles("auto", desconhecido));
    assert!(em_ingles("en", brasil) && !em_ingles("pt", eua));
}

impl App {
    fn new() -> Result<Self, String> {
        let root = steam::root()?;
        let base = std::env::current_exe().map_err(|e| e.to_string())?.parent().unwrap().to_path_buf();
        let (mut saved, aviso) = le_estado(&base)?;
        // Até a 0.1.2 havia uma chave só para o overlay de todos os jogos.
        if saved["overlay"] == false { for m in modulos::catalogo() { saved["jogos"][m["id"].as_str().unwrap()]["sem"] = json!(["mapa", "passos"]); } }
        let conta = match steam::active_user() { 0 => saved["conta"].as_u64().unwrap_or(0) as u32, c => c };
        let idioma = saved["idioma"].as_str().filter(|i| ["pt", "en"].contains(i)).unwrap_or("auto").to_string();
        idioma::usa(em_ingles(&idioma, unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() }));
        let mut app = App { root, base, idioma, visual: Visual::de(&saved["visual"]), ordem: serde_json::from_value(saved["ordem"].clone()).unwrap_or_default(), conta, jogos: vec![], avisos: aviso.into_iter().collect(), rodando: None, sem_ao_abrir: vec![], mundos: BTreeMap::new(), mapas: BTreeMap::new(), para_mapa: BTreeMap::new(), preparo: BTreeMap::new(), quadro: None, canal: None, vivo: None, modulos: BTreeMap::new(), atualiza: Default::default(), novos: BTreeMap::new(), ponte: None, gravado: RefCell::default(),
            fora: saved["jogos"].as_object().into_iter().flatten().filter(|(k, _)| modulos::catalogo().iter().any(|m| m["id"] == **k)).map(|(k, v)| (k.clone(), v.clone())).collect() };
        fs::create_dir_all(app.base.join("dados")).map_err(|e| tf!("Sem permissão para gravar na pasta do Bittraker: {}", e))?;
        for m in modulos::catalogo() { app.load(m["id"].as_str().unwrap()); }
        app.ordena();
        app.save();
        Ok(app)
    }

    fn load(&mut self, id: &str) {
        if !modulos::instalado(&self.base, id) { return; }
        let state = self.fora.get(id).cloned().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
        let t = fs::read_to_string(modulos::pasta(&self.base, id).join("jogo.json")).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string())).map(|d| self.traduz(id, d))
            .and_then(|d| Tracker::new(id.into(), d, state, &self.root, self.conta, &self.base.join("dados")));
        match t { Ok(mut t) => { t.usa_visual(self.visual.para_jogo()); self.jogos.push(t); self.fora.remove(id); } Err(e) => { self.modulos.insert(id.into(), ("erro", tf!("Não abriu: {}", e))); } }
    }
    /// Rota, dicas e coleções no idioma em uso. `en.json`, ao lado do `jogo.json`, tem o inglês de cada texto.
    fn traduz(&self, id: &str, mut d: Value) -> Value {
        fn troca(v: &mut Value, t: &Map<String, Value>) {
            match v {
                Value::String(s) => if let Some(Value::String(n)) = t.get(s.as_str()) { *s = n.clone() },
                Value::Array(a) => a.iter_mut().for_each(|x| troca(x, t)),
                // "id" e os outros campos de código não são texto.
                Value::Object(o) => for (k, x) in o { if !["id", "sinal", "ou", "ach", "exe", "leitor", "nivel", "chave_mapa", "fonte", "originais", "bloqueia"].contains(&k.as_str()) { troca(x, t) } },
                _ => {}
            }
        }
        if idioma::ingles() && let Some(t) = fs::read(modulos::pasta(&self.base, id).join("en.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()) { troca(&mut d, &t); }
        d
    }
    /// Tira da memória um jogo que vai ser trocado ou apagado, sem perder as marcações.
    fn descarrega(&mut self, id: &str) {
        if let Some(i) = self.jogos.iter().position(|t| t.id == id) { let t = self.jogos.remove(i); self.fora.insert(t.id, json!(t.state)); }
        self.mundos.remove(id); self.preparo.remove(id); self.mapas.remove(id);
    }
    /// Instala ou atualiza um jogo do catálogo, em segundo plano.
    fn instalar(&mut self, id: &str) {
        let (Some(m), Some(p)) = (modulos::catalogo().into_iter().find(|m| m["id"] == *id), self.ponte.clone()) else { return };
        if self.ocupado(id) { return; }
        self.modulos.insert(id.into(), ("instalando", String::new()));
        let (id, base, quer) = (id.to_string(), self.base.clone(), self.quer(id));
        thread::spawn(move || { let r = modulos::instalar(&base, &id, &m["appid"], quer); let _ = p.send_event(Msg::Modulo(id, r)); });
    }
    /// A versão que um jogo deveria ter: a que saiu com este programa ou a do GitHub, se for mais nova e servir aqui.
    fn quer(&self, id: &str) -> [u32; 3] {
        Modulo::daqui(id).into_iter().chain(self.novos.get(id).copied().filter(|m| m.serve())).map(|m| m.versao).max().unwrap_or_default()
    }
    fn velho(&self, id: &str) -> bool { modulos::instalado(&self.base, id) && Modulo::aqui(&self.base, id).is_none_or(|m| m.versao < self.quer(id)) }
    /// Atualiza os jogos instalados que ficaram para trás. Devolve se algum ficou esperando, por estar aberto ou com o mapa sendo lido.
    fn acompanhar(&mut self) -> bool {
        let velhos: Vec<String> = modulos::catalogo().iter().filter_map(|m| m["id"].as_str().map(String::from)).filter(|id| self.velho(id) && self.modulos.get(id).is_none_or(|m| m.0 != "erro")).collect();
        for id in &velhos { self.instalar(id); }
        velhos.iter().any(|id| self.modulos.get(id).is_none_or(|m| m.0 != "instalando"))
    }
    /// Pergunta ao GitHub as versões dos jogos, em segundo plano. Sem resposta, fica para a próxima.
    fn procurar_jogos(&self) {
        let Some(p) = self.ponte.clone() else { return };
        thread::spawn(move || if let Some(m) = modulos::indice() { let _ = p.send_event(Msg::Jogos(m)); });
    }
    fn instalou(&mut self, id: &str, r: Result<(), String>) {
        match r {
            Ok(()) => {
                self.modulos.remove(id); self.descarrega(id); self.load(id);
                self.ordena();
                self.save();
            }
            Err(e) => { self.modulos.insert(id.into(), ("erro", e)); }
        }
        self.preparar_mundos(Some(id));
    }
    /// Jogo aberto, sendo instalado ou com o mapa sendo lido: não dá para trocar nem apagar.
    fn ocupado(&self, id: &str) -> bool {
        self.modulos.get(id).is_some_and(|m| m.0 == "instalando") || self.preparo.get(id).is_some_and(|p| p.0 == "preparando") || self.mapas.get(id).is_some_and(|p| p.0 == "compilando") || self.playing() && self.rodando.as_ref().is_some_and(|s| s.jogo == id)
    }
    /// A biblioteca: tudo que tem suporte e como cada um está aqui.
    fn biblioteca(&self) -> Value {
        let steam = steam::installed(&self.root);
        modulos::catalogo().into_iter().map(|mut m| {
            let id = m["id"].as_str().unwrap().to_string();
            let aqui = self.jogos.iter().any(|t| t.id == id);
            let (estado, texto) = self.modulos.get(&id).cloned().unwrap_or_default();
            m["aqui"] = aqui.into(); m["velho"] = self.velho(&id).into(); m["versao"] = Modulo::aqui(&self.base, &id).map(|m| m.numero()).into();
            m["naSteam"] = steam.iter().any(|i| m["appid"] == i.appid).into();
            m["estado"] = estado.into(); m["texto"] = texto.into(); m["ocupado"] = self.ocupado(&id).into();
            m
        }).collect()
    }

    fn ordena(&mut self) {
        let (c, o) = (modulos::catalogo(), &self.ordem);
        self.jogos.sort_by_key(|t| (o.iter().position(|i| *i == t.id).unwrap_or(usize::MAX), c.iter().position(|m| m["id"] == *t.id)));
    }
    fn save(&self) {
        self.poe_bordas();
        let jogos: Map<String, Value> = self.jogos.iter().map(|t| (t.id.clone(), json!(t.state))).chain(self.fora.clone()).collect();
        let t = serde_json::to_string_pretty(&json!({ "idioma": self.idioma, "visual": self.visual, "ordem": self.ordem, "conta": self.conta, "jogos": jogos })).unwrap();
        if *self.gravado.borrow() != t && tracker::write_firme(&self.base.join("estado.json"), &t) { self.gravado.replace(t); }
    }
    /// A Steam pode ter sido aberta, ou trocado de conta, com o Bittraker já aberto.
    fn confere_conta(&mut self) {
        let c = steam::active_user();
        if c != 0 && c != self.conta { self.conta = c; for t in &mut self.jogos { t.usa_conta(c); } self.save(); }
    }
    /// A janela sem bordas que fica por conta do Bittraker: só a do Dark Souls II.
    fn poe_bordas(&self) { bordas::liga(self.jogos.iter().any(|t| t.id == "darksouls2" && !t.state.sem.iter().any(|s| s == "bordas"))); }
    /// Mods deixados na pasta de um jogo que lista os `originais`: abertos pela Steam, eles carregariam no modo online.
    fn estranhos(&self) -> Vec<String> {
        let l = steam::installed(&self.root);
        self.jogos.iter().filter_map(|t| {
            let (a, i) = (&t.data["abrir"], l.iter().find(|i| i.appid == t.appid)?);
            let n = abrir::estranhos(i.dir.join(a["exe"].as_str()?.replace('/', "\\")).parent()?, a["originais"].as_array()?);
            (!n.is_empty()).then(|| tf!("Há arquivos que não são do jogo na pasta do {}: {}. Tire antes de abrir pela Steam: online eles podem dar ban.", t.data["nome"].as_str().unwrap_or(&t.id), n.join(", ")))
        }).collect()
    }
    fn payload(&self) -> Value {
        json!({ "jogos": self.jogos.iter().map(|t| &t.view).collect::<Vec<_>>(), "sem": self.jogos.iter().map(|t| (t.id.clone(), json!(t.state.sem))).collect::<Map<_, _>>(), "semAoAbrir": self.sem_ao_abrir, "visual": self.visual, "avisos": self.avisos.iter().cloned().chain(self.estranhos()).collect::<Vec<_>>(), "rodando": self.rodando, "versao": modulos::VERSAO, "idioma": self.idioma, "repo": modulos::REPO, "atualiza": { "estado": self.atualiza.0, "versao": self.atualiza.1, "texto": self.atualiza.2 }, "biblioteca": self.biblioteca(),
            "mundos": self.preparo.iter().map(|(k, (e, t))| (k.clone(), json!({ "estado": e, "texto": t, "notas": self.notas(k), "mapa": self.mapas.get(k).map(|(e, q, t)| json!({ "estado": e, "foi": q, "texto": t, "nitidez": mundo::nitidez(&self.base.join("dados").join(k)) })) }))).collect::<Map<_, _>>() })
    }
    /// Pontos que a própria pessoa marcou no mapa.
    fn notas(&self, jogo: &str) -> Option<Value> { serde_json::from_slice(&fs::read(self.base.join(format!("dados/{jogo}-notas.json"))).ok()?).ok() }
    /// O que foi marcado à mão no mapa de dentro do jogo: o overlay deixa um arquivo por marcação.
    fn marcados_no_jogo(&mut self) -> bool {
        let mut mudou = false;
        for a in fs::read_dir(self.base.join("dados")).into_iter().flatten().flatten() {
            let nome = a.file_name().to_string_lossy().into_owned();
            let Some(t) = self.jogos.iter_mut().find(|t| nome.ends_with(".marca") && nome.starts_with(&format!("{}-", t.id))) else { continue };
            let v: Value = fs::read(a.path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
            if let Some(k) = v["chave"].as_str() { t.mark(k, v["feito"] == true); mudou = true; }
            let _ = fs::remove_file(a.path());
        }
        mudou
    }
    fn image(&self, appid: u32, names: &[&str]) -> Value {
        steam::art(&self.root, appid, names).and_then(|f| Some((f.extension()? == "png", fs::read(&f).ok()?)))
            .map_or(Value::Null, |(png, b)| format!("data:image/{};base64,{}", if png { "png" } else { "jpeg" }, base64(&b)).into())
    }
    fn covers(&self) -> Value {
        self.jogos.iter().map(|t| (t.id.clone(), self.image(t.appid, steam::CAPA))).collect::<Map<_, _>>().into()
    }
    /// Capas e tamanho em disco, pedidos quando a biblioteca abre.
    fn capas_da_biblioteca(&self) -> Value {
        modulos::catalogo().iter().map(|m| { let id = m["id"].as_str().unwrap();
            (id.to_string(), json!({ "capa": self.image(m["appid"].as_u64().unwrap() as u32, steam::RETRATO), "bytes": modulos::tamanho(&modulos::pasta(&self.base, id)) + modulos::tamanho(&self.base.join("dados").join(id)) })) }).collect::<Map<_, _>>().into()
    }
    /// De onde saem os dados do mapa: a pasta do jogo, o extrator, a pasta dos dados e o número deles.
    fn fontes(&self, id: &str, appid: u32, exe: &str) -> Option<(PathBuf, PathBuf, PathBuf, u64)> {
        let i = steam::installed(&self.root).into_iter().find(|i| i.appid == appid)?;
        // O Elden Ring guarda os dados ao lado do executável; o Baldur's Gate 3 e o Cyberpunk 2077, na raiz; o Abiotic Factor, na pasta do projeto.
        let jogo = if id == "baldursgate3" || id == "cyberpunk2077" { i.dir.clone() } else if id == "abioticfactor" { i.dir.join("AbioticFactor") } else { i.dir.join(exe).parent().unwrap_or(Path::new("")).to_path_buf() };
        Some((jogo, modulos::pasta(&self.base, id).join("extrator.exe"), self.base.join("dados").join(id), Modulo::aqui(&self.base, id).or(Modulo::daqui(id)).map_or(0, |m| m.dados)))
    }
    /// Desenha o mapa de um jogo que não tem um, porque a pessoa pediu.
    fn compilar(&mut self, id: &str, nitidez: u8) {
        let (Some(ponte), Some(t)) = (self.ponte.clone(), self.jogos.iter().find(|t| t.id == id)) else { return };
        // O overlay lê os desenhos enquanto o jogo está aberto: só o primeiro pode chegar no meio.
        if self.playing() && self.rodando.as_ref().is_some_and(|s| s.jogo == id) && mundo::nitidez(&self.base.join("dados").join(id)) > 0 { return; }
        if t.data["compila"] != true || self.mapas.get(id).is_some_and(|m| m.0 == "compilando") || self.preparo.get(id).is_none_or(|p| p.0 != "pronto") { return; }
        let Some((jogo, extrator, dir, formato)) = self.fontes(id, t.appid, &t.data["abrir"]["exe"].as_str().unwrap_or("").replace('/', "\\")) else { return };
        self.mapas.insert(id.into(), ("compilando", 0., String::new()));
        let para = Arc::new(AtomicBool::new(false));
        self.para_mapa.insert(id.into(), para.clone());
        let (id, idioma) = (id.to_string(), mundo::idioma(id));
        thread::spawn(move || {
            let r = mundo::compilar(&extrator, &jogo, idioma, formato, &dir, nitidez, &para, |q, n| { let _ = ponte.send_event(Msg::Mapa(id.clone(), Ok((q, n.into())))); });
            let _ = ponte.send_event(Msg::Mapa(id, Err(r)));
        });
    }
    /// Jogos com `"mundo": true`: abre os dados do mapa ou manda preparar, em segundo plano, se o jogo mudou ou é a primeira vez. `so` limita a um jogo.
    fn preparar_mundos(&mut self, so: Option<&str>) {
        let Some(ponte) = self.ponte.clone() else { return };
        let alvos: Vec<_> = self.jogos.iter().filter(|t| t.data["mundo"] == true && so.is_none_or(|s| s == t.id) && !self.ocupado(&t.id)).map(|t| (t.id.clone(), t.appid, t.data["abrir"]["exe"].as_str().unwrap_or("").replace('/', "\\"), t.data["compila"] == true)).collect();
        for (id, appid, exe, compila) in alvos {
            let Some((jogo, extrator, dir, formato)) = self.fontes(&id, appid, &exe) else { self.preparo.insert(id, ("erro", tr("O jogo não está instalado.").into())); continue };
            let idioma = mundo::idioma(&id);
            mundo::limpar(&dir);
            if compila {
                // O erro da última tentativa fica na tela, mesmo que o desenho antigo continue valendo.
                let erro = self.mapas.remove(&id).filter(|m| m.0 == "erro").map(|m| m.2);
                self.mapas.insert(id.clone(), (if mundo::mapa_pronto(&dir, &jogo, formato) { "pronto" } else if erro.is_some() { "erro" } else { "falta" }, 0., erro.unwrap_or_default()));
            }
            if mundo::pronto(&dir, &jogo, idioma, formato) { self.abrir_mundo(&id); continue; }
            self.preparo.insert(id.clone(), ("preparando", if compila { tr("Lendo os itens e as fogueiras do jogo instalado. Leva alguns segundos.") } else { tr("Lendo o mapa e os itens do jogo instalado. Leva um ou dois minutos e só acontece quando o jogo atualiza.") }.into()));
            let p = ponte.clone();
            thread::spawn(move || { let r = mundo::preparar(&extrator, &jogo, idioma, formato, &dir, !compila); let _ = p.send_event(Msg::Mundo(id, r)); });
        }
    }
    fn abrir_mundo(&mut self, id: &str) {
        match Mundo::abrir(&self.base.join("dados").join(id)) {
            Some(m) => { self.mundos.insert(id.into(), m); self.preparo.insert(id.into(), ("pronto", String::new())); }
            None => { self.preparo.insert(id.into(), ("erro", tr("Os dados do mapa não abriram.").into())); }
        }
    }
    /// O que mudou no mapa desde a última vez, como scripts para a janela. `tudo` reenvia mesmo sem mudança.
    fn progresso(&mut self, tudo: bool) -> Vec<String> {
        let mut js = vec![];
        for (id, m) in &mut self.mundos {
            let Some((c, manual)) = self.jogos.iter().find(|t| t.id == *id).and_then(|t| t.atual()) else { continue };
            let vivo = self.vivo.as_ref().filter(|v| v.nome == c.nome);
            let p = m.progresso(c, vivo, &manual).to_string();
            if tudo || p != m.ultimo { js.push(format!("progresso({}, {p})", json!(id))); m.ultimo = p; }
            if vivo.is_none() && let Some(o) = &c.onde { js.push(format!("onde({}, {o}, false)", json!(id))); }
        }
        js
    }
    /// Acompanha o jogo aberto. Devolve a posição de agora e se algo do progresso mudou; as flags só são lidas quando `flags` ou se o inventário mudou.
    fn ao_vivo(&mut self, flags: bool) -> (Option<String>, bool) {
        let id = self.rodando.as_ref().filter(|s| s.estado == "aberto").map(|s| s.jogo.clone()).filter(|id| self.mundos.contains_key(id));
        let Some(id) = id else { self.canal = None; self.vivo = None; let mut m = false; for t in &mut self.jogos { m |= t.ao_vivo(None); } return (None, m) };
        if self.canal.is_none() { if !flags { return (None, false); } self.canal = Canal::abrir(); }
        let Some(v) = self.canal.as_ref().and_then(|c| c.ler(flags, leitores::Jogo::de(&id))) else { if flags { self.vivo = None; } return (None, false) };
        if !flags && self.vivo.as_ref().is_some_and(|a| a.itens != v.itens) { return self.ao_vivo(true); }
        let mut mudou = false;
        let js = format!("onde({}, {}, true)", json!(id), json!([v.mapa, v.pos]));
        if flags {
            // Entrou no jogo com outro personagem: o tracker passa a mostrar esse.
            if self.vivo.as_ref().is_none_or(|a| a.nome != v.nome) && let Some(t) = self.jogos.iter_mut().find(|t| t.id == id) { t.select_nome(&v.nome); }
            mudou = self.jogos.iter_mut().find(|t| t.id == id).is_some_and(|t| t.ao_vivo(Some(&v)));
            self.vivo = Some(v);
        }
        (Some(js), mudou)
    }
    /// Nos jogos de sinais, o progresso que o overlay lê do jogo aberto. Devolve se algo mudou.
    fn sinais(&mut self) -> bool {
        let id = self.rodando.as_ref().filter(|s| s.estado == "aberto").map(|s| s.jogo.clone()).filter(|id| leitores::vivo(id).is_some());
        if id.is_none() { self.quadro = None; } else if self.quadro.is_none() { self.quadro = Quadro::abrir(); }
        let lido = self.quadro.as_ref().map(|q| q.ler());
        // O overlay estava escrevendo: fica o de antes até a próxima volta.
        if lido == Some(None) { return false; }
        let mut b = lido.flatten();
        let mut mudou = false;
        for t in &mut self.jogos { let b = if Some(&t.id) == id.as_ref() { b.take() } else { None }; mudou |= t.sinais(b); }
        mudou
    }
    /// Procura e baixa a versão nova em segundo plano. A troca fica para a próxima abertura, ou para quando a pessoa pedir.
    fn procurar_versao(&mut self) {
        self.procurar_jogos();
        let Some(ponte) = self.ponte.clone().filter(|_| !matches!(self.atualiza.0, "procurando" | "baixando" | "pronta")) else { return };
        self.atualiza = ("procurando", String::new(), String::new());
        let base = self.base.clone();
        thread::spawn(move || {
            let manda = |e, v: &str, t: String| { let _ = ponte.send_event(Msg::Atualiza(e, v.into(), t)); };
            match atualizador::procurar() {
                Err(e) => manda("erro", "", e),
                Ok(None) => manda("em-dia", "", String::new()),
                Ok(Some(v)) => { manda("baixando", &v, String::new()); match atualizador::baixar(&base, &v) { Ok(()) => manda("pronta", &v, String::new()), Err(e) => manda("erro", &v, e) } }
            }
        });
    }
    /// O que é preciso para abrir este jogo.
    fn pedido(&self, i: usize) -> Pedido {
        let t = &self.jogos[i];
        let a = &t.data["abrir"];
        let dir = steam::installed(&self.root).into_iter().find(|i| i.appid == t.appid).map(|i| i.dir).unwrap_or_default();
        Pedido {
            id: t.id.clone(), appid: t.appid, exe: dir.join(a["exe"].as_str().unwrap_or("").replace('/', "\\")),
            bloqueia: a["bloqueia"].as_array().into_iter().flatten().filter_map(|b| b.as_str().map(String::from)).collect(),
            offline: a["offline"] == true, overlay: Some(self.base.join("overlay.dll")).filter(|f| (t.desenha() || a["offline"] == true) && f.exists()),
            api: a["overlay"].as_str().unwrap_or("dx12").into(), aberto: a["aberto"].as_str().unwrap_or(tr("Aberto")).into(), /* A dica fala de tudo: com algo desligado, ela sobraria. */ dica: a["dica"].as_str().filter(|_| t.state.sem.is_empty()).unwrap_or("").into(), dados_overlay: t.overlay_file().into(), root: self.root.clone(),
        }
    }
    /// O programa foi reaberto no meio de uma partida: volta a acompanhar o jogo.
    fn retomar(&mut self) {
        let Some(ponte) = self.ponte.clone() else { return };
        let achado = (0..self.jogos.len()).filter(|&i| self.jogos[i].data["abrir"]["modo"] == "direto").find_map(|i| { let p = self.pedido(i); abrir::ja_aberto(&p).map(|pid| (i, p, pid)) });
        let Some((i, p, pid)) = achado else { return };
        self.sem_ao_abrir = self.jogos[i].state.sem.clone();
        // Direto, e não por mensagem: antes de a janela existir, ela se perderia.
        self.rodando = Some(Status { jogo: p.id.clone(), estado: "aberto", texto: p.aberto.clone() });
        thread::spawn(move || abrir::retomar(p, pid, |s| { let _ = ponte.send_event(Msg::Jogo(s)); }));
    }
    fn playing(&self) -> bool { self.rodando.as_ref().is_some_and(|s| matches!(s.estado, "abrindo" | "aberto")) }

    /// Executa um pedido da janela. Devolve scripts extras para rodar nela.
    fn command(&mut self, m: &Value, send: impl Fn(Status) + Send + 'static) -> Option<String> {
        let s = |k: &str| m[k].as_str().unwrap_or("").to_string();
        let jogo = s("jogo");
        let pos = self.jogos.iter().position(|t| t.id == jogo);
        match (m["c"].as_str()?, pos) {
            ("pronto", _) => return Some(format!("capas({})", self.covers())),
            // Pontos e pinos prontos para o overlay desenhar no mapa do próprio jogo.
            ("nomapa", Some(_)) => {
                let d = self.base.join("dados").join(&jogo);
                if fs::write(d.join("no-mapa.png"), de_base64(m["pinos"].as_str().unwrap_or(""))).is_ok() { tracker::write(&d.join("no-mapa.json"), m["dados"].to_string()); }
                return None;
            }
            // Onde fica cada passo, para o overlay marcar no mapa do próprio jogo.
            ("passos", Some(_)) => { tracker::write(&self.base.join("dados").join(&jogo).join("passos.json"), m["dados"].to_string()); return None; }
            ("notas", Some(_)) if m["notas"].is_array() => tracker::write(&self.base.join(format!("dados/{jogo}-notas.json")), m["notas"].to_string()),
            ("mundo", _) => return Some(self.progresso(true).join(";")),
            ("marcar", Some(i)) => self.jogos[i].mark(&s("chave"), m["feito"] == true),
            ("personagem", Some(i)) => self.jogos[i].select(&s("chave")),
            ("arte", Some(i)) => {
                let id = self.jogos[i].appid;
                return Some(format!("arte({}, {}, {})", json!(jogo), self.image(id, steam::FUNDO), self.image(id, steam::LOGO)));
            }
            ("recurso", Some(i)) if ["mapa", "passos", "bordas"].contains(&s("qual").as_str()) => self.jogos[i].recurso(&s("qual"), m["ligado"] == true),
            ("visual", _) => { self.visual = Visual::de(m); for t in &mut self.jogos { t.usa_visual(self.visual.para_jogo()); } }
            ("ordem", _) => { self.ordem = serde_json::from_value(m["ordem"].clone()).unwrap_or_default(); self.ordena(); }
            ("abrir", _) if s("url").starts_with("https://") => { abrir::shell(&s("url")); return None }
            ("procurar", _) => self.procurar_versao(),
            ("biblioteca", _) => return Some(format!("capasDaBiblioteca({})", self.capas_da_biblioteca())),
            ("instalar", _) => self.instalar(&jogo),
            ("compilar", Some(_)) => self.compilar(&jogo, m["nitidez"].as_u64().unwrap_or(1).clamp(1, 4) as u8),
            ("apaga-mapa", Some(_)) if !self.ocupado(&jogo) && self.mapas.contains_key(&jogo) => {
                let r = mundo::apagar_mapa(&self.base.join("dados").join(&jogo));
                self.mapas.insert(jogo.clone(), match r { Ok(()) => ("falta", 0., String::new()), Err(e) => ("erro", 0., e) });
                self.preparar_mundos(Some(&jogo));
            }
            ("para-mapa", _) => { if let Some(p) = self.para_mapa.get(&jogo) { p.store(true, Relaxed); } return None }
            ("remover", Some(_)) if !self.ocupado(&jogo) => {
                self.descarrega(&jogo);
                if let Err(e) = modulos::remover(&self.base, &jogo) { self.modulos.insert(jogo.clone(), ("erro", e)); self.load(&jogo); }
            }
            ("jogar", Some(i)) if !self.playing() => {
                let t = &self.jogos[i];
                let a = &t.data["abrir"];
                if a["modo"] != "direto" { abrir::shell(&format!("steam://rungameid/{}", t.appid)); return None; }
                let p = self.pedido(i);
                self.sem_ao_abrir = t.state.sem.clone();
                self.rodando = Some(Status { jogo, estado: "abrindo", texto: tr("Preparando").into() });
                thread::spawn(move || abrir::jogar(p, send));
            }
            _ => return None,
        }
        self.save();
        None
    }
}

fn fatal(e: &str) -> ! {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};
    unsafe { MessageBoxW(ptr::null_mut(), abrir::wide(e).as_ptr(), abrir::wide("Bittraker").as_ptr(), MB_ICONERROR); }
    std::process::exit(1)
}

/// Uma janela por vez. Se há uma versão nova baixada, troca e deixa o programa novo abrir.
fn sozinho() {
    let base = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).unwrap_or_default();
    atualizador::esperar();
    unsafe {
        use windows_sys::Win32::{Foundation::{GetLastError, ERROR_ALREADY_EXISTS}, System::Threading::CreateMutexW};
        CreateMutexW(ptr::null(), 0, abrir::wide("Bittraker").as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS { fatal(tr("O Bittraker já está aberto.")); }
    }
    atualizador::arrumar(&base);
    if atualizador::trocar(&base) == Ok(true) { std::process::exit(0) }
}

fn main() {
    // As mensagens de antes de ler as escolhas da pessoa.
    idioma::usa(em_ingles("auto", unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() }));
    if !std::env::args().any(|a| a == "--estado" || a == "--mapa") { sozinho(); }
    let mut app = App::new().unwrap_or_else(|e| fatal(&e));
    if std::env::args().any(|a| a == "--estado") { println!("{}", app.payload()); return; }
    // Para conferir fora da janela: o que o mapa receberia, com os dados já preparados.
    if std::env::args().any(|a| a == "--mapa") { for id in app.jogos.iter().map(|t| t.id.clone()).collect::<Vec<_>>() { app.abrir_mundo(&id); } println!("{}", app.progresso(true).join("\n")); return; }
    let events = EventLoopBuilder::<Msg>::with_user_event().build();
    let (tick, ipc, game) = (events.create_proxy(), events.create_proxy(), events.create_proxy());
    app.ponte = Some(events.create_proxy());
    bordas::acompanha(app.base.clone());
    app.poe_bordas();
    // Os jogos que este programa já não aceita, por terem saído antes dele.
    let mut esperando = app.acompanhar();
    app.preparar_mundos(None);
    // Só agora: com um jogo aberto, os dados dele não são mexidos.
    app.retomar();
    if atualizador::acabou_de_atualizar() { app.atualiza = ("feita", modulos::VERSAO.into(), String::new()); app.procurar_jogos(); } else { app.procurar_versao(); }
    let window = WindowBuilder::new().with_title("Bittraker").with_window_icon(Icon::from_resource(1, None).ok()).with_taskbar_icon(Icon::from_resource(1, None).ok()).with_theme(app.visual.moldura()).with_background_color(app.visual.fundo())
        .with_inner_size(LogicalSize::new(1240.0, 860.0)).with_min_inner_size(LogicalSize::new(420.0, 480.0))
        // A barra de título é a própria página (#janela, em ui.html). A sombra e as bordas de redimensionar continuam do Windows.
        .with_decorations(false).with_undecorated_shadow(true).build(&events).unwrap_or_else(|e| fatal(&e.to_string()));
    let mut ctx = WebContext::new(Some(app.base.join("dados").join("webview")));
    let dados = app.base.join("dados");
    // Sem os atalhos de navegador: o F5 recarrega, o F7 liga a navegação por cursor.
    let view = WebViewBuilder::new_with_web_context(&mut ctx).with_background_color(app.visual.fundo()).with_browser_accelerator_keys(false).with_url("http://tracker.localhost/")
        .with_custom_protocol("tracker".into(), move |_, q| {
            let r = mundo::servir(&dados, q.uri().path());
            let b = wry::http::Response::builder().status(if r.is_some() { 200 } else { 404 }).header("Content-Type", r.as_ref().map_or("text/plain", |x| x.0)).header("Cache-Control", "no-cache");
            b.body(std::borrow::Cow::from(r.map_or(vec![], |x| x.1))).unwrap()
        })
        .with_ipc_handler(move |r| { let _ = ipc.send_event(Msg::Ipc(r.body().clone())); })
        .build(&window).unwrap_or_else(|e| fatal(&tf!("Não consegui abrir a janela (WebView2): {}", e)));
    // Um "fechar" mandado de fora (taskkill, por exemplo) pode destruir a janela interna que entrega os eventos: sem ela o programa ficaria aberto e surdo.
    thread::spawn(move || { while tick.send_event(Msg::Tick).is_ok() { thread::sleep(Duration::from_millis(250)) } std::process::exit(0) });
    let (mut volta, mut cheia_antes) = (0u32, false);

    events.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let roda = |js: &str| { let _ = view.evaluate_script(js); };
        let mut dirty = false;
        match event {
            Event::UserEvent(Msg::Tick) => {
                volta = volta.wrapping_add(1);
                let cheia = volta % 4 == 0;
                // Quem deixa a janela aberta também recebe: procura de novo a cada 6 horas.
                if volta % (6 * 3600 * 4) == 0 { app.procurar_versao(); }
                let (js, mudou) = app.ao_vivo(cheia);
                if let Some(js) = js { roda(&js); }
                let mudou = mudou | (cheia && app.sinais());
                dirty |= mudou;
                if cheia || mudou {
                    dirty |= app.marcados_no_jogo();
                    if cheia { app.confere_conta(); }
                    for t in &mut app.jogos { dirty |= t.poll(); }
                    if esperando { esperando = app.acompanhar(); dirty = true; }
                    if dirty { app.save(); }
                    for js in app.progresso(false) { roda(&js); }
                }
            }
            Event::UserEvent(Msg::Mundo(id, r)) => {
                app.preparo.remove(&id);
                // Confere de novo antes de abrir: o idioma pode ter mudado no meio. Se o jogo foi removido enquanto isso, nada acontece.
                match r { Ok(()) => app.preparar_mundos(Some(&id)), _ if !app.jogos.iter().any(|t| t.id == id) => {} Err(e) => { app.preparo.insert(id, ("erro", e)); } }
                dirty = true;
            }
            // O andamento vai direto para a barra: a página não é refeita a cada passo.
            Event::UserEvent(Msg::Mapa(id, Ok((q, n)))) => if let Some(m) = app.mapas.get_mut(&id) { *m = ("compilando", q, n); roda(&format!("andaMapa({},{},{})", json!(id), q, json!(m.2))); },
            Event::UserEvent(Msg::Mapa(id, Err(r))) => {
                if app.jogos.iter().any(|t| t.id == id) { app.mapas.insert(id.clone(), match r { Ok(()) => ("pronto", 1., String::new()), Err(e) if e.is_empty() => ("falta", 0., e), Err(e) => ("erro", 0., e) }); }
                // O idioma pode ter mudado no meio.
                app.preparar_mundos(Some(&id));
                dirty = true;
            }
            Event::UserEvent(Msg::Modulo(id, r)) => { app.instalou(&id, r); roda(&format!("capas({})", app.covers())); dirty = true; }
            Event::UserEvent(Msg::Atualiza(e, v, t)) => { app.atualiza = (e, v, t); dirty = true; }
            Event::UserEvent(Msg::Jogos(m)) => {
                app.novos = m;
                // Uma atualização que falhou antes tenta de novo.
                let falhou: Vec<String> = app.modulos.iter().filter(|(k, m)| m.0 == "erro" && app.velho(k)).map(|(k, _)| k.clone()).collect();
                for id in falhou { app.modulos.remove(&id); }
                esperando = app.acompanhar(); dirty = true;
            }
            Event::UserEvent(Msg::Jogo(s)) => {
                app.rodando = Some(s); dirty = true;
            }
            Event::UserEvent(Msg::Ipc(text)) => if let Ok(m) = serde_json::from_str::<Value>(&text) {
                // Os botões da janela, que ficam na página.
                if m["c"] == "janela" {
                    match m["o"].as_str().unwrap_or("") {
                        "minimiza" => window.set_minimized(true),
                        "maximiza" => window.set_maximized(!window.is_maximized()),
                        "fecha" if app.playing() => window.set_minimized(true),
                        "fecha" => *flow = ControlFlow::Exit,
                        o => { let _ = window.drag_resize_window(match o { "no" => ResizeDirection::NorthWest, "ne" => ResizeDirection::NorthEast, _ => ResizeDirection::North }); }
                    }
                    return;
                }
                if m["c"] == "pronto" { roda(&format!("cheia({})", window.is_maximized())); }
                if m["c"] == "atualizar" && app.atualiza.0 == "pronta" && !app.playing() {
                    match atualizador::trocar(&app.base) { Ok(true) => { *flow = ControlFlow::Exit; return } Ok(false) => app.atualiza.0 = "", Err(e) => app.atualiza = ("erro", String::new(), e) }
                }
                // Outro idioma: relê tudo, inclusive os nomes que vêm do jogo, e recarrega a página.
                if m["c"] == "idioma" && !app.playing() && !app.mapas.values().any(|m| m.0 == "compilando") {
                    app.idioma = m["idioma"].as_str().unwrap_or("auto").into();
                    app.save();
                    match App::new() {
                        Ok(n) => { let (ponte, atualiza, rodando, novos) = (app.ponte.take(), std::mem::take(&mut app.atualiza), app.rodando.take(), std::mem::take(&mut app.novos)); 
                            // O que está em andamento continua: outro extrator na mesma pasta estragaria os dois.
                            let (mut preparo, mut modulos) = (std::mem::take(&mut app.preparo), std::mem::take(&mut app.modulos));
                            preparo.retain(|_, p| p.0 == "preparando"); modulos.retain(|_, m| m.0 == "instalando");
                            app = App { ponte, atualiza, rodando, novos, preparo, modulos: n.modulos.clone().into_iter().chain(modulos).collect(), ..n }; app.preparar_mundos(None); if app.atualiza.0 != "pronta" { app.atualiza = Default::default(); app.procurar_versao(); } let _ = view.load_url("http://tracker.localhost/"); }
                        Err(e) => app.avisos.push(e),
                    }
                    return;
                }
                let game = game.clone();
                let antes = (app.visual.claro, app.visual.fundo());
                if let Some(js) = app.command(&m, move |s| { let _ = game.send_event(Msg::Jogo(s)); }) { roda(&js); }
                if antes != (app.visual.claro, app.visual.fundo()) { window.set_theme(app.visual.moldura()); window.set_background_color(Some(app.visual.fundo())); let _ = view.set_background_color(app.visual.fundo()); }
                for js in app.progresso(false) { roda(&js); }
                dirty = true;
            },
            Event::WindowEvent { event: WindowEvent::Resized(_), .. } => if window.is_maximized() != cheia_antes { cheia_antes = !cheia_antes; roda(&format!("cheia({cheia_antes})")); },
            // Fechar durante o jogo só minimiza: é o tracker que alimenta o overlay.
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => if app.playing() { window.set_minimized(true) } else { *flow = ControlFlow::Exit },
            _ => {}
        }
        if dirty {
            roda(&format!("receber({})", app.payload()));
            for t in &mut app.jogos { if t.view["novos"].is_array() { t.view["novos"] = json!([]); } }
        }
    });
}
