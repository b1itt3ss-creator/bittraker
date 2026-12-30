//! As fichas que abrem por cima de tudo: um item, com onde conseguir, e uma missão do diário.
use crate::extras::{Bloco, Linha, Vai, linha};
use crate::frases::{self, junta, mil, numero};
use crate::mapa::Mapa;
use crate::pecas::*;
use crate::tema::{Tema, h, tema};
use gpui::{prelude::*, *};
use idioma::{tf, tr};

#[derive(Clone, Copy, PartialEq)]
pub enum Aberta { Item(usize), Missao(usize) }
fn sem_repetir(l: [&str; 2]) -> String { if l[0] == l[1] { l[0].into() } else { junta(&l) } }

impl Mapa {
    pub fn abre(&mut self, a: Aberta, cx: &mut Context<Self>) { self.aberta = Some(a); self.aberto = false; self.rola_ficha.set_offset(Point::default()); cx.notify(); }
    /// Mostra no mapa todos os lugares de um item, a começar por um que falta. Sem lugar nenhum, abre a ficha dele.
    pub fn mostra_item(&mut self, i: usize, cx: &mut Context<Self>) {
        let l: Vec<_> = self.m.itens[i].m.iter().copied().filter(|&k| self.m.marcas[k].p.is_some()).collect();
        let Some(&k) = l.iter().find(|&&k| !self.m.feita(k)).or(l.first()) else { return self.abre(Aberta::Item(i), cx) };
        let todos = l.iter().filter_map(|&k| self.m.marcas[k].p.map(|p| (p.x, p.y, p.camada))).collect::<Vec<_>>();
        let nome = self.m.itens[i].n.clone();
        if todos.len() > 1 { self.realca(nome, todos, cx); } else { self.tira_destaque(); }
        self.focar(k, cx);
    }
    pub fn vai(&mut self, v: &Vai, nome: String, cx: &mut Context<Self>) { match v { Vai::Ponto(k) => self.focar(*k, cx), Vai::Pontos(l) => self.realca(nome, l.clone(), cx), Vai::Missao(q) => self.abre(Aberta::Missao(*q), cx) } }
    /// Os blocos como elementos. `n` separa os ids de quem chama; `nome` é o que o mapa mostra ao realçar vários pontos.
    pub fn blocos(&mut self, l: Vec<Bloco>, n: usize, nome: &str, t: &Tema, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut r = vec![];
        for (b, bloco) in l.into_iter().enumerate() {
            let id = |k: usize| n * 100_000 + b * 1000 + k;
            r.push(match bloco {
                Bloco::Titulo(x) => div().mt_1().font_weight(FontWeight::BOLD).text_size(px(16.)).child(x).into_any_element(),
                Bloco::Texto(x) => div().child(x).into_any_element(),
                Bloco::Suave(x) => div().text_color(t.suave).child(x).into_any_element(),
                Bloco::Efeitos(l) => div().flex().flex_col().gap(px(2.)).children(l.into_iter().map(|x| div().flex().gap_2().child("•").child(div().flex_1().min_w_0().child(x)))).into_any_element(),
                Bloco::Itens(l) => { let mut d = div().flex().flex_col(); for (k, x) in l.into_iter().enumerate() { d = d.child(match x.item { Some(i) => { let f = self.fig_item(i); Self::linha_res(("bloco", id(k)), &f, x.nome, x.sub, x.feito, t, cx).on_click(cx.listener(move |s, _, _, cx| s.abre(Aberta::Item(i), cx))).into_any_element() } None => self.linha_simples(x, id(k), nome, t, cx).into_any_element() }); } d.into_any_element() }
                Bloco::Linhas(l) => { let mut d = div().flex().flex_col(); for (k, x) in l.into_iter().enumerate() { d = d.child(self.linha_simples(x, id(k), nome, t, cx)); } d.into_any_element() }
                Bloco::Historia(titulo, l) => {
                    let (on, suave) = (self.aberto, t.suave);
                    div().mt_1().flex().flex_col().gap_2().child(div().id(("historia", id(0))).flex().items_center().gap_1().text_color(suave).cursor_pointer().child(ic(if on { BAIXO } else { VAI }, 14., suave)).child(tr(titulo)).on_click(cx.listener(|s, _, _, cx| { s.aberto ^= true; cx.notify() }))).when(on, |d| d.children(l.into_iter().map(|x| div().max_w(px(560.)).child(x)))).into_any_element()
                }
            });
        }
        r
    }
    /// Uma linha sem figura: o que é, onde fica e o botão que leva lá.
    fn linha_simples(&mut self, x: Linha, id: usize, nome: &str, t: &Tema, cx: &mut Context<Self>) -> Div {
        let missao = matches!(x.vai, Some(Vai::Missao(_)));
        let nome = nome.to_string();
        div().flex().items_center().gap_3().py_2().border_b_1().border_color(t.risco).when(x.feito, |e| e.child(ic(VISTO, 18., t.tinta)))
            .child(div().flex_1().min_w_0().when(x.feito, |e| e.text_color(t.suave)).child(div().font_weight(FontWeight::SEMIBOLD).line_height(relative(1.35)).child(x.nome)).when(!x.sub.is_empty(), |d| d.child(div().text_size(px(13.)).text_color(t.suave).child(x.sub))))
            .children(x.vai.map(|v| self.leva(("leva", id), tr(if missao { "Ver missão" } else { "Ver no mapa" }), t).on_click(cx.listener(move |s, _, _, cx| s.vai(&v, nome.clone(), cx)))))
    }
    /// Um texto que se clica.
    pub fn leva(&self, id: impl Into<ElementId>, texto: impl Into<SharedString>, t: &Tema) -> Stateful<Div> { div().id(id).flex_none().text_size(px(13.8)).text_color(t.tinta).font_weight(FontWeight::SEMIBOLD).cursor_pointer().hover(|x| x.underline()).child(texto.into()) }
    fn selo(sim: bool, texto: String, t: &Tema) -> Div { div().flex().child(div().px_3().py_1().rounded(px(8.)).text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).map(|e| if sim { e.bg(t.cor).text_color(t.escuro) } else { e.bg(t.s3) }).child(texto)) }
    fn onde_do_item(&self, i: usize) -> Vec<Bloco> {
        let (m, x) = (&self.m, &self.m.itens[i]);
        let mut l: Vec<Linha> = vec![];
        let mut ms = x.m.clone();
        ms.sort_by_key(|&k| m.feita(k));
        for &k in ms.iter().take(60) {
            let a = &m.marcas[k];
            let onde = sem_repetir([&a.l, &a.r]);
            let q: u32 = a.i.iter().filter(|y| y.0 == i).map(|y| y.1).sum();
            l.push(Linha { feito: a.i.iter().filter(|y| y.0 == i).all(|y| m.flag(y.2)), vai: a.p.map(|_| Vai::Ponto(k)), ..linha(if onde.is_empty() { tr("Lugar não informado pelo jogo").into() } else { onde }, format!("{}{}{}", frases::como(&m.perfil, a), a.nota, if q > 1 { format!(", ×{q}") } else { String::new() })) });
        }
        if ms.len() > 60 { l.push(linha(tf!("e mais {} lugares", ms.len() - 60), "")); }
        for v in &x.v { if let Some(j) = m.lojas.get(v.loja) { l.push(Linha { vai: m.marcas.iter().position(|m| m.loja == Some(v.loja)).map(Vai::Ponto), ..linha(j.n.clone(), format!("{}. {}", frases::vende(&m.perfil, v), j.l)) }); } }
        for &(q, certo) in &x.pm { l.push(Linha { vai: Some(Vai::Missao(q)), ..linha(m.missoes[q].n.clone(), format!("{}{}", tr("Recompensa de missão"), if certo { "" } else { tr(", conforme a escolha ou o sorteio") })) }); }
        if !x.e.is_empty() { l.push(Linha { vai: Some(Vai::Pontos(x.e.clone())), ..linha(format!("{} {}%", tr("Derrubado por inimigos, chance de até"), numero(x.chance)), tf!("{} lugares no mapa", mil(x.e.len()))) }); }
        if !x.c.is_empty() { l.push(Linha { vai: Some(Vai::Pontos(x.c.clone())), ..linha(tr("Colhido no cenário"), tf!("{} lugares no mapa", mil(x.c.len()))) }); }
        let fonte = m.tem_fonte(i);
        if l.is_empty() && fonte { return vec![]; }
        if l.is_empty() { l.push(linha(m.perfil.txt("sem"), "")); }
        vec![Bloco::Titulo(tr("Onde conseguir").into()), Bloco::Linhas(l)]
    }
    fn caixa(&self, topo: Div, t: &Tema, cx: &mut Context<Self>) -> Stateful<Div> {
        let fecha = redondo("fecha-item", X, 34., t).on_click(cx.listener(|s, _, _, cx| { s.aberta = None; cx.notify() }));
        div().id("item").occlude().flex().flex_col().gap_3().w(px(620.)).max_w(relative(0.94)).max_h(relative(0.86)).overflow_y_scroll().track_scroll(&self.rola_ficha).p_6().rounded(px(28.)).bg(t.papel).border_1().border_color(t.risco).shadow(sombra(t)).child(topo.flex().gap_4().items_start().child(fecha))
    }
    fn ficha_item(&mut self, i: usize, t: &Tema, cx: &mut Context<Self>) -> Stateful<Div> {
        let f = self.fig_item(i);
        let (tem, pego) = (self.m.tem(i), self.m.pego(i));
        let (nome, tipo, r, ef, d, varios) = { let x = &self.m.itens[i]; (x.n.clone(), junta(&[tr(&self.m.perfil.cats[x.g].n), &x.tipo]), x.r.clone(), x.ef.clone(), x.d.clone(), x.m.len() > 1 && x.m.iter().any(|&k| self.m.marcas[k].p.is_some())) };
        let selo = if tem { self.m.perfil.txt_ou("tenho", "Você tem este item") } else if pego { self.m.perfil.txt("ja") } else { self.m.perfil.txt_ou("nao", "Você ainda não tem") }.to_string();
        let topo = div().child(div().p_2().rounded(px(14.)).bg(t.s2).child(Self::figura(&f, 72., false, t, cx))).child(div().flex_1().min_w_0().child(div().text_size(px(23.)).line_height(relative(1.25)).font_weight(FontWeight::BOLD).child(nome.clone())).child(div().text_color(t.suave).child(tipo)));
        let mut l = vec![];
        if !r.is_empty() { l.push(Bloco::Texto(r)); }
        if !ef.is_empty() { l.push(Bloco::Efeitos(ef)); }
        l.extend(self.onde_do_item(i));
        let mut fim = self.m.extra_item(i);
        if !d.is_empty() { fim.push(Bloco::Historia("Descrição do jogo", vec![d])); }
        let c = self.caixa(topo, t, cx).child(Self::selo(pego, selo, t)).children(self.blocos(l, 1, &nome, t, cx));
        let c = if varios { c.child(div().flex().child(botao("todos-item", tr("Ver todos no mapa"), false, t).on_click(cx.listener(move |s, _, _, cx| s.mostra_item(i, cx))))) } else { c };
        c.children(self.blocos(fim, 2, &nome, t, cx))
    }
    /// Uma missão numa lista: o nome abre a ficha dela.
    pub fn linha_missao(&mut self, k: usize, t: &Tema, cx: &mut Context<Self>) -> Stateful<Div> {
        let q = &self.m.missoes[k];
        let (feita, nome, n, img) = (self.m.missao_feita(k), q.n.clone(), q.premios.len(), q.img);
        let sub = if !q.s.is_empty() { q.s.clone() } else if n > 0 { format!("{n} {}", tr(if n > 1 { "recompensas" } else { "recompensa" })) } else { String::new() };
        let fig = img.map(|i| { let f = self.fig_item(i); Self::figura(&f, 36., feita, t, cx) });
        div().id(("missao", k)).flex().items_center().gap_3().h(px(56.)).border_b_1().border_color(t.risco).cursor_pointer().when(feita, |d| d.child(ic(VISTO, 18., t.tinta))).children(fig)
            .child(div().flex_1().min_w_0().when(feita, |e| e.text_color(t.suave)).child(div().font_weight(FontWeight::SEMIBOLD).truncate().hover(|x| x.underline()).child(nome)).when(!sub.is_empty(), |d| d.child(div().text_size(px(13.)).text_color(t.suave).truncate().child(sub)))).on_click(cx.listener(move |s, _, _, cx| s.abre(Aberta::Missao(k), cx)))
    }
    fn ficha_missao(&mut self, k: usize, t: &Tema, cx: &mut Context<Self>) -> Stateful<Div> {
        let feita = self.m.missao_feita(k);
        let (nome, c, pai, subs) = { let q = &self.m.missoes[k]; (q.n.clone(), q.c.clone(), q.pai, q.subs.clone()) };
        let selo = if feita { self.m.perfil.txt_ou("fechada", "Encerrada nesta campanha") } else { self.m.perfil.txt_ou("aberta", "Ainda não encerrada") }.to_string();
        let topo = div().child(div().flex_1().min_w_0().child(div().text_size(px(23.)).line_height(relative(1.25)).font_weight(FontWeight::BOLD).child(nome.clone())).child(div().text_color(t.suave).child(c)));
        let extra = self.m.extra_missao(k);
        let mut d = self.caixa(topo, t, cx).child(Self::selo(feita, selo, t)).children(self.blocos(extra, 3, &nome, t, cx));
        if let Some(p) = pai { let n = self.m.missoes[p].n.clone(); d = d.child(div().flex().flex_wrap().gap_1().child(tr("Parte de")).child(self.leva("pai", n, t).text_size(px(15.)).on_click(cx.listener(move |s, _, _, cx| s.abre(Aberta::Missao(p), cx))))); }
        if !subs.is_empty() { d = d.child(div().mt_1().font_weight(FontWeight::BOLD).text_size(px(16.)).child(tr("Partes"))); for s in subs { d = d.child(self.linha_missao(s, t, cx)); } }
        let m = &self.m;
        let q = &m.missoes[k];
        let mut l = vec![];
        let onde: Vec<Linha> = q.p.iter().filter(|&&k| m.marcas[k].p.is_some()).map(|&k| { let a = &m.marcas[k]; Linha { vai: Some(Vai::Ponto(k)), ..linha(junta(&[&a.l, &a.r]), if !a.i.is_empty() || !m.perfil.inteiro { a.d.clone() } else { a.n.clone() }) } }).collect();
        if !onde.is_empty() { l.push(Bloco::Titulo(tr("Onde").into())); l.push(Bloco::Linhas(onde)); }
        if !q.premios.is_empty() { l.push(Bloco::Titulo(tr("Recompensas").into())); l.push(Bloco::Itens(q.premios.iter().map(|&(i, certo)| { let p = m.pego(i); Linha { item: Some(i), feito: p, ..linha(m.itens[i].n.clone(), tr(if p { "Você já tem" } else if certo { "Garantida" } else { "Depende da escolha ou do sorteio" })) } }).collect())); }
        if !q.passos.is_empty() { l.push(Bloco::Historia("Diário completo (conta a história)", q.passos.clone())); }
        d.children(self.blocos(l, 4, &nome, t, cx))
    }
    /// A ficha aberta, por cima da janela inteira.
    pub fn ficha_aberta(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = tema(cx);
        let d = match self.aberta? { Aberta::Item(i) => self.ficha_item(i, &t, cx), Aberta::Missao(q) => self.ficha_missao(q, &t, cx) };
        Some(deferred(div().id("item-fundo").absolute().inset_0().occlude().flex().items_center().justify_center().bg(h(0x06070aa6)).on_click(cx.listener(|s, _, _, cx| { s.aberta = None; cx.notify() })).child(d.on_click(|_, _, cx| cx.stop_propagation()))).with_priority(4).into_any_element())
    }
}
