//! Compilar o mapa: nos jogos sem mapa próprio o desenho é opcional e só começa com um clique.
use crate::inicio::MAPA;
use crate::pecas::*;
use crate::perfil::Perfil;
use crate::tema::{Tema, h};
use crate::Janela;
use gpui::{prelude::*, *};
use idioma::tr;
use serde_json::json;

pub const ENGRENAGEM: &str = "M10.2 5.2L10.5 2.6L13.5 2.6L13.8 5.2L15.5 5.9L17.6 4.3L19.7 6.4L18.1 8.5L18.8 10.2L21.4 10.5L21.4 13.5L18.8 13.8L18.1 15.5L19.7 17.6L17.6 19.7L15.5 18.1L13.8 18.8L13.5 21.4L10.5 21.4L10.2 18.8L8.5 18.1L6.4 19.7L4.3 17.6L5.9 15.5L5.2 13.8L2.6 13.5L2.6 10.5L5.2 10.2L5.9 8.5L4.3 6.4L6.4 4.3L8.5 5.9zM12 9a3 3 0 1 0 0 6 3 3 0 0 0 0-6z";
/// Quanto o desenho pode ser mais fino. O espaço e o tempo estão no perfil de cada jogo, medidos num PC de 16 threads.
const NITIDEZ: [(&str, &str); 4] = [("1x, leve", "Dá para seguir o caminho e ver as salas. Embaça se você aproximar muito."), ("2x, nítido", "O dobro de detalhe de cada lado: escadas, portas e móveis ficam claros."), ("3x, muito nítido", "O triplo de detalhe. Bom para telas grandes."), ("4x, máximo", "O quádruplo de detalhe: dá para aproximar até o chão. É o mais demorado.")];
/// O diálogo da qualidade do mapa.
#[derive(Default)]
pub struct Compila { pub aberto: bool, /** A qualidade escolhida; nenhuma ainda é a de agora. */ escolhida: Option<u8>, /** Apagar pede um segundo clique. */ certeza: bool }

fn uma_vez(t: &Tema) -> Div { div().flex().flex_wrap().justify_center().gap_x_1().text_size(px(14.)).text_color(t.suave).child(div().font_weight(FontWeight::BOLD).text_color(t.texto).child(tr("É só uma vez."))).child(tr("Depois o mapa abre na hora. Só precisa de novo se o jogo atualizar.")) }
/// Quanto do mapa já foi desenhado, e a área da vez.
pub fn anda(foi: f64, texto: &str, t: &Tema) -> Div {
    div().w_full().child(barra(foi as f32, t).h(px(8.))).child(div().flex().gap_3().justify_between().mt_2().text_size(px(14.)).child(div().font_weight(FontWeight::BOLD).child(format!("{}%", (foi * 100.).floor()))).child(div().min_w_0().truncate().text_color(t.suave).child(texto.to_string())))
}
impl Janela {
    fn nitidez(&self) -> u8 { nucleo::mundo::nitidez(&self.app.base.join("dados").join(&self.jogo)) }
    /// O jogo da vez tem o mapa desenhado a pedido, e ele ainda não está pronto.
    pub fn sem_mapa(&self) -> bool { self.app.mapas.get(&self.jogo).is_some_and(|m| m.0 != "pronto") }
    fn escolhas_de_nitidez(&self, t: &Tema, cx: &mut Context<Self>) -> Div {
        let agora = self.compila.escolhida.unwrap_or(match self.nitidez() { 0 => 2, n => n });
        let peso = Perfil::de(&self.jogo).map_or(vec![], |p| p.peso);
        let mut d = div().w_full().flex().flex_col().gap_2();
        for (k, (nome, texto)) in NITIDEZ.iter().enumerate() {
            let (on, n, s3) = (agora == k as u8 + 1, k as u8 + 1, t.s3);
            let conta = peso.get(k).map(|[mb, min]| div().flex_none().text_right().text_size(px(14.)).child(div().text_size(px(15.)).font_weight(FontWeight::SEMIBOLD).child(format!("{mb} MB"))).child(if *min < 1. { tr("menos de 1 min").to_string() } else if *min == 1. { tr("cerca de 1 min").into() } else { format!("{}{min} min", tr("cerca de ")) }));
            d = d.child(div().id(("nitidez", k)).flex().items_center().gap(px(14.)).px_4().py_3().rounded(px(16.)).bg(t.s2).border_2().border_color(if on { t.cor } else { h(0) }).cursor_pointer().hover(move |x| x.bg(s3)).child(div().flex_none().size(px(20.)).rounded_full().map(|c| if on { c.border_6().border_color(t.cor) } else { c.border_2().border_color(t.suave) }))
                .child(div().flex_1().min_w_0().child(div().font_weight(FontWeight::SEMIBOLD).child(tr(nome))).child(div().text_size(px(13.)).line_height(relative(1.4)).text_color(t.suave).child(tr(texto)))).children(conta).on_click(cx.listener(move |e, _, _, cx| { e.compila.escolhida = Some(n); cx.notify() })));
        }
        d.child(div().text_size(px(13.5)).text_color(t.suave).child(tr("Num PC mais fraco demora mais.")))
    }
    fn compila_ja(&mut self, cx: &mut Context<Self>) { let n = self.compila.escolhida.unwrap_or(match self.nitidez() { 0 => 2, n => n }); self.compila = Compila::default(); let j = self.jogo.clone(); self.pede(&json!({ "c": "compilar", "jogo": j, "nitidez": n }), cx); }
    fn para(&self, t: &Tema, cx: &mut Context<Self>) -> Stateful<Div> { let j = self.jogo.clone(); botao("para-mapa", tr("Cancelar"), false, t).on_click(cx.listener(move |e, _, _, cx| e.pede(&json!({ "c": "para-mapa", "jogo": j }), cx))) }
    /// No lugar do mapa que ainda não foi desenhado.
    pub fn tela_compila(&self, t: &Tema, cx: &mut Context<Self>) -> AnyElement {
        let Some((estado, foi, texto)) = self.app.mapas.get(&self.jogo).cloned() else { return div().into_any_element() };
        let anda_ = estado == "compilando";
        let titulo = if anda_ { "Compilando o mapa" } else if estado == "erro" { "Não deu para compilar o mapa" } else { "O mapa ainda não foi compilado" };
        let mut d = div().flex().flex_col().items_center().gap_3().w(px(600.)).max_w(relative(0.94)).py(px(100.)).text_center().child(ic(MAPA, 44., t.cor)).child(div().text_size(px(24.)).font_weight(FontWeight::BOLD).child(tr(titulo)));
        let fala = |x: String| div().max_w(px(480.)).text_color(t.suave).child(x);
        d = if anda_ { d.child(fala(tr("Pode continuar usando o Bittraker enquanto isso.").into())).child(div().w(px(420.)).max_w_full().child(anda(foi, &texto, t))).child(self.para(t, cx)) }
            else { d.child(fala(if estado == "erro" { texto } else { tr("Este jogo não tem mapa, então o Bittraker desenha um a partir das fases instaladas no seu PC. É opcional: a rota e os itens funcionam sem ele.").into() })).child(div().w(px(560.)).max_w_full().text_left().child(div().font_weight(FontWeight::SEMIBOLD).mb(px(10.)).child(tr("Qualidade do desenho"))).child(self.escolhas_de_nitidez(t, cx))).child(botao("compilar", tr(if estado == "erro" { "Tentar de novo" } else { "Compilar mapa" }), true, t).mt_2().on_click(cx.listener(|e, _, _, cx| e.compila_ja(cx)))) };
        div().id("compila").size_full().overflow_y_scroll().child(div().min_h_full().flex().items_center().justify_center().child(d.child(uma_vez(t)))).into_any_element()
    }
    /// A mesma escolha, pelo menu do jogo: refazer mais fino ou apagar.
    pub fn dialogo_nitidez(&self, t: &Tema, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.compila.aberto { return None }
        let (estado, foi, texto) = self.app.mapas.get(&self.jogo)?.clone();
        let pronto = estado == "pronto";
        let preso = pronto && self.app.rodando.as_ref().is_some_and(|r| r.jogo == self.jogo && matches!(r.estado, "abrindo" | "aberto"));
        let fecha = redondo("fecha-nitidez", X, 36., t).on_click(cx.listener(|e, _, _, cx| { e.compila = Compila::default(); cx.notify() }));
        let mut d = div().id("nitidez").occlude().flex().flex_col().gap(px(14.)).w(px(600.)).max_w(relative(0.94)).max_h(relative(0.9)).overflow_y_scroll().p_6().rounded(px(28.)).bg(t.papel).border_1().border_color(t.risco).shadow(sombra(t)).child(div().flex().items_center().justify_between().child(div().text_size(px(24.)).font_weight(FontWeight::BOLD).child(tr("Qualidade do mapa"))).child(fecha));
        if estado == "compilando" { d = d.child(tr("Pode continuar usando o Bittraker enquanto isso.")).child(anda(foi, &texto, t)).child(div().flex().child(self.para(t, cx))); }
        else {
            if !texto.is_empty() { d = d.child(aviso(texto, t)); }
            d = d.child(if pronto { format!("{}{}{}", tr("O mapa de agora está em "), self.nitidez(), tr("x. Ele continua valendo até o novo ficar pronto.")) } else { tr("É opcional: a rota e os itens funcionam sem o mapa.").into() }).child(self.escolhas_de_nitidez(t, cx));
            let (j, certeza) = (self.jogo.clone(), self.compila.certeza);
            let trava = |b: Stateful<Div>| if preso { b.opacity(0.5) } else { b };
            d = d.child(div().flex().gap_2().child(trava(botao("compilar", tr(if pronto { "Compilar de novo" } else { "Compilar mapa" }), true, t)).when(!preso, |b| b.on_click(cx.listener(|e, _, _, cx| e.compila_ja(cx)))))
                .when(pronto, |x| x.child(trava(botao("apaga-mapa", tr(if certeza { "Remover mesmo" } else { "Remover o mapa" }), false, t)).when(!preso, |b| b.on_click(cx.listener(move |e, _, _, cx| if e.compila.certeza { e.compila = Compila::default(); e.pede(&json!({ "c": "apaga-mapa", "jogo": j }), cx) } else { e.compila.certeza = true; cx.notify() }))))))
                .child(if preso { div().text_size(px(14.)).text_color(t.suave).child(tr("Feche o jogo para refazer ou remover o mapa.")) } else { uma_vez(t) });
        }
        Some(deferred(div().id("nitidez-fundo").absolute().inset_0().occlude().flex().items_center().justify_center().bg(h(0x06070aa6)).on_click(cx.listener(|e, _, _, cx| { e.compila = Compila::default(); cx.notify() })).child(d.on_click(|_, _, cx| cx.stop_propagation()))).with_priority(4).into_any_element())
    }
    /// A linha do menu do jogo que abre este diálogo.
    pub fn abre_nitidez(&self, t: &Tema, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (estado, foi, _) = self.app.mapas.get(&self.jogo)?;
        let n = self.nitidez();
        let nome = tr(match *estado { "compilando" => "Compilando o mapa", "pronto" => "Qualidade do mapa", _ if n > 0 => "Qualidade do mapa", _ => "Compilar mapa" });
        let lado = if *estado == "compilando" { format!("{}%", (foi * 100.).floor()) } else if n > 0 { format!("{n}x") } else { String::new() };
        let s2 = t.s2;
        Some(div().id("abre-nitidez").flex().items_center().gap(px(10.)).px_3().py(px(11.)).rounded(px(15.)).cursor_pointer().hover(move |x| x.bg(s2)).child(ic(ENGRENAGEM, 18., t.suave)).child(div().flex_1().child(nome)).child(div().text_color(t.suave).child(lado)).on_click(cx.listener(|e, _, _, cx| { e.inicio.menu = None; e.compila = Compila { aberto: true, ..Compila::default() }; cx.notify() })).into_any_element())
    }
}
