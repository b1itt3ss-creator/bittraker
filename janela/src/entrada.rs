//! Um campo de texto de uma linha.
use crate::tema::tema;
use gpui::{prelude::*, *};
use std::ops::Range;

actions!(entrada, [Apaga, ApagaAdiante, Esquerda, Direita, SelEsquerda, SelDireita, SelTudo, Comeco, Fim, SelComeco, SelFim, Cola, Copia, Recorta, Limpa, Aceita]);
pub fn teclas(cx: &mut App) {
    let c = Some("Entrada");
    cx.bind_keys([KeyBinding::new("backspace", Apaga, c), KeyBinding::new("delete", ApagaAdiante, c), KeyBinding::new("left", Esquerda, c), KeyBinding::new("right", Direita, c), KeyBinding::new("shift-left", SelEsquerda, c), KeyBinding::new("shift-right", SelDireita, c), KeyBinding::new("home", Comeco, c), KeyBinding::new("end", Fim, c), KeyBinding::new("shift-home", SelComeco, c), KeyBinding::new("shift-end", SelFim, c),
        KeyBinding::new("ctrl-a", SelTudo, c), KeyBinding::new("ctrl-v", Cola, c), KeyBinding::new("ctrl-c", Copia, c), KeyBinding::new("ctrl-x", Recorta, c), KeyBinding::new("escape", Limpa, c), KeyBinding::new("enter", Aceita, c)]);
}
pub enum Mudou { Texto, Enter }
pub struct Entrada { foco: FocusHandle, pub texto: String, pub dica: SharedString, icone: Option<&'static str>, maximo: usize, sel: Range<usize>, avesso: bool, marca: Option<Range<usize>>, linha: Option<ShapedLine>, lugar: Option<Bounds<Pixels>>, puxa: bool, pub alto: f32, /** O que está escrito não vale. */ pub ruim: bool }
impl EventEmitter<Mudou> for Entrada {}
impl Focusable for Entrada { fn focus_handle(&self, _: &App) -> FocusHandle { self.foco.clone() } }

impl Entrada {
    pub fn nova(dica: impl Into<SharedString>, icone: Option<&'static str>, maximo: usize, cx: &mut Context<Self>) -> Self { Entrada { foco: cx.focus_handle(), texto: String::new(), dica: dica.into(), icone, maximo, sel: 0..0, avesso: false, marca: None, linha: None, lugar: None, puxa: false, alto: 40., ruim: false } }
    pub fn poe(&mut self, t: &str, cx: &mut Context<Self>) { self.texto = t.into(); self.sel = t.len()..t.len(); self.marca = None; cx.notify(); }
    fn cursor(&self) -> usize { if self.avesso { self.sel.start } else { self.sel.end } }
    fn vai(&mut self, i: usize, cx: &mut Context<Self>) { self.sel = i..i; self.avesso = false; cx.notify(); }
    fn ate(&mut self, i: usize, cx: &mut Context<Self>) {
        if self.avesso { self.sel.start = i } else { self.sel.end = i }
        if self.sel.end < self.sel.start { self.avesso = !self.avesso; self.sel = self.sel.end..self.sel.start; }
        cx.notify();
    }
    /// A letra de antes e a de depois, sem separar acentos soltos da letra deles.
    fn antes(&self, i: usize) -> usize { self.texto[..i].char_indices().rev().find(|(_, c)| !junta(*c)).map_or(0, |x| x.0) }
    fn depois(&self, i: usize) -> usize { self.texto[i..].char_indices().skip(1).find(|(_, c)| !junta(*c)).map_or(self.texto.len(), |x| i + x.0) }
    fn no_ponto(&self, p: Point<Pixels>) -> usize { match (&self.lugar, &self.linha) { (Some(b), Some(l)) if !self.texto.is_empty() => l.closest_index_for_x(p.x - b.left()), _ => 0 } }
    fn u16_de(&self, i: usize) -> usize { self.texto[..i].encode_utf16().count() }
    fn de_u16(&self, n: usize) -> usize { let mut q = 0; for (i, c) in self.texto.char_indices() { if q >= n { return i } q += c.len_utf16(); } self.texto.len() }
    fn faixa(&self, r: &Range<usize>) -> Range<usize> { self.de_u16(r.start)..self.de_u16(r.end) }
    fn troca(&mut self, r: Range<usize>, t: &str, cx: &mut Context<Self>) {
        let cabe = self.maximo.saturating_sub(self.texto.chars().count() - self.texto[r.clone()].chars().count());
        let t: String = t.chars().filter(|c| !c.is_control()).take(cabe).collect();
        self.texto.replace_range(r.clone(), &t);
        self.sel = r.start + t.len()..r.start + t.len();
        self.avesso = false;
        cx.emit(Mudou::Texto); cx.notify();
    }
    fn copia(&self, cx: &mut Context<Self>) { if !self.sel.is_empty() { cx.write_to_clipboard(ClipboardItem::new_string(self.texto[self.sel.clone()].into())); } }
}
fn junta(c: char) -> bool { ('\u{300}'..='\u{36f}').contains(&c) || c == '\u{200d}' || c == '\u{fe0f}' }

impl EntityInputHandler for Entrada {
    fn text_for_range(&mut self, r: Range<usize>, real: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> { let r = self.faixa(&r); real.replace(self.u16_de(r.start)..self.u16_de(r.end)); Some(self.texto[r].into()) }
    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> { Some(UTF16Selection { range: self.u16_de(self.sel.start)..self.u16_de(self.sel.end), reversed: self.avesso }) }
    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> { self.marca.as_ref().map(|r| self.u16_de(r.start)..self.u16_de(r.end)) }
    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) { self.marca = None; }
    fn replace_text_in_range(&mut self, r: Option<Range<usize>>, t: &str, _: &mut Window, cx: &mut Context<Self>) { let r = r.map(|r| self.faixa(&r)).or(self.marca.take()).unwrap_or(self.sel.clone()); self.marca = None; self.troca(r, t, cx); }
    fn replace_and_mark_text_in_range(&mut self, r: Option<Range<usize>>, t: &str, _: Option<Range<usize>>, _: &mut Window, cx: &mut Context<Self>) {
        let r = r.map(|r| self.faixa(&r)).or(self.marca.take()).unwrap_or(self.sel.clone());
        let i = r.start;
        self.troca(r, t, cx);
        self.marca = (self.sel.end > i).then_some(i..self.sel.end);
    }
    fn bounds_for_range(&mut self, r: Range<usize>, b: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> { let (l, r) = (self.linha.as_ref()?, self.faixa(&r)); Some(Bounds::from_corners(point(b.left() + l.x_for_index(r.start), b.top()), point(b.left() + l.x_for_index(r.end), b.bottom()))) }
    fn character_index_for_point(&mut self, p: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> { Some(self.u16_de(self.no_ponto(p))) }
}
impl Render for Entrada {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tema(cx);
        let (eu, foco) = (cx.entity(), self.foco.clone());
        let com = self.foco.is_focused(window);
        let mostra: SharedString = if self.texto.is_empty() { self.dica.clone() } else { self.texto.clone().into() };
        let (vazio, sel, cursor, cor, fundo_sel) = (self.texto.is_empty(), self.sel.clone(), self.cursor(), if self.texto.is_empty() { t.suave } else { t.texto }, t.cor.opacity(0.35));
        div().key_context("Entrada").track_focus(&self.foco).cursor(CursorStyle::IBeam)
            .on_action(cx.listener(|s, _: &Apaga, _, cx| { let r = if s.sel.is_empty() { s.antes(s.sel.start)..s.sel.start } else { s.sel.clone() }; s.troca(r, "", cx) }))
            .on_action(cx.listener(|s, _: &ApagaAdiante, _, cx| { let r = if s.sel.is_empty() { s.sel.start..s.depois(s.sel.start) } else { s.sel.clone() }; s.troca(r, "", cx) }))
            .on_action(cx.listener(|s, _: &Esquerda, _, cx| { let i = if s.sel.is_empty() { s.antes(s.cursor()) } else { s.sel.start }; s.vai(i, cx) }))
            .on_action(cx.listener(|s, _: &Direita, _, cx| { let i = if s.sel.is_empty() { s.depois(s.cursor()) } else { s.sel.end }; s.vai(i, cx) }))
            .on_action(cx.listener(|s, _: &SelEsquerda, _, cx| { let i = s.antes(s.cursor()); s.ate(i, cx) }))
            .on_action(cx.listener(|s, _: &SelDireita, _, cx| { let i = s.depois(s.cursor()); s.ate(i, cx) }))
            .on_action(cx.listener(|s, _: &Comeco, _, cx| s.vai(0, cx))).on_action(cx.listener(|s, _: &Fim, _, cx| s.vai(s.texto.len(), cx)))
            .on_action(cx.listener(|s, _: &SelComeco, _, cx| s.ate(0, cx))).on_action(cx.listener(|s, _: &SelFim, _, cx| s.ate(s.texto.len(), cx)))
            .on_action(cx.listener(|s, _: &SelTudo, _, cx| { s.vai(0, cx); s.ate(s.texto.len(), cx) }))
            .on_action(cx.listener(|s, _: &Cola, _, cx| if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) { let r = s.sel.clone(); s.troca(r, &t.replace(['\r', '\n'], " "), cx) }))
            .on_action(cx.listener(|s, _: &Copia, _, cx| s.copia(cx))).on_action(cx.listener(|s, _: &Recorta, _, cx| { s.copia(cx); let r = s.sel.clone(); s.troca(r, "", cx) }))
            .on_action(cx.listener(|s, _: &Limpa, w, cx| if s.texto.is_empty() { w.blur(cx); cx.propagate() } else { s.troca(0..s.texto.len(), "", cx) }))
            .on_action(cx.listener(|_, _: &Aceita, _, cx| cx.emit(Mudou::Enter)))
            .on_mouse_down(MouseButton::Left, cx.listener(|s, e: &MouseDownEvent, w, cx| { w.focus(&s.foco, cx); s.puxa = true; let i = s.no_ponto(e.position); if e.click_count > 1 { s.vai(0, cx); s.ate(s.texto.len(), cx) } else if e.modifiers.shift { s.ate(i, cx) } else { s.vai(i, cx) } }))
            .on_mouse_up(MouseButton::Left, cx.listener(|s, _, _, _| s.puxa = false)).on_mouse_up_out(MouseButton::Left, cx.listener(|s, _, _, _| s.puxa = false))
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| if s.puxa { let i = s.no_ponto(e.position); s.ate(i, cx) }))
            .flex().items_center().gap_2().w_full().h(px(self.alto)).px(px(if self.alto < 40. { 10. } else { 14. })).rounded(px(14.)).bg(t.s2).border_1().border_color(if self.ruim { crate::tema::h(0xe5604dff) } else if com { t.cor } else { t.risco })
            .children(self.icone.map(|d| crate::pecas::ic(d, 17., t.suave)))
            .child(canvas(move |b, w, _| {
                let e = w.text_style();
                let l = w.text_system().shape_line(mostra.clone(), e.font_size.to_pixels(w.rem_size()), &[TextRun { len: mostra.len(), font: e.font(), color: cor, background_color: None, underline: None, strikethrough: None }], None);
                (b, l)
            }, move |_, (b, l), w, cx| {
                w.handle_input(&foco, ElementInputHandler::new(b, eu.clone()), cx);
                w.with_content_mask(Some(ContentMask { bounds: b }), |w| {
                    // Texto maior que o campo: anda até o cursor aparecer.
                    let anda = if vazio { px(0.) } else { (l.x_for_index(cursor) - b.size.width + px(3.)).max(px(0.)) };
                    let o = point(b.left() - anda, b.top());
                    if !sel.is_empty() { w.paint_quad(fill(Bounds::from_corners(point(o.x + l.x_for_index(sel.start), b.top()), point(o.x + l.x_for_index(sel.end), b.bottom())), fundo_sel)); }
                    let _ = l.paint(o, b.size.height, TextAlign::Left, None, w, cx);
                    if com && sel.is_empty() { let x = if vazio { px(0.) } else { l.x_for_index(cursor) }; w.paint_quad(fill(Bounds::new(point(o.x + x, b.top()), size(px(1.5), b.size.height)), cor)); }
                    eu.update(cx, |s, _| { s.lugar = Some(Bounds::new(o, b.size)); s.linha = Some(l); });
                });
            }).flex_1().h(px(20.)))
    }
}
