//! As peças que se repetem: ícones de traço, botões, chaves e barras.
use crate::tema::{Tema, h};
use gpui::{prelude::*, *};

pub const X: &str = "M6 6l12 12M18 6 6 18";
pub const VISTO: &str = "M5 12.5l4.5 4.5L19 7.5";
pub const ALERTA: &str = "M12 8v5M12 16.5v.01M10.3 3.9 2.4 17.6A2 2 0 0 0 4.1 20.6h15.8a2 2 0 0 0 1.7-3L13.7 3.9a2 2 0 0 0-3.4 0z";
pub const LIVROS: &str = "M5 4v16M10 4v16M14.5 4.6l4.5 15";
pub const LIXO: &str = "M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v5M14 11v5";
pub const VOLTA: &str = "M15 6l-6 6 6 6";
pub const VAI: &str = "M9 6l6 6-6 6";
pub const BAIXO: &str = "M6 9l6 6 6-6";
pub const CIMA: &str = "M6 15l6-6 6 6";
pub const LUPA: &str = "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16 16l4.5 4.5";
pub const BANDEIRA: &str = "M5 21V4M5 4.500c5-3 9 3 14 0v9.500c-5 3-9-3-14 0";

/// Um traço de 24 × 24 como SVG. Só a forma conta: a cor vem de quem desenha.
pub fn traco(d: &str, folga: f32, linha: f32) -> String {
    format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{} {} {} {}" fill="none" stroke="#fff" stroke-width="{linha}" stroke-linecap="round" stroke-linejoin="round"><path d="{d}"/></svg>"##, -folga, -folga, 24. + folga * 2., 24. + folga * 2.)
}
pub fn ic(d: &str, lado: f32, cor: Hsla) -> Svg { svg().data(traco(d, 0., 2.).as_bytes()).size(px(lado)).flex_none().text_color(cor) }
/// O texto que aparece ao parar o mouse em cima.
struct Dica(SharedString);
impl Render for Dica { fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement { let t = crate::tema::tema(cx); div().pt_4().child(div().px_3().py(px(6.)).rounded(px(10.)).bg(t.papel).text_color(t.texto).text_size(px(13.)).border_1().border_color(t.risco).shadow(sombra(&t)).child(self.0.clone())) } }
pub fn dica(texto: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static { let t = texto.into(); move |_, cx| cx.new(|_| Dica(t.clone())).into() }
/// Dá para chegar com o Tab, e aí um contorno mostra onde se está.
fn tecla(d: Stateful<Div>, t: &Tema) -> Stateful<Div> { let c = t.tinta; d.tab_index(0).focus_visible(move |s| s.shadow(vec![BoxShadow { color: c, offset: Point::default(), blur_radius: px(0.), spread_radius: px(2.), inset: false }])) }
/// Um botão de texto. `forte` é o principal.
pub fn botao(id: impl Into<ElementId>, texto: impl Into<SharedString>, forte: bool, t: &Tema) -> Stateful<Div> {
    let (f, c, p) = if forte { (t.forte, t.sobre, t.forte.opacity(0.88)) } else { (t.s3, t.texto, t.s3.opacity(0.32)) };
    tecla(div().id(id), t).flex().items_center().justify_center().gap_2().px_4().py(px(8.)).rounded(px(20.)).bg(f).text_color(c).font_weight(FontWeight::SEMIBOLD).cursor_pointer().hover(move |s| s.bg(p)).child(texto.into())
}
/// Um botão redondo só com o ícone.
pub fn redondo(id: impl Into<ElementId>, d: &str, lado: f32, t: &Tema) -> Stateful<Div> {
    let s3 = t.s3;
    tecla(div().id(id), t).flex().flex_none().items_center().justify_center().size(px(lado)).rounded_full().cursor_pointer().hover(move |s| s.bg(s3)).child(ic(d, lado * 0.48, t.texto))
}
pub fn barra(foi: f32, t: &Tema) -> Div { div().h(px(5.)).w_full().rounded(px(3.)).overflow_hidden().bg(t.trilha).child(div().h_full().rounded(px(3.)).bg(t.cor).w(relative(foi.clamp(0., 1.)))) }
pub fn interruptor(ligado: bool, t: &Tema) -> Div {
    div().flex_none().w(px(40.)).h(px(24.)).p(px(3.)).rounded_full().flex().bg(if ligado { t.cor } else { t.trilha }).when(ligado, |d| d.justify_end()).child(div().size(px(18.)).rounded_full().bg(if ligado { t.escuro } else { h(0xffffffff) }))
}
/// Uma chave de liga e desliga com o texto dela.
pub fn chave(id: impl Into<ElementId>, texto: impl Into<SharedString>, ligada: bool, t: &Tema) -> Stateful<Div> {
    tecla(div().id(id), t).flex().items_center().gap(px(10.)).rounded(px(12.)).cursor_pointer().text_size(px(14.)).child(interruptor(ligada, t)).child(div().flex_1().min_w_0().child(texto.into()))
}
/// Uma aba de um grupo de abas.
pub fn aba(id: impl Into<ElementId>, texto: impl Into<SharedString>, on: bool, t: &Tema) -> Stateful<Div> {
    let (f, s) = (t.texto, t.s2);
    tecla(div().id(id), t).px(px(14.)).py(px(7.)).rounded(px(10.)).font_weight(FontWeight::SEMIBOLD).cursor_pointer().whitespace_nowrap().map(|d| if on { d.bg(t.forte).text_color(t.sobre) } else { d.text_color(t.suave).hover(move |x| x.text_color(f).bg(s)) }).child(texto.into())
}
/// Uma folha ou um andar do mapa: a escolhida fica só mais clara, para não brigar com os pinos.
pub fn folha(id: impl Into<ElementId>, texto: impl Into<SharedString>, on: bool, t: &Tema) -> Stateful<Div> {
    let (f, s) = (t.texto, t.s2);
    tecla(div().id(id), t).px(px(14.)).py(px(7.)).rounded(px(16.)).font_weight(FontWeight::SEMIBOLD).cursor_pointer().whitespace_nowrap().map(|d| if on { d.bg(t.s3).text_color(f) } else { d.text_color(t.suave).hover(move |x| x.text_color(f).bg(s)) }).child(texto.into())
}
/// A bolinha de uma linha: cheia, com o visto, no que já foi feito.
pub fn bola(feito: bool, t: &Tema) -> Div { div().flex().flex_none().items_center().justify_center().size(px(24.)).rounded_full().border_2().map(|d| if feito { d.bg(t.cor).border_color(t.cor).child(ic(VISTO, 14., t.escuro)) } else { d.border_color(t.apagado) }) }
/// O que um clique fora acabou de fechar: o do botão que abriu aquilo não pode abrir de novo.
pub struct Solto<T>(Option<(T, std::time::Instant)>);
impl<T> Default for Solto<T> { fn default() -> Self { Solto(None) } }
impl<T: PartialEq> Solto<T> {
    pub fn fecha(&mut self, m: &mut Option<T>) { self.0 = m.take().map(|x| (x, std::time::Instant::now())); }
    pub fn abre(&mut self, m: &mut Option<T>, x: T) { *m = if self.0.take().is_some_and(|(y, t)| y == x && t.elapsed().as_millis() < 500) || m.as_ref() == Some(&x) { None } else { Some(x) }; }
}
pub fn sombra(t: &Tema) -> Vec<BoxShadow> { vec![BoxShadow { color: t.sombra, offset: point(px(0.), px(4.)), blur_radius: px(20.), spread_radius: px(0.), inset: false }] }
pub fn aviso(texto: impl Into<SharedString>, t: &Tema) -> Div { div().flex().gap_2().p_3().rounded(px(12.)).bg(h(0xffb4002e)).child(ic(ALERTA, 18., t.texto)).child(div().flex_1().min_w_0().child(texto.into())) }
