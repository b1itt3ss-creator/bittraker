//! O painel Visual (modo, layout e idioma) e o de personalizar cores, que muda tudo na hora.
//! Cada modo guarda as suas cores, e só o que a pessoa mexeu é guardado; o resto segue o `tema.rs`.
use crate::Janela;
use crate::entrada::{Entrada, Mudou};
use crate::pecas::*;
use crate::perfil::cor;
use crate::tema::{Tema, contraste, de_hsv, h, hexa, hsv, mescla, opacidade, padrao};
use gpui::{prelude::*, *};
use idioma::{tf, tr};
use serde_json::{Value, json};
use std::time::Instant;

pub const VISUAL: &str = "M4 5h16v6H4zM4 15h7v4H4zM15 15h5v4h-5z";
pub const PINCEL: &str = "M12 3a9 9 0 1 0 0 18c1.500 0 2-1 1.500-2.200-.6-1.500.3-2.800 2-2.800H18a3 3 0 0 0 3-3.300C20.600 7 16.800 3 12 3zM7.500 11v.01M10.500 7.500v.01M15 7.500v.01";
const VOLTAR: &str = "M4 5v5h5M4.500 10a8 8 0 1 1-.5 4";
pub const MODOS: [(&str, &str); 3] = [("escuro", "Escuro"), ("claro", "Claro"), ("auto", "Automático")];
pub const LAYOUTS: [(&str, &str, &str); 4] = [("palco", "Palco", "Arte em tela cheia e estantes"), ("moldura", "Moldura", "Arte num quadro, cor dela ao fundo"), ("mural", "Mural", "Tudo à vista, sem correr para o lado"), ("lateral", "Lateral", "Arte fixa de um lado, estantes do outro")];
const IDIOMAS: [(&str, &str); 3] = [("auto", if cfg!(windows) { "Automático (do Windows)" } else { "Automático (do sistema)" }), ("pt", "Português"), ("en", "English")];
/// Uma parte das cores: a chave, o nome e o que ela pinta.
type Parte = (&'static str, &'static [(&'static str, &'static str, &'static str)]);
const CAMPOS: [Parte; 3] = [
    ("Página", &[("destaque", "Destaque", "Barras, chaves e avisos"), ("fundo", "Fundo", "Atrás de tudo"), ("cartao", "Cartões", "Itens e coleções"), ("botao", "Botão principal", "Jogar e a aba aberta")]),
    ("Vidro", &[("vidro", "Cor do vidro", "Barra, painéis e botões"), ("opacidade", "Opacidade", "")]),
    ("Textos", &[("texto", "Texto", "Títulos e nomes"), ("suave", "Texto secundário", "Lugares, contagens e dicas")]),
];
/// Paletas prontas: destaque, fundo, vidro, opacidade, cartões, botão, texto e texto secundário.
type Pronta = (&'static str, &'static [(&'static str, &'static str)], Option<u64>);
const ESCURAS: [Pronta; 8] = [("Preto", &[], None), ("Grafite", &[("fundo", "#0c0d11"), ("vidro", "#1b1d25"), ("cartao", "#20232c")], Some(78)),
    ("Meia-noite", &[("destaque", "#7db2ff"), ("fundo", "#060b18"), ("vidro", "#0a1530"), ("cartao", "#101d3d"), ("texto", "#eef3ff"), ("suave", "#a9b8d8")], Some(66)), ("Vinho", &[("destaque", "#ff8fa3"), ("fundo", "#12060a"), ("vidro", "#240a12"), ("cartao", "#2c0f19"), ("texto", "#fff1f3"), ("suave", "#d3b3bb")], Some(66)),
    ("Floresta", &[("destaque", "#8fd6a0"), ("fundo", "#06100a"), ("vidro", "#0b1f14"), ("cartao", "#12291b"), ("texto", "#effaf2"), ("suave", "#aac4b2")], Some(66)), ("Ametista", &[("destaque", "#c3a2ff"), ("fundo", "#0c0715"), ("vidro", "#190d2e"), ("cartao", "#23143f"), ("texto", "#f6f1ff"), ("suave", "#bfb1d8")], Some(66)),
    ("Brasa", &[("destaque", "#ffb066"), ("fundo", "#100a06"), ("vidro", "#21130a"), ("cartao", "#2b1a0f"), ("texto", "#fff5ec"), ("suave", "#d2bba8")], Some(66)), ("Contraste", &[("destaque", "#ffe14d"), ("fundo", "#000000"), ("vidro", "#000000"), ("cartao", "#161616"), ("texto", "#ffffff"), ("suave", "#e2e2e2")], Some(94))];
const CLARAS: [Pronta; 6] = [("Padrão", &[], None), ("Papel", &[("destaque", "#b9772f"), ("fundo", "#f6f0e4"), ("vidro", "#fffaf0"), ("cartao", "#fffdf8"), ("botao", "#3a2c1c"), ("texto", "#2a2118"), ("suave", "#6b5d4c")], None),
    ("Gelo", &[("destaque", "#3b82c4"), ("fundo", "#eef4fa"), ("vidro", "#ffffff"), ("cartao", "#ffffff"), ("botao", "#17406b"), ("texto", "#122033"), ("suave", "#4f6076")], None), ("Rosa", &[("destaque", "#d0567f"), ("fundo", "#fbeff3"), ("vidro", "#fff8fa"), ("cartao", "#ffffff"), ("botao", "#8c2f50"), ("texto", "#331620"), ("suave", "#7a5461")], None),
    ("Menta", &[("destaque", "#2f9e74"), ("fundo", "#ecf7f1"), ("vidro", "#f9fffc"), ("cartao", "#ffffff"), ("botao", "#1d5c44"), ("texto", "#10281e"), ("suave", "#4b6a5d")], None), ("Lavanda", &[("destaque", "#7c5fd0"), ("fundo", "#f3f0fb"), ("vidro", "#fcfaff"), ("cartao", "#ffffff"), ("botao", "#46318c"), ("texto", "#211a38"), ("suave", "#5f5680")], None)];
fn pronta(p: &Pronta) -> Value { let mut v: Value = p.1.iter().map(|(k, c)| (k.to_string(), json!(c))).collect::<serde_json::Map<_, _>>().into(); if let Some(o) = p.2 { v["opacidade"] = o.into(); } v }
/// O que foi escrito num campo de cor, se já é uma cor: `#abc` ou `#aabbcc`, com ou sem o `#`.
fn lida(t: &str) -> Option<String> {
    let t = t.trim().trim_start_matches('#').to_lowercase();
    if !t.bytes().all(|b| b.is_ascii_hexdigit()) { return None }
    match t.len() { 6 => Some(format!("#{t}")), 3 => Some(t.chars().fold("#".into(), |r, c| format!("{r}{c}{c}"))), _ => None }
}

/// O que os dois painéis lembram.
pub struct Visuais {
    pub painel: bool, pub cores: bool, /** O outro modo, à mostra só enquanto o painel das cores está aberto. */ prova: Option<bool>, /** Para desfazer: o modo e as cores de antes. */ pilha: Vec<(bool, Value)>, /** O controle que está sendo arrastado: conta como uma mudança só. */ gesto: Option<&'static str>, pega: Option<&'static str>, /** Falta guardar. */ suja: bool,
    /** O campo com o seletor de cor aberto e a cor nele: matiz, saturação e brilho. */ seletor: Option<(&'static str, [f32; 3])>, campos: Vec<(&'static str, Entity<Entrada>)>, nome: Entity<Entrada>, escrevendo: Option<&'static str>, ocupado: bool, /** Quando um clique fora fechou o painel: o do botão que o abre não pode abrir de novo. */ pub solto: Option<Instant>,
}
impl Visuais {
    pub fn novo(cx: &mut Context<Janela>) -> Self {
        let nome = cx.new(|cx| { let mut e = Entrada::nova(tr("Nome da sua paleta"), None, 24, cx); e.alto = 36.; e });
        cx.subscribe(&nome, |e: &mut Janela, _, m: &Mudou, cx| if matches!(m, Mudou::Enter) { e.salva_paleta(cx) }).detach();
        let campos = CAMPOS.iter().flat_map(|c| c.1).filter(|c| c.0 != "opacidade").map(|&(k, ..)| {
            let e = cx.new(|cx| { let mut e = Entrada::nova("", None, 7, cx); e.alto = 34.; e });
            cx.subscribe(&e, move |j: &mut Janela, c, m: &Mudou, cx| {
                let t = c.read(cx).texto.clone();
                let x = lida(&t);
                match m {
                    Mudou::Texto => { j.visuais.escrevendo = Some(k); if let Some(x) = x.clone().filter(|_| t.trim().trim_start_matches('#').len() == 6) { j.muda_cor(k, Some(x.into()), cx); } c.update(cx, |c, _| c.ruim = x.is_none()); }
                    Mudou::Enter => { if let Some(x) = x { j.muda_cor(k, Some(x.into()), cx); } j.acaba_campo(cx); }
                }
                cx.notify();
            }).detach();
            (k, e)
        }).collect();
        Visuais { painel: false, cores: false, prova: None, pilha: vec![], gesto: None, pega: None, suja: false, seletor: None, campos, nome, escrevendo: None, ocupado: false, solto: None }
    }
}

impl Janela {
    /// O modo à mostra agora.
    pub fn claro(&self) -> bool { self.visuais.prova.unwrap_or(self.app.visual.claro) }
    fn minhas(&self) -> Value { self.app.visual.cores[if self.claro() { "claro" } else { "escuro" }].clone() }
    fn valor(&self, k: &str) -> Rgba { let c = self.minhas(); c[k].as_str().map_or_else(|| cor(&if k == "destaque" { self.cor_do_jogo() } else { padrao(self.claro(), k).into() }), cor) }
    fn opaco(&self) -> u64 { self.minhas()["opacidade"].as_u64().unwrap_or(opacidade(self.claro())) }
    /// Guarda o que foi escolhido, no máximo algumas vezes por segundo.
    pub fn guarda_visual(&mut self, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.visuais.suja) { return }
        let mut v = serde_json::to_value(&self.app.visual).unwrap_or_default();
        v["c"] = "visual".into();
        self.pede(&v, cx);
    }
    /// No automático, quem diz se é claro é o Windows.
    pub fn confere_modo(&mut self, cx: &mut Context<Self>) {
        let v = &mut self.app.visual;
        let claro = match v.modo.as_str() { "auto" => matches!(cx.window_appearance(), WindowAppearance::Light | WindowAppearance::VibrantLight), m => m == "claro" };
        if v.claro != claro { v.claro = claro; self.visuais.suja = true; self.pinta(cx); self.guarda_visual(cx); }
    }
    pub fn escolhe_modo(&mut self, m: &str, cx: &mut Context<Self>) { self.visuais.prova = None; self.app.visual.modo = m.into(); self.visuais.suja = true; self.confere_modo(cx); self.pinta(cx); cx.notify(); }
    pub fn escolhe_layout(&mut self, l: &str, cx: &mut Context<Self>) { if self.app.visual.layout == l { return } self.app.visual.layout = l.into(); self.visuais.suja = true; self.inicio.rola.set_offset(Point::default()); self.inicio.trilhos = Default::default(); self.surge(); cx.notify(); }
    fn escolhe_idioma(&mut self, k: &str, cx: &mut Context<Self>) {
        if self.app.idioma == k { return }
        self.guarda_visual(cx);
        if !self.app.troca_idioma(k) { self.visuais.ocupado = true; return cx.notify() }
        self.mapas.clear(); self.progresso.clear(); self.onde.clear();
        self.busca.update(cx, |b, _| b.dica = tr("Buscar conquista").into());
        self.visuais.nome.update(cx, |b, _| b.dica = tr("Nome da sua paleta").into());
        self.recebe(vec![nucleo::app::Saida::Estado], cx);
    }

    fn poe_cores(&mut self, novo: Value, claro: bool, lembra: bool, cx: &mut Context<Self>) {
        let m = if claro { "claro" } else { "escuro" };
        let antes = std::mem::replace(&mut self.app.visual.cores[m], novo);
        if lembra { let p = &mut self.visuais.pilha; p.push((claro, antes)); if p.len() > 60 { p.remove(0); } }
        self.visuais.suja = true;
        self.pinta(cx);
        self.mostra_campos(cx);
        cx.notify();
    }
    /// Arrastar um controle conta como uma mudança só na hora de desfazer.
    fn muda_cor(&mut self, k: &'static str, x: Option<Value>, cx: &mut Context<Self>) {
        let mut n = self.minhas();
        match x { Some(x) => n[k] = x, None => { n.as_object_mut().map(|n| n.remove(k)); } }
        let lembra = self.visuais.gesto != Some(k);
        self.visuais.gesto = Some(k);
        self.poe_cores(n, self.claro(), lembra, cx);
    }
    fn poe_paleta(&mut self, c: Value, cx: &mut Context<Self>) { self.visuais.gesto = None; self.visuais.seletor = None; self.acaba_campo(cx); self.poe_cores(c, self.claro(), true, cx); }
    pub fn desfaz_cor(&mut self, cx: &mut Context<Self>) { let Some((claro, c)) = self.visuais.pilha.pop() else { return }; self.visuais.gesto = None; self.visuais.seletor = None; if claro != self.claro() { self.mostra_modo(claro, cx); } self.poe_cores(c, claro, false, cx); }
    fn mostra_modo(&mut self, claro: bool, cx: &mut Context<Self>) { self.visuais.prova = Some(claro); self.visuais.gesto = None; self.visuais.seletor = None; self.pinta(cx); self.acaba_campo(cx); cx.notify(); }
    fn acaba_campo(&mut self, cx: &mut Context<Self>) { self.visuais.escrevendo = None; self.visuais.gesto = None; self.mostra_campos(cx); }
    fn mostra_campos(&mut self, cx: &mut Context<Self>) {
        for (k, e) in self.visuais.campos.clone() { if self.visuais.escrevendo == Some(k) { continue } let x = hexa(self.valor(k)); e.update(cx, |e, cx| { e.ruim = false; if e.texto != x { e.poe(&x, cx) } }); }
    }
    fn salva_paleta(&mut self, cx: &mut Context<Self>) {
        let (nome, modo, cores) = (self.visuais.nome.read(cx).texto.trim().to_string(), if self.claro() { "claro" } else { "escuro" }, self.minhas());
        if nome.is_empty() { return }
        let l = &mut self.app.visual.paletas;
        l.retain(|p| p["modo"] != modo || p["nome"] != nome.as_str());
        l.push(json!({ "nome": nome, "modo": modo, "cores": cores }));
        if l.len() > 24 { l.remove(0); }
        self.visuais.suja = true;
        self.visuais.nome.update(cx, |e, cx| e.poe("", cx));
        cx.notify();
    }
    pub fn abre_visual(&mut self, cx: &mut Context<Self>) { if self.visuais.solto.take().is_some_and(|t| t.elapsed().as_millis() < 500) { return } self.visuais.painel ^= true; self.visuais.ocupado = false; cx.notify(); }
    pub fn abre_cores(&mut self, cx: &mut Context<Self>) { if self.visuais.cores { return self.fecha_cores(cx) } self.visuais.painel = false; self.visuais.cores = true; self.acaba_campo(cx); cx.notify(); }
    pub fn fecha_cores(&mut self, cx: &mut Context<Self>) { let v = &mut self.visuais; v.cores = false; v.seletor = None; v.gesto = None; v.escrevendo = None; if v.prova.take().is_some() { self.pinta(cx); } cx.notify(); }

    pub fn painel_visual(&self, w: &Window, t: &Tema, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.visuais.painel { return None }
        let v = &self.app.visual;
        let janela = w.viewport_size();
        let estreita = janela.width.as_f32() < 760.;
        let largo = (janela.width.as_f32() - 32.).min(980.);
        let n = if estreita { 2. } else { 4. };
        let cada = (largo - 46. - 12. * (n - 1.)) / n;
        let grupo = || div().flex().gap_1().p_1().rounded(px(20.)).bg(t.s2);
        let modos = grupo().children(MODOS.iter().enumerate().map(|(k, (m, n))| aba(("modo", k), tr(n), v.modo == *m, t).rounded(px(16.)).on_click(cx.listener(move |e, _, _, cx| e.escolhe_modo(m, cx)))));
        let s2 = t.s2;
        let layouts = LAYOUTS.iter().enumerate().map(|(k, (id, n, d))| {
            let (l, on) = (cada - 16., v.layout == *id);
            let mut m = div().relative().w(px(l)).h(px(l * 9. / 16.)).rounded(px(13.)).overflow_hidden().bg(t.fundo);
            // O corte da moldura é reto: o que encosta num canto dela leva a mesma curva.
            for (c, x, y, w, a, r) in desenho(id, t) { let e = l / 160.; m = m.child(div().absolute().left(px(x * e)).top(px(y * e)).w(px(w * e)).h(px(a * e)).map(|d| { let (e0, d0, c0, b0) = (x <= 0., x + w >= 160., y <= 0., y + a >= 90.); let q = |encosta| px(if encosta { 13. } else { r * e }); d.rounded_tl(q(e0 && c0)).rounded_tr(q(d0 && c0)).rounded_bl(q(e0 && b0)).rounded_br(q(d0 && b0)) }).bg(c)); }
            div().id(("layout", k)).w(px(cada)).p_2().pb_3().rounded(px(20.)).cursor_pointer().hover(move |x| x.bg(s2)).tab_index(0)
                .child(div().relative().mb(px(10.)).child(m).child(div().absolute().inset(px(if on { -3. } else { 0. })).rounded(px(if on { 16. } else { 13. })).map(|d| if on { d.border_3().border_color(t.forte) } else { d.border_1().border_color(t.risco) })))
                .child(div().px_1().font_weight(FontWeight::BOLD).child(tr(n))).child(div().px_1().text_size(px(13.5)).line_height(relative(1.35)).text_color(t.suave).child(tr(d)))
                .on_click(cx.listener(move |e, _, _, cx| e.escolhe_layout(id, cx)))
        }).collect::<Vec<_>>();
        let idiomas = grupo().children(IDIOMAS.iter().enumerate().map(|(k, (i, n))| aba(("idioma", k), tr(n), self.app.idioma == *i, t).rounded(px(16.)).on_click(cx.listener(move |e, _, _, cx| e.escolhe_idioma(i, cx)))));
        let nota = |x: &'static str| div().text_size(px(13.5)).text_color(t.suave).child(tr(x));
        Some(deferred(div().id("visual").occlude().absolute().bottom(px(24.)).left(px((janela.width.as_f32() - largo) / 2.)).w(px(largo)).max_h(relative(0.85)).overflow_y_scroll().pt(px(18.)).px(px(22.)).pb_5().rounded(px(28.)).bg(t.papel).text_color(t.texto).border_1().border_color(t.risco).shadow(sombra(t))
            .on_mouse_down_out(cx.listener(|e, _, _, cx| { e.visuais.painel = false; e.visuais.solto = Some(Instant::now()); cx.notify() }))
            .child(div().flex().flex_wrap().items_center().gap_x(px(18.)).gap_y_2().mb_4().child(div().text_size(px(21.)).font_weight(FontWeight::BOLD).child(tr("Visual"))).child(modos).child(div().flex_1().min_w_0().when(!estreita, |d| d.child(nota("Claro e escuro valem também no overlay do jogo."))))
                .child(botao("abre-cores", "", false, t).child(ic(PINCEL, 20., t.texto)).child(tr("Personalizar cores")).on_click(cx.listener(|e, _, _, cx| e.abre_cores(cx)))).child(redondo("fecha-visual", X, 36., t).on_click(cx.listener(|e, _, _, cx| { e.visuais.painel = false; cx.notify() }))))
            .child(div().flex().flex_wrap().gap_3().children(layouts))
            .child(div().flex().flex_wrap().items_center().gap_x_4().gap_y_2().mt_4().child(div().font_weight(FontWeight::BOLD).child(tr("Idioma"))).child(idiomas).child(nota(if self.visuais.ocupado { "Feche o jogo para trocar o idioma." } else { "Trocar o idioma relê os nomes do jogo e leva um ou dois minutos." })))
        ).with_priority(4).into_any_element())
    }

    /// Um lugar em que se arrasta: `f` recebe onde o dedo está, de 0 a 1 em cada eixo.
    fn arraste(&self, k: &'static str, cx: &mut Context<Self>, f: impl Fn(&mut Janela, f32, f32, &mut Context<Janela>) + Clone + 'static) -> AnyElement {
        let eu = cx.entity();
        canvas(|b, w, _| w.insert_hitbox(b, HitboxBehavior::Normal), move |b, hit, w, _| {
            w.set_cursor_style(CursorStyle::PointingHand, &hit);
            let poe = move |eu: &Entity<Janela>, p: Point<Pixels>, cx: &mut App| { let (x, y) = (((p.x - b.left()) / b.size.width).clamp(0., 1.), ((p.y - b.top()) / b.size.height).clamp(0., 1.)); eu.update(cx, |e, cx| f(e, x, y, cx)) };
            let (e, p) = (eu.clone(), poe.clone());
            w.on_mouse_event(move |m: &MouseDownEvent, fase, w, cx| if fase.bubble() && m.button == MouseButton::Left && hit.is_hovered(w) { e.update(cx, |e, _| { e.visuais.pega = Some(k); e.visuais.gesto = None; e.visuais.escrevendo = None }); p(&e, m.position, cx); });
            let e = eu.clone();
            w.on_mouse_event(move |m: &MouseMoveEvent, fase, _, cx| if fase.capture() && e.read(cx).visuais.pega == Some(k) { poe(&e, m.position, cx); });
            w.on_mouse_event(move |_: &MouseUpEvent, fase, _, cx| if fase.capture() && eu.read(cx).visuais.pega == Some(k) { eu.update(cx, |e, _| { e.visuais.pega = None; e.visuais.gesto = None }); });
        }).absolute().inset_0().into_any_element()
    }
    fn seletor(&self, k: &'static str, [m, s, b]: [f32; 3], t: &Tema, cx: &mut Context<Self>) -> AnyElement {
        let bola = |x: f32, y: f32| div().absolute().left(relative(x)).top(relative(y)).ml(px(-8.)).mt(px(-8.)).size(px(16.)).rounded_full().border_3().border_color(h(0xffffffff)).shadow(vec![BoxShadow { color: h(0x000000aa), offset: point(px(0.), px(0.)), blur_radius: px(3.), spread_radius: px(0.), inset: false }]);
        let poe = |e: &mut Janela, k, c: [f32; 3], cx: &mut Context<Janela>| { e.visuais.seletor = Some((k, c)); e.muda_cor(k, Some(hexa(de_hsv(c)).into()), cx) };
        let area = self.arraste("area", cx, move |e, x, y, cx| if let Some((k, [m, ..])) = e.visuais.seletor { poe(e, k, [m, x, 1. - y], cx) });
        let faixa = self.arraste("matiz", cx, move |e, x, _, cx| if let Some((k, [_, s, b])) = e.visuais.seletor { poe(e, k, [x * 359.9, s, b], cx) });
        let cheio = |m: f32| Hsla::from(de_hsv([m, 1., 1.]));
        deferred(anchored().snap_to_window_with_margin(px(12.)).anchor(Anchor::TopRight).offset(point(px(36.), px(44.))).child(div().id(("seletor", k.len())).occlude().w(px(248.)).p(px(14.)).rounded(px(20.)).bg(t.papel).border_1().border_color(t.risco).shadow(sombra(t)).flex().flex_col().gap(px(14.))
            .child(div().relative().h(px(150.)).rounded(px(10.)).bg(cheio(m)).child(div().absolute().inset_0().rounded(px(10.)).bg(linear_gradient(90., linear_color_stop(h(0xffffffff), 0.), linear_color_stop(h(0xffffff00), 1.)))).child(div().absolute().inset_0().rounded(px(10.)).bg(linear_gradient(180., linear_color_stop(h(0x00000000), 0.), linear_color_stop(h(0x000000ff), 1.)))).child(bola(s, 1. - b).bg(Hsla::from(de_hsv([m, s, b])))).child(area))
            .child(div().relative().h(px(16.)).flex().children((0..6).map(|i| div().flex_1().h_full().when(i == 0, |d| d.rounded_l(px(8.))).when(i == 5, |d| d.rounded_r(px(8.))).bg(linear_gradient(90., linear_color_stop(cheio(i as f32 * 60.), 0.), linear_color_stop(cheio(i as f32 * 60. + 59.9), 1.))))).child(bola(m / 360., 0.5).bg(cheio(m))).child(faixa))
            .on_mouse_down_out(cx.listener(|e, _, _, cx| { e.visuais.seletor = None; e.visuais.solto = Some(Instant::now()); cx.notify() })))).with_priority(6).into_any_element()
    }
    fn campo(&self, (k, nome, sub): (&'static str, &'static str, &'static str), minhas: &Value, t: &Tema, cx: &mut Context<Self>) -> Div {
        let mexida = !minhas[k].is_null();
        let volta = div().size(px(28.)).when(mexida, |d| d.child(redondo(SharedString::from(format!("volta-{k}")), VOLTAR, 28., t).on_click(cx.listener(move |e, _, _, cx| { e.visuais.escrevendo = None; e.visuais.gesto = None; e.visuais.seletor = None; e.muda_cor(k, None, cx); e.visuais.gesto = None }))));
        let linha = div().flex().items_center().gap_2().min_h(px(48.)).child(div().flex_1().min_w_0().line_height(relative(1.3)).child(div().font_weight(FontWeight::SEMIBOLD).child(tr(nome))).when(!sub.is_empty(), |d| d.child(div().text_size(px(12.5)).text_color(t.suave).whitespace_nowrap().child(tr(sub))))).child(volta);
        if k == "opacidade" {
            let (o, f) = (self.opaco(), self.opaco() as f32 / 100.);
            let barra = div().relative().flex_none().w(px(140.)).h(px(22.)).child(div().absolute().left_0().right_0().top(px(8.)).h(px(6.)).rounded(px(3.)).bg(t.trilha).child(div().h_full().w(relative(f)).rounded(px(3.)).bg(t.forte))).child(div().absolute().left(px(f * 124.)).top(px(3.)).size(px(16.)).rounded_full().bg(t.forte)).child(self.arraste("opacidade", cx, |e, x, _, cx| { let o = (x * 100.).round() as u64; if o != e.opaco() || e.minhas()["opacidade"].is_null() { e.muda_cor("opacidade", Some(o.into()), cx) } }));
            return linha.child(barra).child(div().w(px(46.)).text_right().child(format!("{o}%")));
        }
        let c = self.valor(k);
        let campo = self.visuais.campos.iter().find(|x| x.0 == k).map(|x| div().w(px(92.)).child(x.1.clone()));
        let aberto = self.visuais.seletor.filter(|s| s.0 == k).map(|s| self.seletor(k, s.1, t, cx));
        linha.children(campo).child(div().id(k).relative().flex_none().size(px(36.)).rounded_full().bg(Hsla::from(c)).border_1().border_color(t.trilha).cursor_pointer().tab_index(0).children(aberto).on_click(cx.listener(move |e, _, _, cx| { if e.visuais.solto.take().is_some_and(|t| t.elapsed().as_millis() < 500) { return } e.acaba_campo(cx); e.visuais.seletor = if e.visuais.seletor.is_some_and(|s| s.0 == k) { None } else { Some((k, hsv(e.valor(k)))) }; cx.notify() })))
    }
    pub fn painel_cores(&mut self, w: &Window, t: &Tema, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.visuais.cores { return None }
        // Saiu do campo com uma cor pela metade: ele volta a mostrar a que vale.
        if let Some(k) = self.visuais.escrevendo { if !self.visuais.campos.iter().any(|x| x.0 == k && x.1.focus_handle(cx).is_focused(w)) { self.acaba_campo(cx); } }
        let (claro, minhas) = (self.claro(), self.minhas());
        let modo = if claro { "claro" } else { "escuro" };
        let titulo = |x: &'static str| div().text_size(px(14.)).font_weight(FontWeight::BOLD).text_color(t.suave).mt(px(22.)).mb_2().child(tr(x));
        let abas = div().flex().gap_1().p_1().rounded(px(20.)).bg(t.s2).children([(false, "Modo escuro"), (true, "Modo claro")].into_iter().map(|(c, n)| aba(("cor-modo", c as usize), tr(n), c == claro, t).rounded(px(16.)).flex_1().text_center().on_click(cx.listener(move |e, _, _, cx| e.mostra_modo(c, cx)))));
        let estreita = w.viewport_size().width.as_f32() < 760.;
        let largo = (w.viewport_size().width.as_f32() - 32.).min(400.);
        let cada = (largo - 46. - 24.) / 4.;
        let doj = self.cor_do_jogo();
        let prontas: &[Pronta] = if claro { &CLARAS } else { &ESCURAS };
        let todas: Vec<(String, Value, Option<usize>)> = prontas.iter().map(|p| (tr(p.0).to_string(), pronta(p), None)).chain(self.app.visual.paletas.iter().enumerate().filter(|(_, p)| p["modo"] == modo).map(|(i, p)| (p["nome"].as_str().unwrap_or("").to_string(), p["cores"].clone(), Some(i)))).collect();
        let (s2, forte) = (t.s2, t.forte);
        let paletas = div().flex().flex_wrap().gap_2().children(todas.into_iter().enumerate().map(|(k, (nome, c, minha))| {
            let de = |x: &str| Hsla::from(cor(c[x].as_str().unwrap_or(if x == "destaque" { &doj } else { padrao(claro, x) })));
            // O desfoque do vidro não existe nesta janela: não conta na comparação.
            let mut limpa = c.clone(); if let Some(m) = limpa.as_object_mut() { m.remove("desfoque"); }
            let mut atual = minhas.clone(); if let Some(m) = atual.as_object_mut() { m.remove("desfoque"); }
            let ponto = |c: Hsla| div().size(px(14.)).rounded_full().bg(c).border_1().border_color(h(0x88888866));
            let on = limpa == atual;
            let amostra = div().flex().gap(px(5.)).items_center().justify_center().h(px(44.)).rounded(px(11.)).bg(de("fundo")).map(|d| if on { d.border_2().border_color(forte) } else { d.border_1().border_color(t.risco) }).child(ponto(de("cartao"))).child(ponto(de("destaque"))).child(ponto(de("texto")));
            div().relative().w(px(cada)).child(div().id(("paleta", k)).p_1().pb_2().rounded(px(14.)).cursor_pointer().hover(move |x| x.bg(s2)).tab_index(0).child(amostra).child(div().mt(px(6.)).text_size(px(12.5)).text_center().truncate().child(nome)).on_click(cx.listener(move |e, _, _, cx| e.poe_paleta(c.clone(), cx))))
                .children(minha.map(|i| div().absolute().top_0().right_0().rounded_full().bg(t.papel).child(redondo(("apaga-paleta", i), X, 22., t).on_click(cx.listener(move |e, _, _, cx| { if i < e.app.visual.paletas.len() { e.app.visual.paletas.remove(i); } e.visuais.suja = true; cx.notify() })))))
        }));
        let nova = div().flex().items_center().gap_2().mt_3().child(div().flex_1().child(self.visuais.nome.clone())).child(botao("salva-paleta", tr("Salvar"), false, t).on_click(cx.listener(|e, _, _, cx| e.salva_paleta(cx))));
        let mut corpo = div().id("corpo-cores").flex_1().min_h_0().overflow_y_scroll().px(px(22.)).pb(px(18.)).child(abas).child(titulo("Paletas")).child(paletas).child(nova);
        for (n, l) in CAMPOS { corpo = corpo.child(titulo(n)); for (i, c) in l.iter().enumerate() { corpo = corpo.child(self.campo(*c, &minhas, t, cx).when(i > 0, |d| d.border_t_1().border_color(t.risco))); } }
        // O texto precisa ser lido em cima de tudo o que fica atrás dele.
        let bases = self.bases();
        let (texto, suave) = (self.valor("texto"), self.valor("suave"));
        let ruins: Vec<&str> = ["fundo", "vidro", "cartões"].into_iter().zip(bases).filter(|(_, b)| contraste(texto, *b) < 4.5 || contraste(suave, *b) < 3.).map(|x| tr(x.0)).collect();
        if let Some((fim, l)) = ruins.split_last() {
            let quais = if l.is_empty() { fim.to_string() } else { tf!("{} e {}", l.join(", "), fim) };
            corpo = corpo.child(aviso(tf!("Texto difícil de ler: {}.", quais), t).mt_4().child(botao("arruma-texto", tr("Ajustar textos"), false, t).on_click(cx.listener(|e, _, _, cx| e.arruma_textos(cx)))));
        }
        let no_jogo = self.app.visual.no_jogo;
        corpo = corpo.child(chave("cores-jogo", tr("Usar também no overlay do jogo"), no_jogo, t).mt_5().on_click(cx.listener(|e, _, _, cx| { e.app.visual.no_jogo ^= true; e.visuais.suja = true; cx.notify() })));
        let (tem, mexeu) = (!self.visuais.pilha.is_empty(), minhas.as_object().is_some_and(|m| !m.is_empty()));
        let pe = div().flex().gap_2().px(px(22.)).pt(px(14.)).pb(px(18.)).border_t_1().border_color(t.risco)
            .child(botao("desfaz-cor", tr("Desfazer"), false, t).flex_1().when(!tem, |b| b.opacity(0.5)).on_click(cx.listener(|e, _, _, cx| e.desfaz_cor(cx)))).child(botao("padrao-cor", tr("Voltar ao padrão"), false, t).flex_1().when(!mexeu, |b| b.opacity(0.5)).on_click(cx.listener(move |e, _, _, cx| if mexeu { e.poe_paleta(json!({}), cx) })));
        Some(deferred(div().occlude().absolute().right(px(if estreita { 16. } else { 24. })).bottom(px(if estreita { 16. } else { 24. })).map(|d| if estreita { d.h(relative(0.6)) } else { d.top(px(84.)) }).w(px(largo)).flex().flex_col().rounded(px(28.)).bg(t.papel).text_color(t.texto).border_1().border_color(t.risco).shadow(sombra(t))
            .child(div().flex().items_center().justify_between().pt(px(18.)).pb_3().pl(px(22.)).pr(px(18.)).child(div().text_size(px(21.)).font_weight(FontWeight::BOLD).child(tr("Personalizar cores"))).child(redondo("fecha-cores", X, 36., t).on_click(cx.listener(|e, _, _, cx| e.fecha_cores(cx))))).child(corpo).child(pe)).with_priority(4).into_any_element())
    }
    fn bases(&self) -> [Rgba; 3] { let f = self.valor("fundo"); [f, mescla(self.valor("vidro"), f, self.opaco() as f32 / 100.), self.valor("cartao")] }
    fn arruma_textos(&mut self, cx: &mut Context<Self>) {
        let bases = self.bases();
        let pior = |c: &str| bases.iter().map(|b| contraste(cor(c), *b)).fold(f32::MAX, f32::min);
        let t = if pior("#f3f4f7") >= pior("#16171b") { "#f3f4f7" } else { "#16171b" };
        let mut n = self.minhas();
        n["texto"] = t.into();
        n["suave"] = hexa(mescla(cor(t), self.valor("fundo"), 0.78)).into();
        self.poe_paleta(n, cx);
    }
}
/// A miniatura de um layout, em 160 × 90: cor, lugar, tamanho e canto.
fn desenho(id: &str, t: &Tema) -> Vec<(Hsla, f32, f32, f32, f32, f32)> {
    let (arte, p, b) = (h(0x4a5164ff), Hsla::from(mescla(t.texto.into(), t.fundo.into(), 0.26)), h(0xffffffff));
    let mut l = vec![];
    let mut poe = |c: Hsla, x: f32, y: f32, w: f32, a: f32, r: f32| l.push((c, x, y, w, a, r));
    match id {
        "palco" => { poe(arte, 0., 0., 160., 52., 0.); poe(t.cor, 112., 9., 20., 20., 10.); poe(b, 12., 16., 48., 8., 2.); poe(b, 12., 30., 24., 8., 4.); for x in [12., 46., 80., 114.] { poe(p, x, 59., 30., 23., 4.); } }
        "moldura" => { poe(t.cor.opacity(0.3), 0., 0., 160., 90., 0.); poe(arte, 10., 8., 140., 40., 8.); poe(t.cor, 116., 17., 18., 18., 9.); poe(b, 20., 18., 40., 7., 2.); poe(b, 20., 31., 22., 7., 3.); poe(p, 10., 54., 140., 28., 8.); for x in [18., 46., 74., 102.] { poe(t.s3, x, 59., 22., 18., 4.); } }
        "mural" => { poe(arte, 0., 0., 160., 28., 0.); poe(b, 12., 9., 40., 8., 2.); for y in [34., 52., 70.] { for x in [12., 40., 68., 96., 124.] { poe(p, x, y, 24., 14., 4.); } } }
        _ => { poe(arte, 0., 0., 60., 90., 0.); poe(t.cor, 22., 16., 20., 20., 10.); poe(b, 8., 52., 38., 8., 2.); poe(b, 8., 66., 24., 8., 4.); for y in [8., 36., 64.] { for x in [68., 99., 130.] { poe(p, x, y, 26., 22., 4.); } } }
    }
    l
}
#[cfg(test)]
mod testes {
    use super::{cor, de_hsv, hexa, hsv, lida};
    #[test]
    fn cor_escrita() { assert_eq!(lida("#ABC").as_deref(), Some("#aabbcc")); assert_eq!(lida("12ab9f").as_deref(), Some("#12ab9f")); assert_eq!(lida("#12ab9"), None); assert_eq!(lida("é1234"), None); }
    #[test]
    fn hsv_vai_e_volta() { for c in ["#12ab9f", "#000000", "#ffffff", "#ff8800"] { assert_eq!(hexa(de_hsv(hsv(cor(c)))), c); } }
}
