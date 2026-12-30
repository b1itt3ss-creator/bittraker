//! As abas Itens e Missões: as categorias em cima, a busca, o filtro e a lista.
use crate::entrada::{Entrada, Mudou};
use crate::fichas::Aberta;
use crate::frases::mil;
use crate::mapa::Mapa;
use crate::mundo::norm;
use crate::pecas::*;
use crate::tema::{Tema, tema};
use gpui::{prelude::*, *};
use idioma::tr;

pub struct Lista { /** A aba das missões, e não a dos itens. */ missoes: bool, item: Option<usize>, missao: String, /** 0 falta, 1 tem, 2 todos. */ filtro: u8, pub busca: Entity<Entrada>, rola: UniformListScrollHandle, grupos: ScrollHandle }
impl Lista {
    pub fn nova(cx: &mut Context<Mapa>) -> Self {
        let busca = cx.new(|cx| Entrada::nova("", Some(LUPA), 60, cx));
        cx.subscribe(&busca, |s: &mut Mapa, _, _: &Mudou, cx| { s.lista.rola.scroll_to_item(0, ScrollStrategy::Top); cx.notify() }).detach();
        Lista { missoes: false, item: None, missao: String::new(), filtro: 0, busca, rola: UniformListScrollHandle::new(), grupos: ScrollHandle::new() }
    }
}
impl Mapa {
    pub fn tela_lista(&mut self, missoes: bool, w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = tema(cx);
        if self.lista.missoes != missoes { self.lista.missoes = missoes; self.lista.filtro = 0; self.lista.rola.scroll_to_item(0, ScrollStrategy::Top); self.lista.busca.update(cx, |b, cx| b.poe("", cx)); }
        let dica = if missoes { self.m.perfil.txt_ou("busca", "Buscar em todas as missões") } else { tr("Buscar em todos os itens") }.to_string();
        self.lista.busca.update(cx, |b, _| b.dica = dica.into());
        let q = norm(self.lista.busca.read(cx).texto.trim());
        let q: Vec<&str> = q.split_whitespace().collect();
        let filtro = self.lista.filtro;
        let nomes = if missoes { [self.m.perfil.txt_ou("abertas", "Abertas"), self.m.perfil.txt_ou("fechadas", "Encerradas"), tr("Todas")] } else { [tr("Não tenho"), tr("Tenho"), tr("Todos")] }.map(str::to_string);
        let (pastilhas, titulo, l) = if missoes { self.das_missoes(&q, &t, cx) } else { self.dos_itens(&q, &t, cx) };
        let abas = div().flex().gap_1().p_1().rounded(px(20.)).bg(t.s2).children(nomes.into_iter().enumerate().map(|(k, n)| folha(("f-itens", k), n, filtro as usize == k, &t).on_click(cx.listener(move |s, _, _, cx| { s.lista.filtro = k as u8; s.lista.rola.scroll_to_item(0, ScrollStrategy::Top); cx.notify() }))));
        let largo = w.viewport_size().width.as_f32();
        let margem = if largo < 760. { 16. } else { 56. };
        let util = largo - margem * 2.;
        // Quantas cabem lado a lado, com a mesma conta da grade: largura mínima e vão.
        let (minimo, vao, alto) = if missoes { (320., 24., 60.) } else { (156., 16., 206.) };
        let cols = (((util + vao) / (minimo + vao)).floor() as usize).max(1);
        let cada = (util - vao * (cols - 1) as f32) / cols as f32;
        let corpo = if l.is_empty() {
            div().px(px(margem)).text_color(t.suave).child(tr(if missoes || filtro != 0 { if missoes { "Nada por aqui." } else { "Nada por aqui ainda." } } else { "Você tem tudo daqui." })).into_any_element()
        } else {
            let linhas = l.len().div_ceil(cols);
            uniform_list("g-itens", linhas + 1, cx.processor(move |s, r: std::ops::Range<usize>, _, cx| r.map(|n| {
                let mut d = div().h(px(alto)).w_full().px(px(margem)).flex().gap(px(vao));
                // A última linha é só folga, para a barra de baixo não cobrir nada.
                if n < linhas { for &k in &l[n * cols..((n + 1) * cols).min(l.len())] { d = d.child(div().w(px(cada)).flex_none().child(if missoes { s.linha_missao(k, &tema(cx), cx).into_any_element() } else { s.cartinha(k, &tema(cx), cx).into_any_element() })); } }
                d
            }).collect::<Vec<_>>())).flex_1().track_scroll(&self.lista.rola).into_any_element()
        };
        div().size_full().flex().flex_col().pt(px(84.))
            .child(div().id("grupos").flex_none().flex().flex_wrap().items_center().gap_x(px(6.)).gap_y_2().max_h(relative(0.36)).overflow_y_scroll().track_scroll(&self.lista.grupos).px(px(margem)).py(px(6.)).children(pastilhas))
            .child(div().flex_none().flex().flex_wrap().items_center().justify_between().gap_3().px(px(margem)).pt_4().pb(px(14.)).child(div().w(px(360.)).max_w_full().child(self.lista.busca.clone())).child(abas))
            .child(div().flex_none().px(px(margem)).pb(px(14.)).text_color(t.suave).child(titulo)).child(corpo).into_any_element()
    }
    fn pastilha(id: impl Into<ElementId>, nome: String, (a, b): (usize, usize), on: bool, t: &Tema) -> Stateful<Div> {
        let s2 = t.s3;
        div().id(id).flex().flex_none().items_center().gap_2().px_4().py_2().rounded(px(20.)).cursor_pointer().whitespace_nowrap().map(|d| if on { d.bg(t.forte).text_color(t.sobre).font_weight(FontWeight::SEMIBOLD) } else { d.bg(t.peca).hover(move |x| x.bg(s2)) }).child(nome).child(div().text_size(px(13.)).map(|d| if on { d.opacity(0.75) } else { d.text_color(t.suave) }).child(format!("{a}/{b}")))
    }
    fn dos_itens(&mut self, q: &[&str], t: &Tema, cx: &mut Context<Self>) -> (Vec<AnyElement>, String, Vec<usize>) {
        let m = &self.m;
        let mut por = vec![(0, 0); m.perfil.cats.len()];
        let pego: Vec<bool> = (0..m.itens.len()).map(|k| m.pego(k)).collect();
        for (k, i) in m.itens.iter().enumerate() { por[i.g].1 += 1; if pego[k] { por[i.g].0 += 1; } }
        let g = self.lista.item.unwrap_or(m.perfil.primeira);
        let mut l: Vec<usize> = (0..m.itens.len()).filter(|&k| { let i = &m.itens[k]; (if q.is_empty() { i.g == g } else { q.iter().all(|x| i.b.contains(x)) }) && (self.lista.filtro == 2 || pego[k] == (self.lista.filtro == 1)) }).collect();
        if q.is_empty() { l.sort_by(|&a, &b| { let (a, b) = (&m.itens[a], &m.itens[b]); a.s.cmp(&b.s).then(a.o.total_cmp(&b.o)) }); } else { l.sort_by(|&a, &b| crate::ler::natural(&m.itens[a].n, &m.itens[b].n)); }
        let mut p = vec![];
        for gr in m.perfil.grupos.iter().filter(|g| g.tem.start >= m.perfil.de_item && m.perfil.de_caixa(g.tem.start)) {
            let mut l: Vec<_> = gr.tem.clone().filter(|&k| por[k].1 > 0).map(|k| Self::pastilha(("gi", k), tr(&m.perfil.cats[k].n).into(), por[k], q.is_empty() && k == g, t).on_click(cx.listener(move |s, _, _, cx| { s.lista.item = Some(k); s.lista.busca.update(cx, |b, cx| b.poe("", cx)); s.lista.rola.scroll_to_item(0, ScrollStrategy::Top); cx.notify() }))).collect();
            if l.is_empty() { continue }
            // O nome do grupo nunca fica sozinho no fim da linha.
            let primeiro = l.remove(0);
            p.push(div().flex().flex_none().items_center().gap(px(6.)).when(!p.is_empty(), |d| d.ml(px(14.))).child(div().text_size(px(14.)).font_weight(FontWeight::BOLD).text_color(t.suave).whitespace_nowrap().pr(px(6.)).child(tr(&gr.n).to_string())).child(primeiro).into_any_element());
            p.extend(l.into_iter().map(|x| x.into_any_element()));
        }
        (p, format!("{}: {} {}", if q.is_empty() { tr(&m.perfil.cats[g].n) } else { tr("Resultado da busca") }, mil(l.len()), tr(if l.len() == 1 { "item" } else { "itens" })), l)
    }
    fn das_missoes(&mut self, q: &[&str], t: &Tema, cx: &mut Context<Self>) -> (Vec<AnyElement>, String, Vec<usize>) {
        let m = &self.m;
        let ver = m.missoes_visiveis();
        let feita: Vec<bool> = (0..m.missoes.len()).map(|k| m.missao_feita(k)).collect();
        let mut cs: Vec<(&str, usize, usize)> = vec![];
        for &k in &ver { let c = m.missoes[k].c.as_str(); let n = cs.iter().position(|x| x.0 == c).unwrap_or_else(|| { cs.push((c, 0, 0)); cs.len() - 1 }); cs[n].2 += 1; cs[n].1 += feita[k] as usize; }
        let g = cs.iter().find(|c| c.0 == self.lista.missao).or(cs.first()).map_or(String::new(), |c| c.0.to_string());
        let l: Vec<usize> = ver.iter().copied().filter(|&k| { let x = &m.missoes[k]; (if q.is_empty() { x.c == g } else { let n = norm(&x.n); q.iter().all(|y| n.contains(y)) }) && (self.lista.filtro == 2 || feita[k] == (self.lista.filtro == 1)) }).collect();
        let p = cs.iter().enumerate().map(|(n, &(c, a, b))| { let nome = c.to_string(); Self::pastilha(("gm", n), nome.clone(), (a, b), q.is_empty() && c == g, t).on_click(cx.listener(move |s, _, _, cx| { s.lista.missao = nome.clone(); s.lista.busca.update(cx, |b, cx| b.poe("", cx)); s.lista.rola.scroll_to_item(0, ScrollStrategy::Top); cx.notify() })).into_any_element() }).collect();
        let nome = if l.len() == 1 { m.perfil.txt_ou("um", "missão") } else { m.perfil.txt_ou("mais", "missões") };
        (p, format!("{}: {} {nome}", if q.is_empty() { &g } else { tr("Resultado da busca") }, l.len()), l)
    }
    fn cartinha(&mut self, k: usize, t: &Tema, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (f, pego, s3) = (self.fig_item(k), self.m.pego(k), t.s3);
        div().id(("cartinha", k)).h(px(190.)).pt(px(17.)).px_3().rounded(px(22.)).bg(t.peca).cursor_pointer().hover(move |x| x.bg(s3)).flex().flex_col().items_center().gap_2().overflow_hidden().child(div().when(!pego, |d| d.opacity(0.75)).child(Self::figura(&f, 108., !pego, t, cx)))
            .child(div().w_full().text_center().text_size(px(13.5)).line_height(relative(1.3)).font_weight(FontWeight::SEMIBOLD).line_clamp(3).text_color(if pego { t.texto } else { t.suave }).child(self.m.itens[k].n.clone())).on_click(cx.listener(move |s, _, _, cx| s.abre(Aberta::Item(k), cx)))
    }
}
