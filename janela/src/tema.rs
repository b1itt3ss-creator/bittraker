//! As cores da janela, no claro e no escuro, com o que a pessoa personalizou por cima.
use crate::perfil::cor;
use gpui::{App, Global, Hsla, Rgba, hsla};
use serde_json::Value;

#[derive(Clone, Copy)]
pub struct Tema {
    pub claro: bool, /** A cor do jogo ou a de destaque. */ pub cor: Hsla, /** A cor de destaque para texto. */ pub tinta: Hsla, /** Texto em cima da cor. */ pub escuro: Hsla, pub fundo: Hsla, /** Barras de vidro. */ pub s1: Hsla, pub s2: Hsla, pub s3: Hsla, pub peca: Hsla,
    pub texto: Hsla, pub suave: Hsla, pub apagado: Hsla, pub trilha: Hsla, /** Cartões que flutuam sobre o mapa. */ pub flut: Hsla, /** O painel sobre o mapa. */ pub painel: Hsla, /** As estantes. */ pub moldura: Hsla, pub papel: Hsla, pub risco: Hsla, pub forte: Hsla, pub sobre: Hsla, pub sombra: Hsla,
}
impl Global for Tema {}
pub fn h(c: u32) -> Hsla { gpui::rgba(c).into() }
fn luz(c: Rgba) -> f32 { 0.2126 * c.r.powf(2.2) + 0.7152 * c.g.powf(2.2) + 0.0722 * c.b.powf(2.2) }
/// Preto ou branco, o que se lê melhor em cima da cor.
fn por_cima(c: Rgba) -> Hsla { h(if luz(c) > 0.2 { 0x0b0c10ff } else { 0xffffffff }) }
impl Tema {
    pub fn de(visual: &Value, jogo: &str) -> Tema {
        let claro = visual["claro"] == true;
        let meu = &visual["cores"][if claro { "claro" } else { "escuro" }];
        let m = |k: &str| meu[k].as_str().map(cor);
        let base = m("destaque").unwrap_or(cor(jogo));
        let c: Hsla = base.into();
        let tom = |s: f32, l: f32| hsla(c.h, s, l, 1.);
        let mut t = if claro { Tema { claro, cor: c, tinta: tom(0.6, 0.32), escuro: por_cima(base), fundo: tom(0.25, 0.96), s1: h(0xffffffd1), s2: tom(0.28, 0.92), s3: tom(0.3, 0.86), peca: h(0xffffffff), texto: h(0x16171bff), suave: h(0x555963ff), apagado: h(0x737883ff), trilha: h(0x8b8f9bff), flut: h(0xfffffff5), painel: h(0xffffffe3), moldura: h(0xffffff94), papel: h(0xffffffff), risco: h(0x16171b1f), forte: h(0x16171bff), sobre: h(0xffffffff), sombra: h(0x2a2c3440) } }
            else { Tema { claro, cor: c, tinta: hsla(c.h, c.s, c.l.max(0.66), 1.), escuro: por_cima(base), fundo: h(0x070708ff), s1: h(0x0000009e), s2: h(0xffffff12), s3: h(0xffffff21), peca: h(0xffffff0d), texto: h(0xf3f4f7ff), suave: h(0xb6bac6ff), apagado: h(0x7f8594ff), trilha: h(0xffffff3d), flut: h(0x050506eb), painel: h(0x000000b8), moldura: h(0x00000085), papel: h(0x0c0c0eff), risco: h(0xffffff1a), forte: h(0xffffffff), sobre: h(0x0b0c10ff), sombra: h(0x000000bb) } };
        if let Some(x) = m("fundo") { t.fundo = x.into(); t.papel = Hsla::from(x).blend(t.texto.opacity(0.04)); }
        if let Some(x) = m("texto") { t.texto = x.into(); }
        if let Some(x) = m("suave") { t.suave = x.into(); }
        if let Some(x) = m("cartao") { t.peca = x.into(); }
        if let Some(x) = m("botao") { t.forte = x.into(); t.sobre = por_cima(x); }
        if m("vidro").is_some() || meu["opacidade"].is_u64() {
            let v: Hsla = m("vidro").map_or(h(if claro { 0xffffffff } else { 0x000000ff }), Into::into);
            let o = meu["opacidade"].as_u64().unwrap_or(if claro { 82 } else { 62 }) as f32 / 100.;
            t.s1 = v.opacity(o); t.painel = v.opacity((o + 0.1).min(1.)); t.moldura = v.opacity((o - 0.1).max(0.));
            if m("vidro").is_some() { t.flut = v.opacity(0.94); }
        }
        t
    }
}
pub fn tema(cx: &App) -> Tema { *cx.global::<Tema>() }
