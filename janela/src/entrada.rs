//! Um campo de texto, de uma linha ou de várias.
use crate::tema::tema;
use gpui::{prelude::*, *};
use std::ops::Range;

actions!(entrada, [Apaga, ApagaAdiante, Esquerda, Direita, SelEsquerda, SelDireita, SelTudo, Comeco, Fim, SelComeco, SelFim, Cola, Copia, Recorta, Limpa, Aceita, Cima, Baixo, SelCima, SelBaixo, PalavraAntes, PalavraDepois, ApagaPalavra]);
pub fn teclas(cx: &mut App) {
    let c = Some("Entrada");
    cx.bind_keys([KeyBinding::new("backspace", Apaga, c), KeyBinding::new("delete", ApagaAdiante, c), KeyBinding::new("left", Esquerda, c), KeyBinding::new("right", Direita, c), KeyBinding::new("shift-left", SelEsquerda, c), KeyBinding::new("shift-right", SelDireita, c), KeyBinding::new("home", Comeco, c), KeyBinding::new("end", Fim, c), KeyBinding::new("shift-home", SelComeco, c), KeyBinding::new("shift-end", SelFim, c),
        KeyBinding::new("ctrl-a", SelTudo, c), KeyBinding::new("ctrl-v", Cola, c), KeyBinding::new("ctrl-c", Copia, c), KeyBinding::new("ctrl-x", Recorta, c), KeyBinding::new("escape", Limpa, c), KeyBinding::new("enter", Aceita, c), KeyBinding::new("up", Cima, c), KeyBinding::new("shift-up", SelCima, c), KeyBinding::new("shift-down", SelBaixo, c), KeyBinding::new("ctrl-left", PalavraAntes, c), KeyBinding::new("ctrl-right", PalavraDepois, c), KeyBinding::new("ctrl-backspace", ApagaPalavra, c), KeyBinding::new("down", Baixo, c)]);
}
pub enum Mudou { Texto, Enter }
pub struct Entrada { foco: FocusHandle, pub texto: String, pub dica: SharedString, icone: Option<&'static str>, maximo: usize, sel: Range<usize>, avesso: bool, marca: Option<Range<usize>>, linha: Option<ShapedLine>, lugar: Option<Bounds<Pixels>>, puxa: bool, pub alto: f32, /** O que está escrito não vale. */ pub ruim: bool, /** Esc não apaga o texto. */ pub guarda: bool, /** Sem caixa em volta. */ pub solta: bool, /** Quantas linhas aparecem; 0 é um campo de uma linha só. */ pub linhas: usize, folhas: Vec<Folha>, rola: f32, /** O cursor da última vez que a vista andou até ele. */ andou: Option<usize> }
/// Um parágrafo já medido: onde ele começa no texto, a altura em que está e as linhas dele.
struct Folha { de: usize, y: Pixels, linha: WrappedLine }
const ALTO: f32 = 22.;
impl EventEmitter<Mudou> for Entrada {}
impl Focusable for Entrada { fn focus_handle(&self, _: &App) -> FocusHandle { self.foco.clone() } }

impl Entrada {
    pub fn nova(dica: impl Into<SharedString>, icone: Option<&'static str>, maximo: usize, cx: &mut Context<Self>) -> Self { Entrada { foco: cx.focus_handle(), texto: String::new(), dica: dica.into(), icone, maximo, sel: 0..0, avesso: false, marca: None, linha: None, lugar: None, puxa: false, alto: 40., ruim: false, guarda: false, solta: false, linhas: 0, folhas: vec![], rola: 0., andou: None } }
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
    fn palavra_antes(&self, i: usize) -> usize { let t = self.texto[..i].trim_end(); t.rfind(char::is_whitespace).map_or(0, |k| k + t[k..].chars().next().map_or(1, char::len_utf8)) }
    fn palavra_depois(&self, i: usize) -> usize { let r = &self.texto[i..]; let k = r.find(char::is_whitespace).unwrap_or(r.len()); i + k + r[k..].len() - r[k..].trim_start().len() }
    fn no_ponto(&self, p: Point<Pixels>) -> usize { if self.linhas > 0 { return self.lugar.map_or(0, |b| self.no_lugar(point(p.x - b.left(), p.y - b.top() + px(self.rola)))) } match (&self.lugar, &self.linha) { (Some(b), Some(l)) if !self.texto.is_empty() => l.closest_index_for_x(p.x - b.left()), _ => 0 } }
    /// Várias linhas: a letra num lugar do texto, e o lugar de uma letra.
    fn no_lugar(&self, p: Point<Pixels>) -> usize { let Some(f) = self.folhas.iter().rev().find(|f| f.y <= p.y).or(self.folhas.first()) else { return 0 }; let (Ok(i) | Err(i)) = f.linha.closest_index_for_position(point(p.x.max(px(0.)), (p.y - f.y).max(px(0.))), px(ALTO)); f.de + i }
    fn onde(&self, i: usize) -> Point<Pixels> { self.folhas.iter().rev().find(|f| f.de <= i).and_then(|f| Some(f.linha.position_for_index(i - f.de, px(ALTO))? + point(px(0.), f.y))).unwrap_or_default() }
    fn sobe(&mut self, n: f32, sel: bool, cx: &mut Context<Self>) { let o = self.onde(self.cursor()); let y = o.y + px(n * ALTO + 1.); let i = if y < px(0.) { 0 } else { self.no_lugar(point(o.x, y)) }; if sel { self.ate(i, cx) } else { self.vai(i, cx) } }
    fn u16_de(&self, i: usize) -> usize { self.texto[..i].encode_utf16().count() }
    fn de_u16(&self, n: usize) -> usize { let mut q = 0; for (i, c) in self.texto.char_indices() { if q >= n { return i } q += c.len_utf16(); } self.texto.len() }
    fn faixa(&self, r: &Range<usize>) -> Range<usize> { self.de_u16(r.start)..self.de_u16(r.end) }
    fn troca(&mut self, r: Range<usize>, t: &str, cx: &mut Context<Self>) {
        let cabe = self.maximo.saturating_sub(self.texto.chars().count() - self.texto[r.clone()].chars().count());
        let t: String = t.chars().filter(|c| !c.is_control() || *c == '\n' && self.linhas > 0).take(cabe).collect();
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
    fn bounds_for_range(&mut self, r: Range<usize>, b: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> { if self.linhas > 0 { let o = self.onde(self.faixa(&r).start) - point(px(0.), px(self.rola)); return Some(Bounds::new(b.origin + o, size(px(2.), px(ALTO)))) } let (l, r) = (self.linha.as_ref()?, self.faixa(&r)); Some(Bounds::from_corners(point(b.left() + l.x_for_index(r.start), b.top()), point(b.left() + l.x_for_index(r.end), b.bottom()))) }
    fn character_index_for_point(&mut self, p: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> { Some(self.u16_de(self.no_ponto(p))) }
}
impl Entrada {
    /// O desenho do campo de várias linhas.
    fn pagina(eu: Entity<Self>, foco: FocusHandle, mostra: SharedString, cor: Hsla, fundo_sel: Hsla, com: bool) -> impl IntoElement {
        canvas(|_, _, _| (), move |b, _, w, cx| {
            w.handle_input(&foco, ElementInputHandler::new(b, eu.clone()), cx);
            let e = w.text_style();
            let l = w.text_system().shape_text(mostra.clone(), e.font_size.to_pixels(w.rem_size()), &[TextRun { len: mostra.len(), font: e.font(), color: cor, background_color: None, underline: None, strikethrough: None }], Some(b.size.width), None).unwrap_or_default();
            let (mut folhas, mut de, mut y) = (vec![], 0, px(0.));
            for linha in l { let (n, a) = (linha.len() + 1, linha.size(px(ALTO)).height); folhas.push(Folha { de, y, linha }); de += n; y += a; }
            let (rola, sel, cursor) = eu.update(cx, |s, _| {
                s.lugar = Some(b);
                s.folhas = folhas;
                let onde = s.onde(s.cursor());
                // O cursor não sai da vista enquanto se escreve.
                let cabe = b.size.height.as_f32();
                if com && s.andou != Some(s.cursor()) { s.andou = Some(s.cursor()); s.rola = s.rola.clamp(onde.y.as_f32() + ALTO - cabe, onde.y.as_f32().max(onde.y.as_f32() + ALTO - cabe)); }
                s.rola = s.rola.clamp(0., (y.as_f32() - cabe).max(0.));
                let mut faixas: Vec<(Pixels, Pixels, Pixels)> = vec![];
                if !s.sel.is_empty() { for (i, c) in s.texto[s.sel.clone()].char_indices() { let i = s.sel.start + i; let p = s.onde(i); let q = s.onde(i + c.len_utf8()); let fim = if q.y == p.y { q.x } else { p.x + px(6.) }; match faixas.last_mut() { Some(f) if f.0 == p.y => f.2 = fim, _ => faixas.push((p.y, p.x, fim)) } } }
                (px(s.rola), faixas, (com && s.sel.is_empty()).then_some(if s.texto.is_empty() { Point::default() } else { onde }))
            });
            w.with_content_mask(Some(ContentMask { bounds: b }), |w| {
                let o = b.origin - point(px(0.), rola);
                for (y, x, x2) in sel { w.paint_quad(fill(Bounds::from_corners(o + point(x, y), o + point(x2, y + px(ALTO))), fundo_sel)); }
                let folhas = eu.update(cx, |s, _| std::mem::take(&mut s.folhas));
                for f in &folhas { let _ = f.linha.paint(o + point(px(0.), f.y), px(ALTO), TextAlign::Left, None, w, cx); }
                eu.update(cx, |s, _| s.folhas = folhas);
                if let Some(c) = cursor { w.paint_quad(fill(Bounds::new(o + c + point(px(0.), px(2.)), size(px(1.5), px(ALTO - 4.))), cor)); }
            });
        }).size_full()
    }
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
            .on_action(cx.listener(|s, _: &Cola, _, cx| if let Some(t) = cx.read_from_clipboard().and_then(|i| i.text()) { let r = s.sel.clone(); let t = if s.linhas > 0 { t.replace('\r', "") } else { t.replace(['\r', '\n'], " ") }; s.troca(r, &t, cx) }))
            .on_action(cx.listener(|s, _: &Copia, _, cx| s.copia(cx))).on_action(cx.listener(|s, _: &Recorta, _, cx| { s.copia(cx); let r = s.sel.clone(); s.troca(r, "", cx) }))
            .on_action(cx.listener(|s, _: &Limpa, w, cx| if s.texto.is_empty() || s.guarda { w.blur(cx); cx.propagate() } else { s.troca(0..s.texto.len(), "", cx) }))
            .on_action(cx.listener(|s, _: &Aceita, _, cx| if s.linhas > 0 { let r = s.sel.clone(); s.troca(r, "\n", cx) } else { cx.emit(Mudou::Enter) }))
            .on_action(cx.listener(|s, _: &Cima, _, cx| if s.linhas > 0 { s.sobe(-1., false, cx) } else { cx.propagate() })).on_action(cx.listener(|s, _: &Baixo, _, cx| if s.linhas > 0 { s.sobe(1., false, cx) } else { cx.propagate() }))
            .on_action(cx.listener(|s, _: &SelCima, _, cx| if s.linhas > 0 { s.sobe(-1., true, cx) } else { s.ate(0, cx) })).on_action(cx.listener(|s, _: &SelBaixo, _, cx| if s.linhas > 0 { s.sobe(1., true, cx) } else { s.ate(s.texto.len(), cx) }))
            .on_action(cx.listener(|s, _: &PalavraAntes, _, cx| { let i = s.palavra_antes(s.cursor()); s.vai(i, cx) })).on_action(cx.listener(|s, _: &PalavraDepois, _, cx| { let i = s.palavra_depois(s.cursor()); s.vai(i, cx) })).on_action(cx.listener(|s, _: &ApagaPalavra, _, cx| { let r = if s.sel.is_empty() { s.palavra_antes(s.sel.start)..s.sel.start } else { s.sel.clone() }; s.troca(r, "", cx) }))
            .on_mouse_down(MouseButton::Left, cx.listener(|s, e: &MouseDownEvent, w, cx| { w.focus(&s.foco, cx); s.puxa = true; let i = s.no_ponto(e.position); if e.click_count > 1 { s.vai(0, cx); s.ate(s.texto.len(), cx) } else if e.modifiers.shift { s.ate(i, cx) } else { s.vai(i, cx) } }))
            .on_mouse_up(MouseButton::Left, cx.listener(|s, _, _, _| s.puxa = false)).on_mouse_up_out(MouseButton::Left, cx.listener(|s, _, _, _| s.puxa = false))
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| if s.puxa { let i = s.no_ponto(e.position); s.ate(i, cx) }))
            .flex().items_center().gap_2().w_full().map(|d| if self.linhas > 0 { d.h(px(self.linhas as f32 * ALTO + 26.)).p(px(12.)) } else { d.h(px(self.alto)).px(px(if self.alto < 40. { 10. } else { 14. })) }).rounded(px(14.)).when(!self.solta, |d| d.bg(t.s2)).border_1().border_color(if self.ruim { crate::tema::h(0xe5604dff) } else if self.solta { t.s2.opacity(0.) } else if com { t.cor } else { t.risco })
            .children(self.icone.map(|d| crate::pecas::ic(d, 17., t.suave)))
            .map(|d| if self.linhas > 0 { d.child(Self::pagina(eu.clone(), foco.clone(), mostra.clone(), cor, fundo_sel, com)).on_scroll(cx.listener(|s, e: &ScrollEvent, w, cx| { s.rola -= e.delta.pixel_delta(w.line_height()).y.as_f32(); s.puxa = false; cx.stop_propagation(); cx.notify() })) } else { d.child(canvas(move |b, w, _| {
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
            }).flex_1().h(px(20.))) })
    }
}
