//! As cores da janela, no claro e no escuro, com o que a pessoa personalizou por cima.
use crate::perfil::cor;
use gpui::{App, Global, Hsla, Rgba};
use serde_json::Value;

#[derive(Clone, Copy)]
pub struct Tema {
    pub claro: bool, /** A cor do jogo ou a de destaque. */ pub cor: Hsla, /** A cor de destaque para texto. */ pub tinta: Hsla, /** Texto em cima da cor. */ pub escuro: Hsla, pub fundo: Hsla, /** Atrás dos azulejos do mapa. */ pub mapa: Hsla, /** Barras de vidro. */ pub s1: Hsla, pub s2: Hsla, pub s3: Hsla, pub peca: Hsla,
    pub texto: Hsla, /** Entre o texto e o suave. */ pub meio: Hsla, pub suave: Hsla, pub apagado: Hsla, pub trilha: Hsla, pub veu: Hsla, /** Cartões que flutuam sobre o mapa. */ pub flut: Hsla, /** O painel sobre o mapa. */ pub painel: Hsla, /** As estantes. */ pub moldura: Hsla, pub papel: Hsla, pub risco: Hsla, pub forte: Hsla, pub sobre: Hsla, pub sombra: Hsla,
    /** O que cobre o pé da imagem de uma carta. */ pub nevoa: Hsla, /** O que escurece a janela atrás de um diálogo. */ pub atras: Hsla, /** As duas pontas do fundo de uma carta sem imagem. */ pub carta: (Hsla, Hsla), pub toque: Hsla,
}
impl Global for Tema {}
pub fn h(c: u32) -> Hsla { gpui::rgba(c).into() }

// ---- contas de cor
fn linear(x: f32) -> f32 { if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } }
fn curva(x: f32) -> f32 { let x = x.clamp(0., 1.); if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1. / 2.4) - 0.055 } }
fn luz(c: Rgba) -> f32 { 0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b) }
pub fn contraste(a: Rgba, b: Rgba) -> f32 { let (x, y) = (luz(a), luz(b)); (x.max(y) + 0.05) / (x.min(y) + 0.05) }
/// Preto ou branco, o que se lê melhor em cima da cor.
fn por_cima(c: Rgba) -> Hsla { h(if luz(c) > 0.3 { 0x0b0c10ff } else { 0xffffffff }) }
pub fn mescla(a: Rgba, b: Rgba, n: f32) -> Rgba { let m = |x: f32, y: f32| ((x * n + y * (1. - n)) * 255.).round() / 255.; Rgba { r: m(a.r, b.r), g: m(a.g, b.g), b: m(a.b, b.b), a: 1. } }
pub fn hexa(c: Rgba) -> String { let n = |x: f32| (x.clamp(0., 1.) * 255.).round() as u8; format!("#{:02x}{:02x}{:02x}", n(c.r), n(c.g), n(c.b)) }
/// Matiz (0 a 360), saturação e brilho, como no seletor de cores.
pub fn hsv(c: Rgba) -> [f32; 3] {
    let (a, b) = (c.r.max(c.g).max(c.b), c.r.min(c.g).min(c.b));
    let d = a - b;
    let m = if d == 0. { 0. } else if a == c.r { ((c.g - c.b) / d).rem_euclid(6.) } else if a == c.g { (c.b - c.r) / d + 2. } else { (c.r - c.g) / d + 4. };
    [m * 60., if a == 0. { 0. } else { d / a }, a]
}
pub fn de_hsv([m, s, v]: [f32; 3]) -> Rgba { let f = |n: f32| { let k = (n + m / 60.).rem_euclid(6.); v - v * s * k.min(4. - k).clamp(0., 1.) }; Rgba { r: f(5.), g: f(3.), b: f(1.), a: 1. } }
/// Claridade, croma e matiz como o olho os vê.
fn oklch(c: Rgba) -> (f32, f32, f32) {
    let (r, g, b) = (linear(c.r), linear(c.g), linear(c.b));
    let (l, m, s) = ((0.41222147 * r + 0.53633254 * g + 0.051445995 * b).cbrt(), (0.2119035 * r + 0.6806995 * g + 0.10739696 * b).cbrt(), (0.08830246 * r + 0.28171884 * g + 0.6299787 * b).cbrt());
    let (x, y) = (1.9779985 * l - 2.4285922 * m + 0.4505937 * s, 0.025904037 * l + 0.78277177 * m - 0.80867577 * s);
    (0.21045426 * l + 0.7936178 * m - 0.004072047 * s, x.hypot(y), y.atan2(x))
}
fn de_oklch(l: f32, c: f32, m: f32) -> Hsla {
    let (a, b) = (c * m.cos(), c * m.sin());
    let (x, y, z) = ((l + 0.39633778 * a + 0.21580376 * b).powi(3), (l - 0.105561346 * a - 0.06385417 * b).powi(3), (l - 0.08948418 * a - 1.2914855 * b).powi(3));
    Rgba { r: curva(4.0767417 * x - 3.3077116 * y + 0.23096993 * z), g: curva(-1.268438 * x + 2.6097574 * y - 0.34131938 * z), b: curva(-0.0041960863 * x - 0.7034186 * y + 1.7076147 * z), a: 1. }.into()
}

/// As cores de fábrica de cada modo, com os nomes que o arquivo do Bittraker usa.
pub fn padrao(claro: bool, k: &str) -> &'static str {
    match (k, claro) { ("fundo", false) => "#070708", ("fundo", _) => "#f4f6fa", ("cartao", false) => "#141415", ("cartao", _) => "#ffffff", ("botao", false) => "#ffffff", ("botao", _) => "#16171b", ("vidro", false) => "#000000", ("vidro", _) => "#ffffff", ("texto", false) => "#f3f4f7", ("texto", _) => "#16171b", ("suave", false) => "#b6bac6", _ => "#555963" }
}
pub fn opacidade(claro: bool) -> u64 { if claro { 82 } else { 62 } }

impl Tema {
    pub fn de(meu: &Value, claro: bool, jogo: &str) -> Tema {
        let m = |k: &str| meu[k].as_str().map(cor);
        let ou = |k: &str| m(k).unwrap_or_else(|| cor(padrao(claro, k)));
        let base = m("destaque").unwrap_or(cor(jogo));
        let (l, c, matiz) = oklch(base);
        let tom = |l: f32, c: f32| de_oklch(l, c, matiz);
        let escuro = if m("destaque").is_some() { por_cima(base) } else { h(0x0e0f13ff) };
        let mut t = if claro { Tema { claro, cor: base.into(), tinta: tom(0.47, 0.11), escuro, fundo: tom(0.962, 0.013), mapa: tom(0.88, 0.03), s1: h(0xffffffd1), s2: tom(0.935, 0.02), s3: tom(0.885, 0.032), peca: h(0xffffffff), texto: h(0x16171bff), meio: h(0x363942ff), suave: h(0x555963ff), apagado: h(0x737883ff), trilha: h(0x8b8f9bff), veu: tom(0.93, 0.045), flut: h(0xfffffff5), painel: h(0xffffffe3), moldura: h(0xffffff94), papel: h(0xffffffff), risco: h(0x16171b14), forte: h(0x16171bff), sobre: h(0xffffffff), sombra: h(0x2a2c3440), nevoa: h(0xffffffff), atras: h(0x24262e73), carta: (h(0xffffffff), tom(0.9, 0.03)), toque: h(0xffffffff) } }
            else { Tema { claro, cor: base.into(), tinta: if m("destaque").is_some() { tom(l.max(0.72), c) } else { base.into() }, escuro, fundo: h(0x070708ff), mapa: h(0x070708ff), s1: h(0x0000009e), s2: h(0xffffff12), s3: h(0xffffff21), peca: h(0xffffff0d), texto: h(0xf3f4f7ff), meio: h(0xd3d6deff), suave: h(0xb6bac6ff), apagado: h(0x7f8594ff), trilha: h(0xffffff3d), veu: h(0xffffff14), flut: h(0x050506eb), painel: h(0x000000b8), moldura: h(0x00000085), papel: h(0x0c0c0eff), risco: h(0xffffff1a), forte: h(0xffffffff), sobre: h(0x0b0c10ff), sombra: h(0x000000bb), nevoa: h(0x070708ff), atras: h(0x06070aa6), carta: (h(0x1f1f23ff), h(0x09090aff)), toque: h(0x1c1c1fe0) } };
        if let Some(x) = m("fundo") { t.fundo = x.into(); t.mapa = x.into(); t.nevoa = x.into(); t.papel = mescla(x, ou("texto"), 0.96).into(); t.atras = Hsla::from(x).opacity(0.64); }
        let o = meu["opacidade"].as_u64();
        if m("vidro").is_some() || o.is_some() {
            let (v, o) = (Hsla::from(ou("vidro")), o.unwrap_or(opacidade(claro)) as f32 / 100.);
            t.s1 = v.opacity(o); t.painel = v.opacity((o + 0.1).min(1.)); t.moldura = v.opacity((o - 0.1).max(0.));
        }
        if let Some(x) = m("vidro") { t.flut = Hsla::from(x).opacity(0.94); t.toque = Hsla::from(mescla(x, ou("texto"), 0.88)).opacity(0.9); }
        if let Some(x) = m("cartao") { t.peca = x.into(); t.carta = (x.into(), mescla(x, cor("#000000"), if claro { 0.9 } else { 0.45 }).into()); }
        if let Some(x) = m("botao") { t.forte = x.into(); t.sobre = por_cima(x); }
        if let Some(x) = m("texto") { let c = Hsla::from(x); t.texto = c; t.meio = mescla(x, ou("suave"), 0.6).into(); (t.s2, t.s3, t.veu, t.trilha, t.risco) = (c.opacity(0.07), c.opacity(0.13), c.opacity(0.08), c.opacity(0.24), c.opacity(0.1)); }
        if let Some(x) = m("suave") { t.suave = x.into(); t.apagado = mescla(x, ou("fundo"), 0.7).into(); }
        t
    }
    /// Em cima da arte as cores são sempre as do escuro. No claro, dela só muda o botão.
    pub fn na_arte(visual: &Value, claro: bool, jogo: &str) -> Tema {
        let mut t = Tema::de(if claro { &Value::Null } else { &visual["cores"]["escuro"] }, false, jogo);
        if claro { if let Some(x) = visual["cores"]["claro"]["botao"].as_str().map(cor) { t.forte = x.into(); t.sobre = por_cima(x); } }
        t
    }
}
pub fn tema(cx: &App) -> Tema { *cx.global::<Tema>() }
#[cfg(test)]
mod testes {
    use super::{cor, de_oklch, hexa, oklch};
    #[test]
    fn oklch_vai_e_volta() { for c in ["#ff8800", "#3b82c4", "#8ab4ff"] { let (l, k, m) = oklch(cor(c)); assert_eq!(hexa(de_oklch(l, k, m).into()), c); } }
}

/// A fonte dos textos e a dos títulos.
static FONTES: std::sync::OnceLock<(&str, &str)> = std::sync::OnceLock::new();
/// No Linux não há uma fonte certa: sem a que o GPUI procura, ele cai em qualquer uma, até sem negrito. Aqui vale a primeira que a pessoa tiver.
pub fn acha_fontes(ha: &[String]) {
    const LINUX: [(&str, &str); 9] = [("Inter", "Inter Display"), ("Inter", "Inter"), ("Noto Sans", "Noto Sans"), ("Open Sans", "Open Sans"), ("Roboto", "Roboto"), ("Ubuntu", "Ubuntu"), ("Cantarell", "Cantarell"), ("Liberation Sans", "Liberation Sans"), ("DejaVu Sans", "DejaVu Sans")];
    let tem = |n: &str| ha.iter().any(|h| h == n);
    let _ = FONTES.set(if cfg!(windows) { ("Segoe UI Variable Text", "Segoe UI Variable Display") } else { LINUX.into_iter().find(|(a, b)| tem(a) && tem(b)).unwrap_or((".SystemUIFont", ".SystemUIFont")) });
}
pub fn fontes() -> (&'static str, &'static str) { *FONTES.get().unwrap_or(&(".SystemUIFont", ".SystemUIFont")) }
