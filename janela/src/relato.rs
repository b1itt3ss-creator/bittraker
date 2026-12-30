//! Reportar um problema: a pessoa escreve, vê o que vai junto e o GitHub abre com o relato pronto. Nada é enviado por aqui.
use crate::Janela;
use crate::entrada::{Entrada, Mudou};
use crate::inicio::{lista, perdido};
use crate::pecas::*;
use crate::tema::Tema;
use gpui::{prelude::*, *};
use idioma::tr;
use serde_json::json;

const TIPOS: [&str; 6] = ["Passo ou guia errado", "Ponto errado no mapa", "Overlay no jogo", "O programa", "Ideia", "Outro"];
const OUTRO: usize = 5;
/// O que a pessoa estava vendo.
#[derive(Clone)]
pub enum De { /** Um passo, item ou conquista, pela chave da ficha. */ Ficha(String), /** Um ponto do mapa. */ Ponto(String) }
pub struct Relato { pub aberto: bool, tipo: usize, assunto: Entity<Entrada>, texto: Entity<Entrada>, de: Option<De>, diz: &'static str }
const PUBLICO: &str = "O relato é público e só é enviado quando você confirmar lá, com uma conta do GitHub.";
impl Relato {
    pub fn novo(cx: &mut Context<Janela>) -> Self {
        let assunto = cx.new(|cx| { let mut e = Entrada::nova("", None, 60, cx); e.guarda = true; e });
        let texto = cx.new(|cx| { let mut e = Entrada::nova("", None, 3000, cx); e.guarda = true; e.linhas = 6; e });
        for e in [&assunto, &texto] { cx.subscribe(e, |_: &mut Janela, _, _: &Mudou, cx| cx.notify()).detach(); }
        Relato { aberto: false, tipo: 0, assunto, texto, de: None, diz: PUBLICO }
    }
}
/// O texto como parte de um endereço.
fn no_endereco(t: &str) -> String { t.bytes().fold(String::new(), |r, b| if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) { r + &(b as char).to_string() } else { r + &format!("%{b:02X}") }) }

impl Janela {
    pub fn abre_relato(&mut self, de: Option<De>, cx: &mut Context<Self>) {
        if self.relato.aberto && de.is_none() { return self.fecha_relato(cx) }
        self.fecha_dialogo(cx);
        self.inicio.ficha = None;
        self.visuais.painel = false;
        self.busca_geral.aberta = false;
        let r = &mut self.relato;
        if let Some(d) = &de { r.tipo = matches!(d, De::Ponto(_)) as usize; }
        (r.de, r.aberto, r.diz) = (de, true, PUBLICO);
        self.foca = Some(self.relato.texto.focus_handle(cx));
        cx.notify();
    }
    pub fn fecha_relato(&mut self, cx: &mut Context<Self>) { self.relato.aberto = false; self.foca = Some(self.foco.clone()); cx.notify(); }
    fn sobre_relato(&self) -> Option<(&'static str, String)> {
        match self.relato.de.as_ref()? {
            De::Ponto(p) => Some(("Ponto", p.clone())),
            De::Ficha(k) => { let o = self.acha(k)?; let n = |c: &str| o[c].as_str().unwrap_or("").to_string(); Some(match &k[..1] { "p" => ("Passo", format!("{} ({})", n("nome"), crate::inicio::texto(&o["id"]))), "i" => ("Item", n("nome")), _ => ("Conquista", n("pt")) }) }
        }
    }
    /// Só o que ajuda a achar o defeito. Nome do personagem, conta e save ficam de fora.
    fn junto(&self) -> Vec<String> {
        let mut l = vec![format!("Bittraker {}", nucleo::modulos::VERSAO)];
        let jogo = self.app.jogos.iter().find(|j| j.id == self.jogo);
        if let Some(j) = jogo { let versao = self.livros.as_array().into_iter().flatten().find(|x| x["id"] == j.id.as_str()).and_then(|x| x["versao"].as_str()).unwrap_or(""); l.push(format!("{} {versao}", j.view["jogo"].as_str().unwrap_or("")).trim().to_string()); }
        if let Some((q, n)) = self.sobre_relato() { l.push(format!("{}: {n}", tr(q))); }
        else if let Some(j) = jogo { let p = lista(&j.view["fases"]).iter().flat_map(|f| lista(&f["passos"])).find(|p| p["feito"] != true && !perdido(p)); l.push(format!("{}: {}", tr("Próximo passo"), p.and_then(|p| p["nome"].as_str()).unwrap_or(tr("nenhum")))); }
        l.push(format!("{}: {}", tr("Idioma"), tr("pt-BR")));
        if let Some(j) = jogo.filter(|j| !j.state.sem.is_empty()) { l.push(format!("{}: {}", tr("Desligado no jogo"), j.state.sem.join(", "))); }
        l
    }
    fn envia_relato(&mut self, so_copia: bool, cx: &mut Context<Self>) {
        let (assunto, texto) = (self.relato.assunto.read(cx).texto.trim().to_string(), self.relato.texto.read(cx).texto.trim().to_string());
        let outro = self.relato.tipo == OUTRO;
        if outro && assunto.is_empty() { self.relato.diz = "Escreva o assunto primeiro."; self.foca = Some(self.relato.assunto.focus_handle(cx)); return cx.notify() }
        if texto.is_empty() { self.relato.diz = "Escreva o que aconteceu primeiro."; self.foca = Some(self.relato.texto.focus_handle(cx)); return cx.notify() }
        let primeira = texto.lines().next().unwrap_or("");
        let curta = if primeira.chars().count() > 70 { primeira.chars().take(69).collect::<String>() + "…" } else { primeira.into() };
        let jogo = self.app.jogos.iter().find(|j| j.id == self.jogo).and_then(|j| j.view["jogo"].as_str()).unwrap_or("Bittraker");
        let titulo = format!("[{jogo}] {}{}{curta}", if outro { format!("{assunto}: ") } else { String::new() }, self.sobre_relato().map_or(String::new(), |s| s.1 + ": "));
        let corpo = format!("**{}{}**\n\n{texto}\n\n---\n{}", tr(TIPOS[self.relato.tipo]), if outro { format!(": {assunto}") } else { String::new() }, self.junto().iter().map(|l| format!("- {l}")).collect::<Vec<_>>().join("\n"));
        if so_copia { cx.write_to_clipboard(ClipboardItem::new_string(format!("{titulo}\n\n{corpo}"))); self.relato.diz = "Copiado."; return cx.notify() }
        let base = format!("{}/issues/new?title={}&body=", nucleo::modulos::REPO, no_endereco(&titulo));
        let mut url = base.clone() + &no_endereco(&corpo);
        self.relato.diz = "Abri o GitHub no navegador. Confira e envie por lá.";
        // O Windows corta endereços muito longos: aí o texto vai pela área de transferência.
        if url.len() > 2000 { cx.write_to_clipboard(ClipboardItem::new_string(corpo)); url = base + &no_endereco(tr("Cole aqui o texto (Ctrl+V).")); self.relato.diz = "O texto é longo, então foi copiado. Cole na página que abriu."; }
        self.pede(&json!({ "c": "abrir", "url": url }), cx);
    }
    pub fn tela_relato(&self, t: &Tema, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.relato.aberto { return None }
        let r = &self.relato;
        let s3 = t.s3;
        let tipos = div().flex().flex_wrap().gap_2().children(TIPOS.iter().enumerate().map(|(k, n)| div().id(("tipo", k)).px(px(14.)).py_2().rounded(px(20.)).text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).cursor_pointer().tab_index(0).map(|d| if k == r.tipo { d.bg(t.forte).text_color(t.sobre) } else { d.bg(t.s2).text_color(t.meio).hover(move |x| x.bg(s3)) }).child(tr(n))
            .on_click(cx.listener(move |e, _, _, cx| { e.relato.tipo = k; e.foca = Some(if k == OUTRO { &e.relato.assunto } else { &e.relato.texto }.focus_handle(cx)); cx.notify() }))));
        let rotulo = |x: &'static str| div().font_weight(FontWeight::SEMIBOLD).child(tr(x));
        let d = div().id("relato").occlude().flex().flex_col().gap(px(14.)).w(px(580.)).max_w(relative(0.94)).max_h(relative(0.9)).overflow_y_scroll().p_6().rounded(px(28.)).bg(t.papel).border_1().border_color(t.risco).shadow(sombra(t))
            .child(div().flex().items_center().justify_between().child(div().text_size(px(24.)).font_weight(FontWeight::BOLD).child(tr("Reportar um problema"))).child(redondo("fecha-relato", X, 36., t).on_click(cx.listener(|e, _, _, cx| e.fecha_relato(cx)))))
            .child(tipos).when(r.tipo == OUTRO, |d| d.child(div().flex().flex_col().gap_2().child(rotulo("Qual é o assunto?")).child(r.assunto.clone())))
            .child(rotulo("O que aconteceu, e o que você esperava?")).child(r.texto.clone())
            .child(div().text_size(px(13.5)).text_color(t.suave).child(div().text_color(t.meio).font_weight(FontWeight::SEMIBOLD).mb_1().child(tr("Vai junto"))).children(self.junto()))
            .child(div().flex().gap_3().child(botao("envia-relato", tr("Abrir no GitHub"), true, t).on_click(cx.listener(|e, _, _, cx| e.envia_relato(false, cx)))).child(botao("copia-relato", tr("Copiar o texto"), false, t).on_click(cx.listener(|e, _, _, cx| e.envia_relato(true, cx)))))
            .child(div().text_size(px(13.5)).text_color(t.suave).child(tr(r.diz)));
        Some(deferred(div().id("relato-fundo").absolute().inset_0().occlude().flex().items_center().justify_center().bg(t.atras).on_click(cx.listener(|e, _, _, cx| e.fecha_relato(cx))).child(d.on_click(|_, _, cx| cx.stop_propagation()))).with_priority(5).into_any_element())
    }
}
#[cfg(test)]
mod testes { #[test] fn endereco() { assert_eq!(super::no_endereco("é um [a] & b\n"), "%C3%A9%20um%20%5Ba%5D%20%26%20b%0A"); } }
