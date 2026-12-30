//! Tudo sobre um item: se a pessoa tem, onde conseguir e a descrição do jogo.
use crate::frases;
use crate::mapa::Mapa;
use crate::pecas::*;
use crate::tema::{Tema, h};
use gpui::{prelude::*, *};
use idioma::{tf, tr};

impl Mapa {
    pub fn mostra_item(&mut self, i: usize, cx: &mut Context<Self>) {
        let l: Vec<_> = self.m.itens[i].m.iter().copied().filter(|&k| self.m.marcas[k].p.is_some()).collect();
        let Some(&k) = l.iter().find(|&&k| !self.m.feita(k)).or(l.first()) else { return };
        self.item = None;
        let todos = l.iter().filter_map(|&k| self.m.marcas[k].p.map(|p| (p.x, p.y, p.camada))).collect::<Vec<_>>();
        let nome = self.m.itens[i].n.clone();
        if todos.len() > 1 { self.realca(nome, todos, cx); }
        self.focar(k, cx);
    }
    pub fn ver_item(&mut self, t: &Tema, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let i = self.item?;
        let f = self.fig_item(i);
        let x = &self.m.itens[i];
        let (tem, pego) = (self.m.tem(i), self.m.pego(i));
        let fecha = redondo("fecha-item", X, 34., t).on_click(cx.listener(|s, _, _, cx| { s.item = None; cx.notify() }));
        let mut d = div().id("item").occlude().flex().flex_col().gap_3().w(px(620.)).max_w(relative(0.94)).max_h(relative(0.86)).overflow_y_scroll().p_6().rounded(px(24.)).bg(t.papel).border_1().border_color(t.risco).shadow(sombra(t))
            .child(div().flex().gap_4().items_start().child(div().p_2().rounded(px(14.)).bg(t.s2).child(Self::figura(&f, 72., false, t, cx))).child(div().flex_1().min_w_0().child(div().text_size(px(23.)).font_weight(FontWeight::BOLD).child(x.n.clone())).child(div().text_color(t.suave).child(tr(&self.m.perfil.cats[x.g].n).to_string()))).child(fecha))
            .child(div().flex().child(div().px_3().py_1().rounded(px(8.)).text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).map(|e| if pego { e.bg(t.cor).text_color(t.escuro) } else { e.bg(t.s3) }).child(if tem { tr("Você tem este item") } else if pego { self.m.perfil.txt("ja") } else { tr("Você ainda não tem") }.to_string())));
        if !x.r.is_empty() { d = d.child(x.r.clone()); }
        d = d.child(div().font_weight(FontWeight::BOLD).text_size(px(16.)).child(tr("Onde conseguir")));
        let linha = |n: String, s: String| div().flex().items_center().gap_3().py_2().border_b_1().border_color(t.risco).child(div().flex_1().min_w_0().child(div().font_weight(FontWeight::SEMIBOLD).child(n)).child(div().text_size(px(13.)).text_color(t.suave).child(s)));
        let mut ms: Vec<usize> = x.m.clone();
        ms.sort_by_key(|&k| self.m.feita(k));
        for &k in ms.iter().take(60) {
            let m = &self.m.marcas[k];
            let onde = if m.l == m.r || m.r.is_empty() { m.l.clone() } else if m.l.is_empty() { m.r.clone() } else { format!("{}, {}", m.l, m.r) };
            let onde = if onde.is_empty() { tr("Lugar não informado pelo jogo").to_string() } else { onde };
            let feito = self.m.feita(k);
            d = d.child(linha(onde, frases::como(m)).when(feito, |e| e.opacity(0.6).child(ic(VISTO, 18., t.tinta))).when(m.p.is_some(), |e| e.child(botao(("ver", k), tr("Ver no mapa"), false, t).on_click(cx.listener(move |s, _, _, cx| { s.item = None; s.focar(k, cx) })))));
        }
        if ms.len() > 60 { d = d.child(tf!("e mais {} lugares", ms.len() - 60)); }
        for v in &x.v {
            let q = |n: usize| v.get(n).copied().unwrap_or(0);
            let Some(l) = self.m.lojas.get(q(0) as usize) else { continue };
            let marca = self.m.marcas.iter().position(|m| m.loja == Some(q(0) as usize));
            d = d.child(linha(l.n.clone(), format!("{} {}. {}", tr("Vende por"), frases::preco(q(1), q(2)), l.l)).when_some(marca, |e, k| e.child(botao(("loja", q(0) as usize), tr("Ver no mapa"), false, t).on_click(cx.listener(move |s, _, _, cx| { s.item = None; s.focar(k, cx) })))));
        }
        if ms.is_empty() && x.v.is_empty() { d = d.child(div().text_color(t.suave).child(self.m.perfil.txt("sem").to_string())); }
        if ms.iter().filter(|&&k| self.m.marcas[k].p.is_some()).count() > 1 { d = d.child(div().flex().child(botao("todos-item", tr("Ver todos no mapa"), true, t).on_click(cx.listener(move |s, _, _, cx| s.mostra_item(i, cx))))); }
        if !x.d.is_empty() { d = d.child(div().mt_2().text_size(px(14.)).text_color(t.suave).child(x.d.clone())); }
        Some(deferred(div().id("item-fundo").absolute().inset_0().occlude().flex().items_center().justify_center().bg(h(0x06070aa6)).on_click(cx.listener(|s, _, _, cx| { s.item = None; cx.notify() })).child(d.on_click(|_, _, cx| cx.stop_propagation()))).with_priority(3))
    }
}
