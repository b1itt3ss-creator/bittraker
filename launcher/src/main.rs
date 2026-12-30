#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! A janela do Bittraker em HTML, dentro do WebView2. O programa em si está em `nucleo/`; a janela nova, em `janela/`.
mod pagina;

use idioma::tf;
use nucleo::app::{App, Msg, Ponte, Saida, fatal, idioma_do_sistema, sozinho};
use nucleo::{modulos, steam};
use serde_json::{json, Map, Value};
use std::path::Path;
use std::time::Duration;
use std::{fs, thread};
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::{dpi::LogicalSize, platform::windows::{IconExtWindows, WindowBuilderExtWindows}, window::{Icon, ResizeDirection, Theme, WindowBuilder}};
use wry::{WebContext, WebViewBuilder, WebViewBuilderExtWindows};

enum Aviso { Nucleo(Msg), Ipc(String) }

fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    b.chunks(3).flat_map(|c| {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        (0..4).map(move |i| if i > c.len() { '=' } else { T[(n >> (18 - 6 * i) & 63) as usize] as char })
    }).collect()
}
fn imagem(app: &App, appid: u32, nomes: &[&str]) -> Value {
    app.arte(appid, nomes).and_then(|f| Some((f.extension()? == "png", fs::read(&f).ok()?)))
        .map_or(Value::Null, |(png, b)| format!("data:image/{};base64,{}", if png { "png" } else { "jpeg" }, base64(&b)).into())
}
/// O que o programa manda para a página, como script.
fn script(app: &App, s: &Saida) -> String {
    match s {
        Saida::Estado => format!("receber({})", app.payload()),
        Saida::Progresso(id, d) => format!("progresso({}, {d})", json!(id)),
        Saida::Onde(id, o, vivo) => format!("onde({}, {o}, {vivo})", json!(id)),
        Saida::Capas => format!("capas({})", Value::from(app.jogos.iter().map(|t| (t.id.clone(), imagem(app, t.appid, steam::CAPA))).collect::<Map<_, _>>())),
        Saida::CapasDaBiblioteca => format!("capasDaBiblioteca({})", Value::from(modulos::catalogo().iter().map(|m| { let id = m["id"].as_str().unwrap();
            (id.to_string(), json!({ "capa": imagem(app, m["appid"].as_u64().unwrap() as u32, steam::RETRATO), "bytes": App::ocupa(&app.base, id) })) }).collect::<Map<_, _>>())),
        Saida::Arte(id) => { let a = app.jogos.iter().find(|t| t.id == *id).map_or(0, |t| t.appid); format!("arte({}, {}, {})", json!(id), imagem(app, a, steam::FUNDO), imagem(app, a, steam::LOGO)) }
        Saida::AndaMapa(id, q, n) => format!("andaMapa({},{q},{})", json!(id), json!(n)),
    }
}
fn moldura(app: &App) -> Option<Theme> { Some(if app.visual.claro { Theme::Light } else { Theme::Dark }) }

fn main() {
    idioma_do_sistema();
    let base = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).unwrap_or_default();
    let tem = |x: &str| std::env::args().any(|a| a == x);
    if !tem("--estado") && !tem("--mapa") { sozinho(&base); }
    let mut app = App::new(&base).unwrap_or_else(|e| fatal(&e));
    if tem("--estado") { println!("{}", app.payload()); return; }
    // Para conferir fora da janela: o que o mapa receberia, com os dados já preparados.
    if tem("--mapa") { for id in app.jogos.iter().map(|t| t.id.clone()).collect::<Vec<_>>() { app.abrir_mundo(&id); } println!("{}", app.progresso(true).iter().map(|s| script(&app, s)).collect::<Vec<_>>().join("\n")); return; }
    let events = EventLoopBuilder::<Aviso>::with_user_event().build();
    let (tick, ipc, ponte) = (events.create_proxy(), events.create_proxy(), std::sync::Mutex::new(events.create_proxy()));
    app.comeca(Ponte::nova(move |m| ponte.lock().is_ok_and(|p| p.send_event(Aviso::Nucleo(m)).is_ok())));
    let window = WindowBuilder::new().with_title("Bittraker").with_window_icon(Icon::from_resource(1, None).ok()).with_taskbar_icon(Icon::from_resource(1, None).ok()).with_theme(moldura(&app)).with_background_color(app.visual.fundo())
        .with_inner_size(LogicalSize::new(1240.0, 860.0)).with_min_inner_size(LogicalSize::new(420.0, 480.0))
        // A barra de título é a própria página (#janela, em ui.html). A sombra e as bordas de redimensionar continuam do Windows.
        .with_decorations(false).with_undecorated_shadow(true).build(&events).unwrap_or_else(|e| fatal(&e.to_string()));
    let mut ctx = WebContext::new(Some(app.base.join("dados").join("webview")));
    let dados = app.base.join("dados");
    // Sem os atalhos de navegador: o F5 recarrega, o F7 liga a navegação por cursor.
    let view = WebViewBuilder::new_with_web_context(&mut ctx).with_background_color(app.visual.fundo()).with_browser_accelerator_keys(false).with_url("http://tracker.localhost/")
        .with_custom_protocol("tracker".into(), move |_, q| {
            let r = pagina::servir(&dados, q.uri().path());
            let b = wry::http::Response::builder().status(if r.is_some() { 200 } else { 404 }).header("Content-Type", r.as_ref().map_or("text/plain", |x| x.0)).header("Cache-Control", "no-cache");
            b.body(std::borrow::Cow::from(r.map_or(vec![], |x| x.1))).unwrap()
        })
        .with_ipc_handler(move |r| { let _ = ipc.send_event(Aviso::Ipc(r.body().clone())); })
        .build(&window).unwrap_or_else(|e| fatal(&tf!("Não consegui abrir a janela (WebView2): {}", e)));
    // Um "fechar" mandado de fora (taskkill, por exemplo) pode destruir a janela interna que entrega os eventos: sem ela o programa ficaria aberto e surdo.
    thread::spawn(move || { while tick.send_event(Aviso::Nucleo(Msg::Tick)).is_ok() { thread::sleep(Duration::from_millis(250)) } std::process::exit(0) });
    let mut cheia_antes = false;

    events.run(move |event, _, flow| {
        *flow = ControlFlow::Wait;
        let roda = |js: &str| { let _ = view.evaluate_script(js); };
        let mut saidas = vec![];
        match event {
            Event::UserEvent(Aviso::Nucleo(m)) => saidas = app.trata(m),
            Event::UserEvent(Aviso::Ipc(text)) => if let Ok(m) = serde_json::from_str::<Value>(&text) {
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
                if m["c"] == "atualizar" && app.atualizar() { *flow = ControlFlow::Exit; return }
                if m["c"] == "idioma" && app.troca_idioma(m["idioma"].as_str().unwrap_or("auto")) { let _ = view.load_url("http://tracker.localhost/"); return; }
                let antes = (app.visual.claro, app.visual.fundo());
                saidas = app.command(&m);
                if antes != (app.visual.claro, app.visual.fundo()) { window.set_theme(moldura(&app)); window.set_background_color(Some(app.visual.fundo())); let _ = view.set_background_color(app.visual.fundo()); }
                saidas.extend(app.progresso(false));
                saidas.push(Saida::Estado);
            },
            Event::WindowEvent { event: WindowEvent::Resized(_), .. } => if window.is_maximized() != cheia_antes { cheia_antes = !cheia_antes; roda(&format!("cheia({cheia_antes})")); },
            // Fechar durante o jogo só minimiza: é o tracker que alimenta o overlay.
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => if app.playing() { window.set_minimized(true) } else { *flow = ControlFlow::Exit },
            _ => {}
        }
        for s in &saidas { roda(&script(&app, s)); }
        if saidas.contains(&Saida::Estado) { app.mostrado(); }
    });
}
#[test]
fn mesma_versao() { assert_eq!(env!("CARGO_PKG_VERSION"), modulos::VERSAO); }
