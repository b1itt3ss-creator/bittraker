#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! A janela do Bittraker, desenhada pela placa de vídeo com o GPUI. O programa em si está em `nucleo/`.
mod biblioteca;
mod compila;
mod entrada;
mod extras;
mod fichas;
mod frases;
mod geral;
mod imagens;
mod inicio;
mod ler;
mod listas;
mod mapa;
mod mundo;
mod no_jogo;
mod passo;
mod pecas;
mod perfil;
mod relato;
mod tema;
mod visual;

use gpui::{prelude::*, *};
use idioma::tr;
use imagens::{Imagens, Trato};
use mapa::{Mapa, Pede};
use nucleo::app::{App as Nucleo, Msg, Ponte, Saida, fatal, idioma_do_sistema, sozinho};
use pecas::*;
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};
use tema::{Tema, h, tema};

const DIARIO: &str = "M6 4h12v16H6zM9 8h6M9 12h6M9 16h4";
actions!(janela, [Biblioteca, Volta, Visual, Desfaz, Busca, Reporta, Antes, Depois_, Proximo, Anterior]);
#[derive(Clone, Copy, PartialEq)]
pub enum Aba { Inicio, Mapa, Itens, Missoes }
/// Um jogo na mão: qual, de onde o mouse saiu, onde ele está e se já andou.
struct Arrasto { i: usize, de: f32, agora: f32, rolou: f32, andou: bool }
/// De um jogo ao seguinte na barra.
const PASSO: f32 = 102.;
pub struct Janela {
    app: Nucleo, avisos: Receiver<Msg>, /** Arquivos que não são do jogo, na pasta dele. */ estranhos: Vec<String>, jogo: String, aba: Aba, mapas: HashMap<String, Option<Entity<Mapa>>>, progresso: HashMap<String, Value>, onde: HashMap<String, (Value, bool)>,
    biblioteca: bool, /** A busca da biblioteca. */ busca_livro: Entity<entrada::Entrada>, livros: Value, livro: Option<String>, apagando: Option<String>, pesos: HashMap<String, u64>, guardado: Value, carteiro: no_jogo::Carteiro, /** A vez de cada montagem para o overlay: a que ficou velha para no meio. */ entregas: HashMap<(String, bool), u32>, /** Os passos que faltavam na última entrega. */ faltavam: HashMap<String, String>, foco: FocusHandle, volta: u32, inicio: inicio::Inicio, pub compila: compila::Compila, pub visuais: visual::Visuais, /** Quando a página apareceu: ela surge aos poucos. */ surgiu: Instant, relato: relato::Relato, busca_geral: geral::Geral, /** Quem recebe o teclado assim que a janela for desenhada. */ foca: Option<FocusHandle>, /** O jogo que está sendo arrastado na barra. */ arrasto: Option<Arrasto>, arrastou: bool, rola_jogos: ScrollHandle, /** Avisos do que acabou de ser feito. */ recados: Vec<(String, Instant)>, viu_novidade: bool, busca: Entity<entrada::Entrada>,
}

impl Janela {
    fn nova(mut app: Nucleo, w: &mut Window, cx: &mut Context<Self>) -> Self {
        let (manda, avisos) = channel();
        let manda = std::sync::Mutex::new(manda);
        app.comeca(Ponte::nova(move |m| manda.lock().is_ok_and(|p| p.send(m).is_ok())));
        let guardado = std::fs::read(app.base.join("dados/janela.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(json!({}));
        let jogo = app.jogos.iter().map(|j| &j.id).find(|j| guardado["jogo"] == j.as_str()).or(app.jogos.first().map(|j| &j.id)).cloned().unwrap_or_default();
        let foco = cx.focus_handle();
        let busca = cx.new(|cx| entrada::Entrada::nova(tr("Buscar conquista"), Some(LUPA), 60, cx));
        let busca_livro = cx.new(|cx| entrada::Entrada::nova(tr("Buscar jogo"), Some(LUPA), 60, cx));
        cx.subscribe(&busca_livro, |_: &mut Self, _, _: &entrada::Mudou, cx| cx.notify()).detach();
        cx.subscribe(&busca, |_: &mut Self, _, _: &entrada::Mudou, cx| cx.notify()).detach();
        w.focus(&foco, cx);
        let mut e = Janela { /* Sem jogo nenhum, a janela é a Biblioteca. */ biblioteca: jogo.is_empty(), busca_livro, livros: app.biblioteca(), estranhos: app.estranhos(), app, avisos, jogo, aba: Aba::Inicio, mapas: HashMap::new(), progresso: HashMap::new(), onde: HashMap::new(), livro: None, apagando: None, pesos: HashMap::new(), guardado, carteiro: no_jogo::Carteiro::novo(), entregas: HashMap::new(), faltavam: HashMap::new(), foco, volta: 0, inicio: Default::default(), compila: Default::default(), visuais: visual::Visuais::novo(cx), surgiu: Instant::now(), relato: relato::Relato::novo(cx), busca_geral: geral::Geral::nova(cx), foca: None, arrasto: None, arrastou: false, rola_jogos: ScrollHandle::new(), recados: vec![], viu_novidade: false, busca };
        e.confere_modo(cx);
        cx.observe_window_appearance(w, |e, _, cx| e.confere_modo(cx)).detach();
        e.pinta(cx);
        cx.spawn(async move |e, cx| loop {
            cx.background_executor().timer(Duration::from_millis(250)).await;
            if e.update(cx, |e, cx| e.pulso(cx)).is_err() { break }
        }).detach();
        e
    }
    /// O relógio: o que as tarefas mandaram, o que mudou no save e o que há para guardar.
    fn pulso(&mut self, cx: &mut Context<Self>) {
        let mut l = vec![];
        while let Ok(m) = self.avisos.try_recv() { l.extend(self.app.trata(m)); }
        l.extend(self.app.trata(Msg::Tick));
        self.recebe(l, cx);
        self.guarda_visual(cx);
        let n = self.recados.len();
        self.recados.retain(|r| r.1.elapsed().as_secs() < 9);
        if self.recados.len() != n { cx.notify(); }
        self.volta = self.volta.wrapping_add(1);
        if self.volta % 4 == 0 { self.guarda(cx); }
    }
    fn guarda(&mut self, cx: &mut Context<Self>) {
        let mut mudou = self.guardado["jogo"] != self.jogo.as_str();
        for (id, m) in &self.mapas { let Some(m) = m else { continue }; if m.read(cx).mudou { self.guardado["mapa"][id] = m.read(cx).escolhas(); m.update(cx, |m, _| m.mudou = false); mudou = true; } }
        self.guardado["jogo"] = self.jogo.clone().into();
        if mudou { nucleo::tracker::write(&self.app.base.join("dados/janela.json"), self.guardado.to_string()); }
    }
    fn recebe(&mut self, l: Vec<Saida>, cx: &mut Context<Self>) {
        for s in l { match s {
            Saida::Estado => {
                self.estranhos = self.app.estranhos();
                self.livros = self.app.biblioteca();
                if !self.app.jogos.iter().any(|j| j.id == self.jogo) { self.jogo = self.app.jogos.first().map(|j| j.id.clone()).unwrap_or_default(); }
                // Dados sendo lidos de novo: o mapa que estava aqui não vale mais.
                let fora: Vec<String> = self.mapas.keys().filter(|id| self.preparo(id) != "pronto").cloned().collect();
                for id in fora { self.mapas.remove(&id); let p = self.app.base.join("dados").join(&id); Imagens::esquece(cx, &p); }
                for (id, m) in self.mapas.clone() { if let Some(m) = m { m.update(cx, |m, _| self.conta_ao_mapa(&id, m)); if self.faltam(&id) != self.faltavam.get(&id).map_or("", String::as_str) { self.entrega(&id, false, cx); } } }
                self.pinta(cx);
                self.carrega(cx);
                // O jogo aberto precisa do mapa dele aqui, mesmo sem ninguém olhar: é daqui que o overlay recebe os pontos.
                if let Some(r) = self.app.rodando.as_ref().filter(|r| r.estado == "aberto").map(|r| r.jogo.clone()) { self.carrega_de(r, cx); }
                for j in &self.app.jogos { for n in inicio::lista(&j.view["novos"]) { self.recados.push((n.as_str().unwrap_or("").to_string(), Instant::now())); } }
                self.app.mostrado();
                cx.notify();
            }
            Saida::Progresso(id, d) => { if let Some(Some(m)) = self.mapas.get(&id) { let virou = m.update(cx, |m, cx| { let antes = m.m.versao(); m.m.aplica(&d); cx.notify(); m.m.versao() != antes }); if virou { self.entrega(&id, true, cx); } self.entrega(&id, false, cx); } self.progresso.insert(id, d); }
            Saida::Onde(id, o, vivo) => { if let Some(Some(m)) = self.mapas.get(&id) { let era = m.read(cx).m.eu.as_ref().map(|e| e.vivo); m.update(cx, |m, cx| m.usa_onde(&o, vivo, cx)); if m.read(cx).m.eu.as_ref().map(|e| e.vivo) != era { self.entrega(&id, false, cx); } } self.onde.insert(id, (o, vivo)); }
            Saida::Modulos => self.pesa(cx),
            _ => cx.notify(),
        } }
    }
    /// Um pedido da pessoa ao programa.
    pub fn pede(&mut self, m: &Value, cx: &mut Context<Self>) {
        let mut l = self.app.command(m);
        l.extend(self.app.progresso(false));
        l.push(Saida::Estado);
        self.recebe(l, cx);
        if m["c"] == "notas" { self.entrega(m["jogo"].as_str().unwrap_or(""), false, cx); }
    }
    fn preparo(&self, id: &str) -> &str { self.app.preparo.get(id).map_or("", |p| p.0) }
    /// As cores valem para o jogo da vez.
    fn pinta(&mut self, cx: &mut Context<Self>) {
        let c = self.cor_do_jogo();
        let v = serde_json::to_value(&self.app.visual).unwrap_or_default();
        cx.set_global(Tema::de(&v["cores"][if self.claro() { "claro" } else { "escuro" }], self.claro(), &c));
    }
    pub fn cor_do_jogo(&self) -> String {
        self.livros.as_array().into_iter().flatten().find(|j| j["id"] == self.jogo.as_str()).and_then(|j| j["cor"].as_str()).unwrap_or("#8ab4ff").to_string()
    }
    pub fn tema_da_arte(&self) -> Tema { Tema::na_arte(&serde_json::to_value(&self.app.visual).unwrap_or_default(), self.claro(), &self.cor_do_jogo()) }
    pub fn escolhe(&mut self, id: &str, cx: &mut Context<Self>) { if self.jogo != id || self.aba != Aba::Inicio { self.surge(); } self.jogo = id.into(); self.aba = Aba::Inicio; self.compila = Default::default(); self.inicio = Default::default(); self.pinta(cx); self.carrega(cx); cx.notify(); }
    /// O nome da aba das missões, nos jogos que têm uma.
    fn missoes_do_jogo(&self) -> Option<String> { let p = perfil::Perfil::de(&self.jogo)?; p.missoes.then(|| tr(&p.nome_missoes).to_string()) }
    /// O que o mapa usa do resto do programa.
    fn conta_ao_mapa(&self, id: &str, m: &mut Mapa) {
        let feitos = self.app.jogos.iter().find(|j| j.id == id).map(|j| inicio::lista(&j.view["fases"]).iter().flat_map(|f| inicio::lista(&f["passos"])).filter(|p| p["feito"] == true).map(|p| inicio::texto(&p["id"])).collect()).unwrap_or_default();
        m.m.cumpridas = feitos;
        m.jornada = self.app.jogos.iter().find(|j| j.id == id).and_then(|j| j.view["personagem"]["ng"].as_i64()).unwrap_or(0);
        m.desenhado = self.app.mapas.contains_key(id);
        m.fino = nucleo::mundo::nitidez(&self.app.base.join("dados").join(id)).max(1) as f32;
    }
    /// Abre o mapa do jogo da vez, fora da linha da janela.
    fn carrega(&mut self, cx: &mut Context<Self>) { self.carrega_de(self.jogo.clone(), cx) }
    fn faltam(&self, id: &str) -> String { self.app.jogos.iter().find(|j| j.id == id).map(|j| inicio::lista(&j.view["fases"]).iter().flat_map(|f| inicio::lista(&f["passos"])).filter(|p| p["feito"] != true && !inicio::perdido(p)).filter_map(|p| p["id"].as_str()).collect::<Vec<_>>().join(",")).unwrap_or_default() }
    /// Manda ao overlay o que mudou neste jogo, mesmo com outro na tela: os passos e os pontos ou, com `desenho`, os pinos e o que vai no mapa do próprio jogo.
    pub fn entrega(&mut self, id: &str, desenho: bool, cx: &mut Context<Self>) {
        let Some(Some(mapa)) = self.mapas.get(id).cloned() else { return };
        if !desenho { let f = self.faltam(id); self.faltavam.insert(id.into(), f); }
        let id = id.to_string();
        let vez = { let v = self.entregas.entry((id.clone(), desenho)).or_default(); *v += 1; *v };
        cx.spawn(async move |e, cx| {
            // Várias mudanças seguidas viram uma entrega só.
            cx.background_executor().timer(Duration::from_millis(60)).await;
            let vale = |e: &Self| e.entregas.get(&(id.clone(), desenho)) == Some(&vez);
            let Ok(Some(mut j)) = e.update(cx, |e, cx| {
                if !vale(e) { return None }
                let m = &mapa.read(cx).m;
                if desenho { Some(no_jogo::Montagem::no_mapa(m)) } else { no_jogo::Montagem::passos(m, &e.app.jogos.iter().find(|j| j.id == id)?.view) }
            }) else { return };
            loop {
                cx.background_executor().timer(Duration::from_millis(8)).await;
                match e.update(cx, |e, cx| vale(e).then(|| j.anda(&mapa.read(cx).m, 1200))) { Ok(Some(true)) => break, Ok(Some(false)) => {} _ => return }
            }
            let _ = e.update(cx, |e, cx| {
                let m = mapa.read(cx);
                let c = if desenho { no_jogo::Carta::NoMapa(no_jogo::pinos(&m.m, &m.pasta), j.fim()) } else { no_jogo::Carta::Passos(j.fim()) };
                e.carteiro.manda(&m.pasta, c);
            });
        }).detach();
    }
    fn carrega_de(&mut self, id: String, cx: &mut Context<Self>) {
        if self.mapas.contains_key(&id) || self.preparo(&id) != "pronto" || perfil::Perfil::de(&id).is_none() { return }
        self.mapas.insert(id.clone(), None);
        let pasta = self.app.base.join("dados").join(&id);
        let lido = cx.background_executor().spawn({ let (p, id) = (pasta.clone(), id.clone()); async move { mundo::Mundo::abrir(&p, &id) } });
        cx.spawn(async move |e, cx| { let m = lido.await; let _ = e.update(cx, |e, cx| {
            let Some(mut m) = m else { return };
            if let Some(d) = e.progresso.get(&id) { m.aplica(d); }
            let notas = std::fs::read(e.app.base.join(format!("dados/{id}-notas.json"))).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null);
            m.usa_notas(&notas);
            let g = e.guardado["mapa"][&id].clone();
            let m = cx.new(|cx| { let mut x = Mapa::novo(&id, pasta, m, cx); x.lembra(&g); e.conta_ao_mapa(&id, &mut x); x });
            if let Some((o, vivo)) = e.onde.get(&id) { m.update(cx, |m, cx| m.usa_onde(o, *vivo, cx)); }
            cx.subscribe(&m, |e: &mut Self, _, p: &Pede, cx| match p { Pede::Programa(p) => { let p = p.clone(); cx.defer_in_janela(p, e) } Pede::NoMapa => { e.inicio.ficha = None; if e.aba != Aba::Mapa { e.vai(Aba::Mapa, cx) } } Pede::Relata(p) => { m_fecha(e, cx, p.clone()) } Pede::Nitidez => { e.compila = Default::default(); e.compila.aberto = true; cx.notify() } }).detach();
            e.mapas.insert(id.clone(), Some(m));
            e.entrega(&id, true, cx);
            let l = e.app.progresso(true);
            e.recebe(l, cx);
            cx.notify();
        }); }).detach();
    }
    fn fecha_dialogo(&mut self, cx: &mut Context<Self>) -> bool { let m = self.mapas.get(&self.jogo).cloned().flatten(); m.is_some_and(|m| m.update(cx, |m, cx| { cx.notify(); m.aberta.take().is_some() })) }
    fn vai(&mut self, a: Aba, cx: &mut Context<Self>) { if self.aba != a { self.surge(); } self.aba = a; if a != Aba::Inicio { self.carrega(cx); } cx.notify(); }

    fn alto(&self, w: &Window, t: &Tema, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let forte = t.forte;
        let escala = w.scale_factor();
        let na_mao = self.arrasto.as_ref().filter(|a| a.andou).map(|a| (a.i, self.segue(a)));
        let jogos: Vec<_> = self.app.jogos.iter().enumerate().map(|(k, j)| {
            // Os outros abrem lugar para o que está na mão.
            let sai = na_mao.map_or(0., |(i, (dx, n))| if k == i { dx } else if k > i && k <= n { -PASSO } else if k < i && k >= n { PASSO } else { 0. });
            let nome: SharedString = j.view["jogo"].as_str().unwrap_or("").to_string().into();
            let (id, on) = (j.id.clone(), j.id == self.jogo);
            let foto = self.app.arte(j.appid, nucleo::steam::CAPA).and_then(|p| Imagens::pega(cx, &p, (110. * escala) as u32, Trato::Normal));
            div().id(SharedString::from(format!("jogo-{id}"))).relative().left(px(sai)).when(na_mao.is_some_and(|m| m.0 == k), |d| d.shadow(sombra(t))).tooltip(dica(nome)).on_mouse_down(MouseButton::Left, cx.listener(move |e, m: &MouseDownEvent, _, cx| { let x = m.position.x.as_f32(); e.arrastou = false; e.arrasto = Some(Arrasto { i: k, de: x, agora: x, rolou: e.rola_jogos.offset().x.as_f32(), andou: false }); cx.notify() })).flex_none().w(px(98.)).h(px(48.)).p(px(2.)).rounded(px(14.)).border_2().border_color(if on { forte } else { h(0) }).cursor_pointer().opacity(if on { 1. } else { 0.65 }).hover(|x| x.opacity(1.))
                .children(foto.map(|i| img(i).size_full().rounded(px(10.)).object_fit(ObjectFit::Cover))).on_click(cx.listener(move |e, _, _, cx| if !e.arrastou { e.escolhe(&id, cx) }))
        }).collect();
        let mao = self.arrasto.is_some().then(|| self.mao(cx));
        let (estado, versao, _) = &self.app.atualiza;
        let (pronta, feita) = (*estado == "pronta" && !self.app.playing(), *estado == "feita" && !self.viu_novidade);
        let nova = (pronta || feita).then(|| botao("nova", if pronta { format!("{}{versao}", tr("Atualizar para ")) } else { format!("{}{versao}", tr("Novidades da ")) }, true, t).occlude().flex_none().bg(t.cor).text_color(t.escuro).tooltip(dica(tr(if pronta { "Fecha e abre o Bittraker na versão nova. Suas marcações ficam." } else { "Abre a página da versão no GitHub" })))
            .on_click(cx.listener(move |e, _, _, cx| if pronta { if e.app.atualizar() { cx.quit() } } else { e.viu_novidade = true; e.pede(&json!({ "c": "abrir", "url": format!("{}/releases/tag/v{}", nucleo::modulos::REPO, nucleo::modulos::VERSAO) }), cx) })));
        div().absolute().top_0().left_0().right_0().flex().items_center().gap(px(10.)).h(px(84.)).pt(px(4.)).pl(px(28.)).pr(px(LARGURA_BOTOES + 14.)).window_control_area(WindowControlArea::Drag)
            .when(w.viewport_size().width >= px(560.), |d| d.child(div().text_size(px(19.)).font_weight(FontWeight::BOLD).map(|d| if t.claro { d.px_4().py(px(6.)).rounded(px(22.)).bg(t.s1) } else { d.pr_2() }).child("Bittraker")))
            .child(div().id("jogos").relative().occlude().flex().min_w_0().gap_1().overflow_x_scroll().restrict_scroll_to_axis().track_scroll(&self.rola_jogos).children(jogos).children(mao))
            .child(div().flex_1()).children(nova)
    }
    /// Enquanto um jogo está na mão, a barra acompanha o mouse em qualquer lugar da janela.
    fn mao(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let eu = cx.entity();
        canvas(|_, _, _| (), move |_, _, w, cx| {
            let barra = eu.read(cx).rola_jogos.bounds();
            // Com jogos fora da vista, segurar perto da ponta corre a barra.
            let (x, andou) = eu.read(cx).arrasto.as_ref().map_or((0., false), |a| (a.agora, a.andou));
            if andou {
                let v = if x < barra.left().as_f32() + 40. { 8. } else if x > barra.right().as_f32() - 40. { -8. } else { 0. };
                let r = eu.read(cx).rola_jogos.clone();
                let novo = (r.offset().x + px(v)).clamp(-r.max_offset().x, px(0.));
                if v != 0. && novo != r.offset().x { r.set_offset(point(novo, r.offset().y)); w.request_animation_frame(); }
            }
            let e = eu.clone();
            w.on_mouse_event(move |m: &MouseMoveEvent, fase, _, cx| if fase.capture() { e.update(cx, |e, cx| { let n = e.app.jogos.len(); if m.pressed_button != Some(MouseButton::Left) { /* O botão foi solto longe daqui. */ if e.arrasto.take().is_some() { cx.notify(); } } if let Some(a) = &mut e.arrasto { a.agora = m.position.x.as_f32(); a.andou |= n > 1 && (a.agora - a.de).abs() >= 6.; if a.andou { cx.notify(); } } }) });
            let e = eu.clone();
            w.on_mouse_event(move |_: &MouseUpEvent, fase, _, cx| if fase.capture() { e.update(cx, |e, cx| { let Some(a) = e.arrasto.take() else { return }; e.arrastou = a.andou; if a.andou { let para = e.segue(&a).1; e.muda_ordem(a.i, para, cx); } cx.notify() }) });
        }).absolute().size_0()
    }
    /// O que acabou de ser feito, no canto, por alguns segundos.
    fn avisa(&self, t: &Tema) -> Option<impl IntoElement + use<>> {
        if self.recados.is_empty() { return None }
        Some(deferred(div().absolute().right(px(24.)).bottom(px(24.)).flex().flex_col().items_end().gap(px(10.)).children(self.recados.iter().map(|r| div().flex().items_center().gap_3().px_5().py(px(14.)).rounded(px(14.)).bg(t.cor).text_color(t.escuro).font_weight(FontWeight::BOLD).shadow(sombra(t)).child(ic(VISTO, 20., t.escuro)).child(r.0.clone())))).with_priority(7))
    }
    pub fn surge(&mut self) { self.surgiu = Instant::now(); }
    /// As abas do jogo da vez: qual, o nome e o desenho.
    pub fn abas(&self) -> Vec<(Aba, String, &'static str)> {
        let mut l = vec![(Aba::Inicio, tr("Início").to_string(), inicio::CASA)];
        if self.app.preparo.contains_key(&self.jogo) {
            l.extend([(Aba::Mapa, tr("Mapa").into(), inicio::MAPA), (Aba::Itens, tr("Itens").into(), inicio::CAIXA)]);
            if let Some(n) = self.missoes_do_jogo() { l.push((Aba::Missoes, n, DIARIO)); }
        }
        l
    }
    // ---- a ordem dos jogos no alto: arrastar, ou Ctrl e uma seta
    fn muda_ordem(&mut self, de: usize, para: usize, cx: &mut Context<Self>) {
        let mut l: Vec<String> = self.app.jogos.iter().map(|j| j.id.clone()).collect();
        if de >= l.len() || para >= l.len() || de == para { return }
        let j = l.remove(de);
        l.insert(para, j);
        self.pede(&json!({ "c": "ordem", "ordem": l }), cx);
    }
    fn anda_na_ordem(&mut self, n: isize, cx: &mut Context<Self>) { if let Some(i) = self.app.jogos.iter().position(|j| j.id == self.jogo) { if let Some(p) = i.checked_add_signed(n) { self.muda_ordem(i, p, cx); } } }
    /// Quanto o jogo na mão andou, e para que lugar ele vai.
    fn segue(&self, a: &Arrasto) -> (f32, usize) { let n = self.app.jogos.len() as f32; let dx = (a.agora - a.de + a.rolou - self.rola_jogos.offset().x.as_f32()).clamp(-(a.i as f32) * PASSO, (n - 1. - a.i as f32) * PASSO); (dx, (a.i as f32 + (dx / PASSO).round()) as usize) }
    /// Os do programa e os da janela, numa faixa só no canto.
    fn botoes(&self, w: &Window, t: &Tema, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let s3 = t.s3;
        let b = |id: &'static str, d: &'static str, a: WindowControlArea| div().id(id).occlude().w(px(46.)).h(px(34.)).flex().items_center().justify_center().hover(move |x| x.bg(if a == WindowControlArea::Close { h(0xc42b1cff) } else { s3 })).window_control_area(a)
            .child(svg().data(format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10" fill="none" stroke="black"><path d="{d}"/></svg>"#).as_bytes()).size(px(10.)).text_color(t.texto));
        // Com um diálogo aberto, os do programa esperam ele fechar.
        let livre = !self.relato.aberto && !self.busca_geral.aberta && !self.compila.aberto && self.inicio.ficha.is_none();
        let p = |id: &'static str, d: &'static str, on: bool| div().id(id).occlude().w(px(38.)).h(px(26.)).mx(px(4.)).rounded(px(9.)).flex().items_center().justify_center().when(on, |x| x.bg(s3)).when(livre, |x| x.cursor_pointer().hover(move |x| x.bg(s3))).when(!livre, |x| x.opacity(0.35)).child(ic(d, 17., t.texto));
        // No Windows quem trata o clique é o sistema, pela área; no Linux, somos nós.
        let nossos = !cfg!(windows);
        div().absolute().top_0().right_0().flex().items_center().bg(t.s1).rounded_bl(px(14.)).overflow_hidden()
            .when(!self.jogo.is_empty(), |d| d.child(p("abre-biblioteca", LIVROS, self.biblioteca).tooltip(dica(tr("Biblioteca (Ctrl+B)"))).when(livre, |d| d.on_click(cx.listener(|e, _, _, cx| e.abre_biblioteca(cx))))))
            .child(p("abre-relato", BANDEIRA, false).tooltip(dica(tr("Reportar um problema (Ctrl+R)"))).when(livre, |d| d.on_click(cx.listener(|e, _, _, cx| e.abre_relato(None, cx)))))
            .child(p("abre-visual", visual::VISUAL, self.visuais.painel).tooltip(dica(tr("Visual (Ctrl+T)"))).when(livre, |d| d.on_click(cx.listener(|e, _, _, cx| e.abre_visual(cx)))))
            .child(div().w(px(1.)).h(px(16.)).mx(px(6.)).bg(t.trilha))
            .child(b("minimiza", "M0 5h10", WindowControlArea::Min).when(nossos, |d| d.on_click(|_, w, _| w.minimize_window())))
            .child(b("maximiza", if w.is_maximized() { "M2.5 2.5v-2h7v7h-2M.5 2.5h7v7h-7z" } else { "M.5.5h9v9h-9z" }, WindowControlArea::Max).when(nossos, |d| d.on_click(|_, w, _| w.zoom_window())))
            .child(b("fecha", "M.5.5l9 9M9.5.5l-9 9", WindowControlArea::Close).when(nossos, |d| d.on_click(|_, w, cx| if !jogando(cx) { cx.quit() } else { w.minimize_window() })))
    }
}
/// Pedidos que chegam no meio de uma atualização do mapa esperam ela acabar.
trait Depois { fn defer_in_janela(&mut self, p: Value, e: &mut Janela); }
impl Depois for Context<'_, Janela> { fn defer_in_janela(&mut self, p: Value, _: &mut Janela) { let e = self.entity(); self.defer(move |cx| e.update(cx, |e, cx| e.pede(&p, cx))); } }

/// O problema é num ponto do mapa: a ficha dele fecha e o relato abre.
fn m_fecha(e: &mut Janela, cx: &mut Context<Janela>, p: String) { let eu = cx.entity(); let _ = e; cx.defer(move |cx| eu.update(cx, |e, cx| e.abre_relato(Some(relato::De::Ponto(p)), cx))); }

/// A faixa de botões do canto: seis de 46 e o risco entre os grupos.
const LARGURA_BOTOES: f32 = 289.;
struct Jogando(WeakEntity<Janela>);
impl Global for Jogando {}
fn jogando(cx: &App) -> bool { cx.try_global::<Jogando>().and_then(|j| j.0.upgrade()).is_some_and(|e| e.read(cx).app.playing()) }

impl Render for Janela {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        Imagens::quadro(cx);
        let t = tema(cx);
        if let Some(f) = self.foca.take() { w.focus(&f, cx); }
        // Ao trocar de página ou de jogo, a nova aparece aos poucos.
        let surge = (self.surgiu.elapsed().as_secs_f32() / 0.18).min(1.);
        if surge < 1. { w.request_animation_frame(); }
        let corpo = match (self.aba, self.mapas.get(&self.jogo)) {
            _ if self.jogo.is_empty() => div().into_any_element(),
            (Aba::Inicio, _) => self.tela_inicio(w, &t, cx).into_any_element(),
            (Aba::Mapa, _) if self.preparo(&self.jogo) == "pronto" && self.sem_mapa() => self.tela_compila(&t, cx),
            (Aba::Itens | Aba::Missoes, Some(Some(m))) => { let missoes = self.aba == Aba::Missoes; m.clone().update(cx, |m, cx| m.tela_lista(missoes, w, cx)) }
            (Aba::Mapa, Some(Some(m))) => div().size_full().child(m.clone()).into_any_element(),
            _ => { let (erro, texto) = self.app.preparo.get(&self.jogo).map_or((false, String::new()), |p| (p.0 == "erro", p.1.clone())); div().size_full().flex().flex_col().items_center().justify_center().gap_3().text_center().child(div().text_size(px(24.)).font_weight(FontWeight::BOLD).child(tr(if erro { "Não deu para preparar o mapa" } else { "Preparando o mapa" }))).child(div().max_w(px(480.)).text_color(t.suave).child(texto)).into_any_element() }
        };
        let abas = self.abas();
        let dialogo = self.mapas.get(&self.jogo).cloned().flatten().and_then(|m| m.update(cx, |m, cx| m.ficha_aberta(cx)));
        let (rotulo, pode) = self.rotulo_jogar();
        let quem = self.app.jogos.iter().find(|j| j.id == self.jogo).map(|j| &j.view["personagem"]).map(|p| format!("{}{}", p["nome"].as_str().unwrap_or(""), p["ng"].as_i64().filter(|n| *n > 0).map_or(String::new(), |n| format!(", NG+{n}")))).unwrap_or_default();
        let jogo = self.jogo.clone();
        let estreita = w.viewport_size().width < px(760.);
        let nav = div().absolute().bottom(px(22.)).left_0().right_0().flex().justify_center().child(div().occlude().flex().items_center().gap_1().p(px(6.)).rounded(px(26.)).bg(t.flut).border_1().border_color(t.risco).shadow(sombra(&t)).children(abas.into_iter().enumerate().map(|(k, (a, n, d))| { let on = self.aba == a; aba(("aba", k), "", on, &t).flex().items_center().gap_2().rounded(px(20.)).px(px(if estreita { 14. } else { 20. })).py(px(9.)).child(ic(d, 18., if on { t.sobre } else { t.texto })).child(n).on_click(cx.listener(move |e, _, _, cx| e.vai(a, cx))) }))
            .when(self.aba != Aba::Inicio && !estreita, |d| d.child(div().ml_3().mr(px(6.)).text_color(t.suave).child(quem)).child(div().id("joga").px_5().py(px(9.)).rounded(px(20.)).font_weight(FontWeight::SEMIBOLD).map(|b| if pode { b.bg(t.cor).text_color(t.escuro).cursor_pointer().hover(|x| x.opacity(0.9)).on_click(cx.listener(move |e, _, _, cx| e.pede(&json!({ "c": "jogar", "jogo": jogo }), cx))) } else { b.bg(t.s3).text_color(t.suave) }).child(tr(rotulo)))));
        div().relative().size_full().bg(t.fundo).text_color(t.texto).text_size(px(15.)).line_height(relative(1.45)).font_family(tema::fontes().0).track_focus(&self.foco)
            .on_action(cx.listener(|e, _: &Biblioteca, _, cx| e.abre_biblioteca(cx))).on_action(cx.listener(|e, _: &Visual, _, cx| e.abre_visual(cx))).on_action(cx.listener(|e, _: &Busca, _, cx| e.abre_geral(cx))).on_action(cx.listener(|e, _: &Reporta, _, cx| e.abre_relato(None, cx)))
            .on_action(cx.listener(|e, _: &Antes, _, cx| e.anda_na_ordem(-1, cx))).on_action(cx.listener(|e, _: &Depois_, _, cx| e.anda_na_ordem(1, cx))).on_action(cx.listener(|_, _: &Proximo, w, cx| w.focus_next(cx))).on_action(cx.listener(|_, _: &Anterior, w, cx| w.focus_prev(cx))).on_action(cx.listener(|e, _: &Desfaz, _, cx| if e.visuais.cores { e.desfaz_cor(cx) }))
            .on_action(cx.listener(|e, _: &Volta, _, cx| if e.arrasto.take().is_some() { cx.notify() } else if e.busca_geral.aberta { e.fecha_geral(cx) } else if e.relato.aberto { e.fecha_relato(cx) } else if e.visuais.painel { e.visuais.painel = false; cx.notify() } else if e.visuais.cores { e.fecha_cores(cx) } else if e.biblioteca { e.volta_biblioteca(cx) } else if e.compila.aberto { e.compila = Default::default(); cx.notify() } else if e.fecha_dialogo(cx) {} else if e.inicio.ficha.take().is_some() || e.inicio.menu.take().is_some() { cx.notify() } else { cx.propagate() }))
            .child(div().absolute().inset_0().when(surge < 1., |d| d.opacity(surge)).child(corpo)).child(self.alto(w, &t, cx)).when(!self.jogo.is_empty(), |d| d.child(nav)).children(self.ficha(w, &t, cx)).children(dialogo).children(self.dialogo_nitidez(&t, cx)).children(self.painel_visual(w, &t, cx)).children(self.painel_cores(w, &t, cx))
            .when(self.biblioteca, |d| d.child(self.tela_biblioteca(w, cx))).children(self.tela_relato(&t, cx)).children(self.tela_geral(w, &t, cx)).children(self.avisa(&t)).child(self.botoes(w, &t, cx))
    }
}

fn main() {
    #[cfg(not(windows))]
    nucleo::abrir::cerca::se_chamada();
    nucleo::sistema::enxuga();
    idioma_do_sistema();
    let base = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)).unwrap_or_default();
    sozinho(&base);
    // O navegador da janela de antes guardava as coisas dele aqui.
    let velho = base.join("dados/webview");
    std::thread::spawn(move || std::fs::remove_dir_all(velho));
    let app = Nucleo::new(&base).unwrap_or_else(|e| fatal(&e));
    gpui_platform::application().run(move |cx: &mut App| {
        tema::acha_fontes(&cx.text_system().all_font_names());
        cx.set_global(Imagens::default());
        cx.set_global(Tema::de(&Value::Null, false, "#8ab4ff"));
        entrada::teclas(cx);
        cx.bind_keys([KeyBinding::new("ctrl-b", Biblioteca, None), KeyBinding::new("ctrl-t", Visual, None), KeyBinding::new("ctrl-z", Desfaz, None), KeyBinding::new("ctrl-k", Busca, None), KeyBinding::new("ctrl-r", Reporta, None), KeyBinding::new("ctrl-left", Antes, None), KeyBinding::new("ctrl-right", Depois_, None), KeyBinding::new("tab", Proximo, None), KeyBinding::new("shift-tab", Anterior, None), KeyBinding::new("escape", Volta, None)]);
        cx.on_window_closed(|cx, _| if cx.windows().is_empty() { cx.quit() }).detach();
        let o = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1240.), px(860.)), cx))), window_min_size: Some(size(px(420.), px(480.))),
            titlebar: Some(TitlebarOptions { title: Some("Bittraker".into()), appears_transparent: true, traffic_light_position: None }), window_decorations: Some(WindowDecorations::Client), app_id: Some("bittraker".into()), ..Default::default()
        };
        cx.open_window(o, |w, cx| {
            // Fechar durante o jogo só minimiza: é o Bittraker que alimenta o overlay.
            w.on_window_should_close(cx, |w, cx| { if jogando(cx) { w.minimize_window(); false } else { true } });
            let e = cx.new(|cx| Janela::nova(app, w, cx));
            cx.set_global(Jogando(e.downgrade()));
            e
        }).detach_and_log_err(cx);
        cx.activate(true);
    });
}
#[cfg(test)]
mod testes {
    #[test]
    fn mesma_versao() { assert_eq!(env!("CARGO_PKG_VERSION"), nucleo::modulos::VERSAO); }
}
