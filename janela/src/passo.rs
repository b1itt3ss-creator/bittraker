//! A ficha de um passo, de um item de coleção ou de uma conquista.
use crate::fichas::Aberta;
use crate::frases;
use crate::inicio::{MAPA, lista, perdido, texto};
use crate::mapa::Mapa;
use crate::mundo::Alvo;
use crate::pecas::*;
use crate::relato::De;
use crate::tema::{Tema, h};
use crate::{Aba, Janela};
use gpui::{prelude::*, *};
use idioma::{tf, tr};
use serde_json::{Value, json};

fn t_de<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
impl Janela {
    pub fn acha(&self, k: &str) -> Option<Value> {
        let v = &self.app.jogos.iter().find(|j| j.id == self.jogo)?.view;
        let id = k.get(2..)?;
        match &k[..1] {
            "p" => lista(&v["fases"]).iter().flat_map(|f| lista(&f["passos"])).find(|p| texto(&p["id"]) == id),
            "i" => lista(&v["lendarios"]).iter().flat_map(|g| lista(&g["itens"])).find(|i| t_de(i, "chave") == id),
            _ => lista(&v["conquistas"]).iter().find(|c| t_de(c, "id") == id),
        }.cloned()
    }
    /// Botão com o nome de quem ou do que está ali: abre o mapa no lugar.
    fn lugar(&self, n: usize, e: &Value, t: &Tema, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let p = |k: usize| e["p"][k].as_f64().map(|x| x as f32);
        let (x, y, c, nome) = (p(0)?, p(1)?, p(2)? as usize, t_de(e, "n").to_string());
        self.mapa_de(&self.jogo)?;
        let s3 = t.s3;
        Some(div().id(("lugar", n)).flex().items_center().gap(px(5.)).px(px(9.)).py(px(1.)).rounded_full().bg(t.s2).text_color(t.tinta).text_size(px(13.8)).cursor_pointer().hover(move |x| x.bg(s3)).child(ic(MAPA, 13., t.tinta)).child(nome.clone()).on_click(cx.listener(move |j, _, _, cx| { j.inicio.ficha = None; j.vai(Aba::Mapa, cx); if let Some(m) = j.mapa_de(&j.jogo).cloned() { m.update(cx, |m, cx| m.realca(nome.clone(), vec![(x, y, c)], cx)); } })))
    }
    /// Nos Souls, a fogueira mais perto do ponto de um passo: o lugar, o nome, a que distância e para que lado fica o ponto.
    fn fogueira(&self, p: &Value, cx: &App) -> Option<(Value, String, String)> {
        if !self.jogo.starts_with("darksouls") { return None }
        let m = &self.mapa_de(&self.jogo)?.read(cx).m;
        let a = &m.marcas[m.ponto_do(m.alvo(p)?)?];
        let (o, k) = (a.p?, 1. / m.perfil.cam.first()?.escala);
        if a.t == m.perfil.viagem { return None }
        let alt = |l: &crate::mundo::Lugar| l.alt.unwrap_or(0.);
        let (g, q, x, y, z) = m.viagens.iter().filter_map(|&g| { let g = &m.marcas[g]; let q = g.p.filter(|q| q.camada == o.camada)?; Some((g, q, (o.x - q.x) * k, (o.y - q.y) * k, alt(&o) - alt(&q))) }).min_by(|a, b| a.2.hypot(a.3).hypot(a.4 * 3.).total_cmp(&b.2.hypot(b.3).hypot(b.4 * 3.)))?;
        let d = x.hypot(y);
        let resto = [(d >= 4.).then(|| format!("{} m, {}", frases::mil(d.round() as usize), frases::lado(x, y))), (z.abs() >= 5.).then(|| format!("{} m {}", z.round().abs(), tr(if z > 0. { "acima" } else { "abaixo" })))].into_iter().flatten().collect::<Vec<_>>().join(", ");
        Some((json!([q.x, q.y, q.camada]), g.n.clone(), resto))
    }
    fn no_mapa(&mut self, p: &Value, cx: &mut Context<Self>) {
        let Some(m) = self.mapa_de(&self.jogo).cloned() else { return };
        self.inicio.ficha = None;
        self.vai(Aba::Mapa, cx);
        m.update(cx, |m, cx| match m.m.alvo(p) { Some(Alvo::Ponto(k)) => m.focar(k, cx), Some(Alvo::Item(i)) => m.mostra_item(i, cx), None => {} });
    }
    pub fn ficha(&mut self, w: &mut Window, t: &Tema, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let k = self.inicio.ficha.clone()?;
        let Some(o) = self.acha(&k) else { self.inicio.ficha = None; return None };
        let feito = o["feito"] == true || o["done"] == true;
        let fig = if k.starts_with('c') { Some(div().flex_none().size(px(64.)).rounded(px(12.)).bg(t.s3).children(self.foto_conquista(&o, 64., w, cx).map(|i| img(i).size_full().rounded(px(12.)).grayscale(!feito)))) } else { self.fig_passo(&o, cx).map(|(f, _)| Mapa::figura(&f, 64., false, t, cx)) };
        let sub = match &k[..1] { "p" => t_de(&o, "da").to_string(), "i" => tr(if feito { "Você já tem" } else { "Ainda falta" }).into(), _ if feito => o["when"].as_i64().map_or_else(|| tr("Feita").to_string(), frases::dia), _ => tr("Ainda falta").into() };
        let nome = t_de(&o, if k.starts_with('c') { "pt" } else { "nome" }).to_string();
        let fecha = redondo("fecha-passo", X, 36., t).on_click(cx.listener(|e, _, _, cx| { e.inicio.ficha = None; cx.notify() }));
        let relata = { let k = k.clone(); redondo("relata-passo", BANDEIRA, 36., t).tooltip(dica(tr("Reportar um problema aqui"))).on_click(cx.listener(move |e, _, _, cx| e.abre_relato(Some(De::Ficha(k.clone())), cx))) };
        let mut d = div().id("passo").occlude().flex().flex_col().gap_4().w(px(600.)).max_w(relative(0.94)).max_h(relative(0.88)).overflow_y_scroll().p_6().rounded(px(28.)).bg(t.papel).border_1().border_color(t.risco).shadow(sombra(t))
            .child(div().flex().items_center().gap_4().children(fig).child(div().flex_1().min_w_0().child(div().text_color(t.suave).child(sub)).child(div().text_size(px(24.)).line_height(relative(1.2)).font_weight(FontWeight::BOLD).child(nome))).child(div().flex().child(relata).child(fecha)));
        let onde = match &k[..1] { "p" => t_de(&o, "local"), "i" => t_de(&o, "onde"), _ => { let x = t_de(&o, "dica"); if x.is_empty() { tr("A Steam não mostra a descrição desta.") } else { x } } }.to_string();
        let leva = o["precisa"].is_object().then(|| { let p = &o["precisa"]; let tem = self.app.jogos.iter().find(|j| j.id == self.jogo).and_then(|j| j.view["mochila"][t_de(p, "item")].as_i64()).unwrap_or(0); tf!(" · leve {} {} (você tem {})", p["qtd"], t_de(p, "nome"), tem) }).filter(|_| !feito).unwrap_or_default();
        d = d.child(div().child(onde + &leva));
        let mut n = 100;
        if k.starts_with('p') && !feito {
            if perdido(&o) { let p = t_de(&o, "porque"); d = d.child(aviso(if p.is_empty() { tr("Esta campanha já passou deste ponto.").to_string() } else { format!("{} {p}", tr("Não dá mais neste ciclo.")) }, t)); }
            else if !lista(&o["antes"]).is_empty() { for a in lista(&o["antes"]) { n += 1; let l = self.lugar(n, a, t, cx); d = d.child(aviso(format!("{} {}", tr("Antes disto:"), t_de(a, "diz")), t).children(l)); } }
            else if !t_de(&o, "duvida").is_empty() { d = d.child(aviso(t_de(&o, "duvida").to_string(), t)); }
            else if o["da_pra"] == true { d = d.child(tr("Ainda dá para fazer neste ciclo.")); }
        }
        if k.starts_with('c') && !feito {
            if o["camp"] == true { d = d.child(aviso(tr("O save diz que você já cumpriu esta, mas a Steam não registrou. Isso costuma acontecer com mods ativos."), t)); }
            else if o["perdida"] == true { d = d.child(aviso(tr("A história já passou do ponto em que dava para fazer. Vai precisar de um save anterior ou de outra campanha."), t)); }
            if let (Some(a), Some(b)) = (o["prog"][0].as_f64(), o["prog"][1].as_f64()) { d = d.child(div().child(tf!("{} de {}", a, b)).child(barra((a / b.max(1.)) as f32, t))); }
        }
        if !k.starts_with('c') { if let Some(c) = self.chao(&o, 0, (550., 190.), 14., 1., cx) {
            let p = o.clone();
            d = d.child(div().id("mapinha").relative().flex_none().w_full().h(px(190.)).rounded(px(14.)).overflow_hidden().bg(t.s2).cursor_pointer().child(c).child(div().absolute().left(relative(0.5)).top(relative(0.5)).m(px(-8.)).size(px(16.)).rounded_full().bg(t.cor).border_3().border_color(h(0xffffffff)))
                .child(div().absolute().left(px(10.)).bottom(px(10.)).flex().items_center().gap_2().px_3().py(px(6.)).rounded(px(9.)).bg(h(0x000000b8)).text_color(h(0xffffffff)).text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).child(ic(MAPA, 16., h(0xffffffff))).child(tr("Abrir no mapa"))).on_click(cx.listener(move |e, _, _, cx| e.no_mapa(&p, cx))));
        } }
        if k.starts_with('p') && !feito { if let Some((m, g, resto)) = self.fogueira(&o, cx) { n += 1; let l = self.lugar(n, &json!({ "p": m, "n": g }), t, cx); d = d.child(div().flex().flex_wrap().items_center().gap_2().child(tr("Fogueira mais perto:")).children(l).child(resto)); } }
        if !lista(&o["como"]).is_empty() {
            let mut l = div().flex().flex_col().gap(px(6.));
            for (i, c) in lista(&o["como"]).iter().enumerate() {
                let e = &o["etapas"][i];
                let botao = self.lugar(i, e, t, cx);
                l = l.child(div().flex().gap_2().when(e["ok"] == true, |x| x.text_color(t.suave)).child(div().flex_none().w(px(20.)).child(format!("{}.", i + 1))).child(div().flex_1().min_w_0().child(c.as_str().unwrap_or("").to_string()).children(botao.map(|b| div().flex().mt_1().child(b)))));
            }
            d = d.child(l);
        }
        if !t_de(&o, "aviso").is_empty() { d = d.child(aviso(t_de(&o, "aviso").to_string(), t)); }
        let mut pe = div().flex().flex_wrap().items_center().gap_3();
        if k.starts_with('p') {
            let automatico = self.app.jogos.iter().find(|j| j.id == self.jogo).is_some_and(|j| j.view["automatico"] == true);
            let pela_steam = !lista(&o["auto_mapa"]).is_empty() && lista(&o["auto_mapa"]).iter().all(|c| !c["ach"].is_null());
            if o["auto"] == true { pe = pe.child(div().text_color(t.suave).child(tr(if feito && pela_steam { "Feito, a Steam registrou" } else if feito { "Feito, detectado no save" } else { "Marca sozinho pelo save" }))); }
            else { let (jogo, chave) = (self.jogo.clone(), t_de(&o, "chave").to_string()); pe = pe.child(botao("marca", tr(if feito { "Desmarcar" } else { "Já fiz" }), !feito, t).on_click(cx.listener(move |e, _, _, cx| e.pede(&json!({ "c": "marcar", "jogo": jogo, "chave": chave, "feito": !feito }), cx))));
                if automatico { pe = pe.child(div().text_color(t.suave).child(o["rotuloAuto"].as_str().map_or_else(|| tr("Marca sozinho pelo save").to_string(), str::to_string))); } else if pela_steam { pe = pe.child(div().text_color(t.suave).child(tr("Marca sozinho quando a Steam registrar"))); } }
            if let Some(f) = o["fonte"].as_str().map(str::to_string) { pe = pe.child(div().id("wiki").text_color(t.tinta).font_weight(FontWeight::SEMIBOLD).cursor_pointer().hover(|x| x.underline()).child(tr("Abrir na wiki")).on_click(cx.listener(move |e, _, _, cx| e.pede(&json!({ "c": "abrir", "url": f }), cx)))); }
        } else if !feito && !o["passo"].is_null() { let p = format!("p:{}", texto(&o["passo"])); pe = pe.child(botao("como", tr(if k.starts_with('i') { "Como pegar" } else { "Como conseguir" }), true, t).on_click(cx.listener(move |e, _, _, cx| { e.inicio.ficha = Some(p.clone()); cx.notify() }))); }
        let item = if k.starts_with('i') { self.mapa_de(&self.jogo).and_then(|m| match m.read(cx).m.alvo(&o) { Some(Alvo::Item(i)) => Some(i), _ => None }) } else { None };
        if let Some(i) = item { pe = pe.child(botao("sobre-item", tr("Tudo sobre o item"), false, t).on_click(cx.listener(move |e, _, _, cx| { e.inicio.ficha = None; if let Some(m) = e.mapa_de(&e.jogo).cloned() { m.update(cx, |m, cx| m.abre(Aberta::Item(i), cx)); } cx.notify() }))); }
        d = d.child(pe);
        Some(deferred(div().id("passo-fundo").absolute().inset_0().occlude().flex().items_center().justify_center().bg(t.atras).on_click(cx.listener(|e, _, _, cx| { e.inicio.ficha = None; cx.notify() })).child(d.on_click(|_, _, cx| cx.stop_propagation()))).with_priority(3))
    }
}
