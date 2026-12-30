//! A busca em tudo (Ctrl+K): estantes, abas, visual, jogos, passos, conquistas e itens.
use crate::entrada::{Baixo, Cima, Entrada, Mudou};
use crate::fichas::Aberta;
use crate::inicio::{lista, texto};
use crate::mapa::{Figura, Mapa};
use crate::mundo::norm;
use crate::pecas::*;
use crate::tema::Tema;
use crate::visual::{LAYOUTS, MODOS, PINCEL, VISUAL};
use crate::{Aba, Janela};
use gpui::{prelude::*, *};
use idioma::tr;
use serde_json::Value;

pub const ESTANTES: [(&str, &str, &str); 4] = [("fases", "Rota", "M6 19a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM18 9a2 2 0 1 0 0-4 2 2 0 0 0 0 4zM8 17h7a3 3 0 0 0 0-6H9a3 3 0 0 1 0-6h7"), ("lendarios", "Coleções", "M12 3l2.6 5.6 6 .8-4.4 4.2 1.1 6L12 16.7l-5.3 2.9 1.1-6L3.4 9.4l6-.8z"), ("conquistas", "Conquistas", crate::inicio::TROFEU), ("historico", "Histórico", "M12 7v5l3.500 2M4 12a8 8 0 1 0 2.500-5.800L4 8.500M4 4v4.500h4.500")];
pub struct Geral { pub aberta: bool, busca: Entity<Entrada>, escolhido: usize, rola: ScrollHandle }
impl Geral {
    pub fn nova(cx: &mut Context<Janela>) -> Self {
        let busca = cx.new(|cx| { let mut e = Entrada::nova(tr("Buscar passo, conquista, item ou visual"), Some(LUPA), 60, cx); e.solta = true; e });
        cx.subscribe(&busca, |e: &mut Janela, _, m: &Mudou, cx| match m { Mudou::Texto => { e.busca_geral.escolhido = 0; e.busca_geral.rola.set_offset(Point::default()); cx.notify() } Mudou::Enter => e.vai_achado(e.busca_geral.escolhido, cx) }).detach();
        Geral { aberta: false, busca, escolhido: 0, rola: ScrollHandle::new() }
    }
}
enum Fig { Traco(&'static str), Capa(u32), Coisa(Figura), Conquista(Value) }
#[derive(Clone)]
enum Faz { Estante(usize), Aba(Aba), Modo(&'static str), Layout(&'static str), Biblioteca, Cores, Jogo(String), Ficha(String), Item(usize) }
struct Achado { fig: Fig, nome: String, sub: String, faz: Faz }

impl Janela {
    fn achados(&self, cx: &App) -> Vec<Achado> {
        let q = norm(self.busca_geral.busca.read(cx).texto.trim());
        let p: Vec<&str> = q.split_whitespace().collect();
        let bate = |t: &[&str]| { let n = norm(&t.join(" ")); p.iter().all(|x| n.contains(x)) };
        let mut l = vec![];
        let mut poe = |fig, nome: &str, sub: &str, faz| l.push(Achado { fig, nome: nome.into(), sub: sub.into(), faz });
        let v = self.app.jogos.iter().find(|j| j.id == self.jogo).map(|j| &j.view);
        if let Some(v) = v {
            for (k, (c, n, d)) in ESTANTES.iter().enumerate() { if (*c == "conquistas" || !lista(&v[*c]).is_empty()) && bate(&[tr(n)]) { poe(Fig::Traco(d), tr(n), tr("Ir para"), Faz::Estante(k)); } }
            for (a, n, d) in self.abas().into_iter().skip(1) { if bate(&[&n]) { poe(Fig::Traco(d), &n, tr("Ir para"), Faz::Aba(a)); } }
        }
        if !p.is_empty() {
            for (m, n) in MODOS { if bate(&[tr("modo visual tema"), tr(n)]) { poe(Fig::Traco(VISUAL), tr(n), tr("Modo"), Faz::Modo(m)); } }
            for (k, n, _) in LAYOUTS { if bate(&[tr("layout visual tema"), tr(n)]) { poe(Fig::Traco(VISUAL), tr(n), tr("Layout"), Faz::Layout(k)); } }
            if bate(&[tr("biblioteca jogos instalar remover")]) { poe(Fig::Traco(LIVROS), tr("Biblioteca"), tr("Ir para"), Faz::Biblioteca); }
            if bate(&[tr("personalizar cores visual tema paleta")]) { poe(Fig::Traco(PINCEL), tr("Personalizar cores"), tr("Visual"), Faz::Cores); }
        }
        for j in &self.app.jogos { let n = j.view["jogo"].as_str().unwrap_or(""); if j.id != self.jogo && bate(&[n]) { poe(Fig::Capa(j.appid), n, tr("Jogo"), Faz::Jogo(j.id.clone())); } }
        let Some(v) = v else { return l };
        let s = |x: &Value, k: &str| x[k].as_str().unwrap_or("").to_string();
        let mut n = 0;
        for o in lista(&v["fases"]).iter().flat_map(|f| lista(&f["passos"])) {
            let feito = o["feito"] == true;
            if if p.is_empty() { !feito && n < 9 - l.len().min(9) } else { l.len() < 40 && bate(&[&s(o, "nome"), &s(o, "local"), &s(o, "da")]) } {
                n += 1;
                let sub = format!("{}, {}{}", tr("Passo"), s(o, "local"), if feito { tr(", feito") } else { "" });
                let fig = self.fig_passo(o, cx).map_or(Fig::Traco(ESTANTES[0].2), |f| Fig::Coisa(f.0));
                l.push(Achado { fig, nome: s(o, "nome"), sub, faz: Faz::Ficha(format!("p:{}", texto(&o["id"]))) });
                if p.is_empty() && l.len() >= 9 { break }
            }
        }
        if p.is_empty() { return l }
        for c in lista(&v["conquistas"]) { if l.len() < 40 && bate(&[&s(c, "pt"), &s(c, "dica")]) { l.push(Achado { fig: Fig::Conquista(c.clone()), nome: s(c, "pt"), sub: format!("{}{}", tr("Conquista"), if c["done"] == true { tr(", feita") } else { "" }), faz: Faz::Ficha(format!("c:{}", s(c, "id"))) }); } }
        if let Some(m) = self.mapa_de(&self.jogo) { let m = m.read(cx); for (k, i) in m.m.itens.iter().enumerate() { if l.len() >= 40 { break } if p.iter().all(|x| i.b.contains(x)) { l.push(Achado { fig: Fig::Coisa(m.fig_item(k)), nome: i.n.clone(), sub: tr(&m.m.perfil.cats[i.g].n).into(), faz: Faz::Item(k) }); } } }
        l
    }
    pub fn abre_geral(&mut self, cx: &mut Context<Self>) {
        if self.busca_geral.aberta { return self.fecha_geral(cx) }
        self.busca_geral.aberta = true;
        self.busca_geral.escolhido = 0;
        self.busca_geral.busca.update(cx, |b, cx| { b.dica = tr("Buscar passo, conquista, item ou visual").into(); b.poe("", cx) });
        self.foca = Some(self.busca_geral.busca.focus_handle(cx));
        cx.notify();
    }
    pub fn fecha_geral(&mut self, cx: &mut Context<Self>) { self.busca_geral.aberta = false; self.foca = Some(self.foco.clone()); cx.notify(); }
    fn vai_achado(&mut self, k: usize, cx: &mut Context<Self>) {
        let Some(f) = self.achados(cx).get(k).map(|a| a.faz.clone()) else { return };
        self.fecha_geral(cx);
        self.fecha_dialogo(cx);
        self.inicio.ficha = None;
        match f {
            Faz::Estante(k) => { self.vai(Aba::Inicio, cx); self.inicio.rumo = Some(k); }
            Faz::Aba(a) => self.vai(a, cx), Faz::Modo(m) => self.escolhe_modo(m, cx), Faz::Layout(l) => self.escolhe_layout(l, cx), Faz::Biblioteca => self.abre_biblioteca(cx), Faz::Cores => if !self.visuais.cores { self.abre_cores(cx) }, Faz::Jogo(j) => self.escolhe(&j, cx), Faz::Ficha(k) => self.inicio.ficha = Some(k),
            Faz::Item(i) => if let Some(m) = self.mapa_de(&self.jogo).cloned() { m.update(cx, |m, cx| m.abre(Aberta::Item(i), cx)); },
        }
        cx.notify();
    }
    pub fn tela_geral(&mut self, w: &Window, t: &Tema, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.busca_geral.aberta { return None }
        let l = self.achados(cx);
        let (s3, on, n) = (t.s3, self.busca_geral.escolhido, l.len());
        let vazio = l.is_empty();
        let linhas: Vec<_> = l.into_iter().enumerate().map(|(k, a)| {
            let quadro = |i: Option<std::sync::Arc<RenderImage>>| div().flex_none().size(px(34.)).rounded(px(6.)).bg(t.s3).children(i.map(|i| img(i).size_full().rounded(px(6.)).object_fit(ObjectFit::Cover)));
            let fig = match &a.fig { Fig::Traco(d) => div().flex_none().w(px(34.)).flex().justify_center().child(ic(d, 20., t.suave)), Fig::Capa(id) => { let i = self.app.arte(*id, nucleo::steam::CAPA).and_then(|p| crate::imagens::Imagens::pega(cx, &p, (110. * w.scale_factor()) as u32, crate::imagens::Trato::Normal)); quadro(i) } Fig::Coisa(f) => Mapa::figura(f, 34., false, t, cx), Fig::Conquista(c) => { let i = self.foto_conquista(c, 34., w, cx); quadro(i) } };
            div().id(("achado", k)).flex().items_center().gap(px(14.)).px_3().py(px(7.)).rounded(px(10.)).cursor_pointer().when(k == on, |d| d.bg(s3)).hover(move |x| x.bg(s3)).child(fig).child(div().flex_1().min_w_0().child(div().font_weight(FontWeight::SEMIBOLD).truncate().child(a.nome)).child(div().text_size(px(13.)).text_color(t.suave).truncate().child(a.sub))).on_click(cx.listener(move |e, _, _, cx| e.vai_achado(k, cx)))
        }).collect();
        let d = div().id("geral").occlude().flex().flex_col().w(px(620.)).max_w(relative(0.94)).max_h(relative(0.7)).overflow_hidden().rounded(px(28.)).bg(t.papel).border_1().border_color(t.risco).shadow(sombra(t))
            .on_action(cx.listener(move |e, _: &Baixo, _, cx| { let g = &mut e.busca_geral; g.escolhido = (g.escolhido + 1).min(n.saturating_sub(1)); g.rola.scroll_to_item(g.escolhido); cx.notify() })).on_action(cx.listener(|e, _: &Cima, _, cx| { let g = &mut e.busca_geral; g.escolhido = g.escolhido.saturating_sub(1); g.rola.scroll_to_item(g.escolhido); cx.notify() }))
            .child(div().flex_none().px_5().py_2().text_size(px(18.)).border_b_1().border_color(t.risco).child(self.busca_geral.busca.clone()))
            .child(div().id("achou").flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.busca_geral.rola).p_2().text_size(px(15.)).children(linhas).when(vazio, |d| d.child(div().p_4().text_color(t.suave).child(tr("Nada com esse nome.")))));
        let alto = w.viewport_size().height;
        Some(deferred(div().id("geral-fundo").absolute().inset_0().occlude().flex().flex_col().items_center().pt(alto * 0.12).bg(t.atras).on_click(cx.listener(|e, _, _, cx| e.fecha_geral(cx))).child(d.on_click(|_, _, cx| cx.stop_propagation()))).with_priority(5).into_any_element())
    }
}
