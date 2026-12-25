//! Cores do overlay: claro ou escuro, como a janela do tracker.
use crate::BRANCO;
use std::sync::RwLock;

/// As cores escolhidas no tracker que o overlay usa; o que falta fica como de fábrica.
#[derive(serde::Deserialize, Default)]
#[serde(default)]
pub struct Cores { destaque: Option<String>, vidro: Option<String>, opacidade: Option<f32>, texto: Option<String>, suave: Option<String> }

#[derive(Clone, Copy)]
pub struct Tema { pub claro: bool, pub fundo: [f32; 4], pub texto: [f32; 4], pub cinza: [f32; 4], /** A cor do jogo. */ pub cor: [f32; 4], /** A cor do jogo legível em cima do fundo. */ pub tinta: [f32; 4], /** Texto em cima da cor do jogo. */ pub sobre: [f32; 4], pub raio: f32, pub alfa: f32 }

const ESCURO: Tema = Tema { claro: false, fundo: [0.02, 0.02, 0.024, 1.], texto: BRANCO, cinza: [0.75, 0.765, 0.81, 1.], cor: BRANCO, tinta: BRANCO, sobre: PRETO, raio: 24., alfa: 0.8 };
const PRETO: [f32; 4] = [0.09, 0.094, 0.11, 1.];
static ATUAL: RwLock<Tema> = RwLock::new(ESCURO);
pub fn agora() -> Tema { ATUAL.read().map_or(ESCURO, |t| *t) }

fn linear(x: f32) -> f32 { if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) } }
fn luz(c: [f32; 4]) -> f32 { 0.2126 * linear(c[0]) + 0.7152 * linear(c[1]) + 0.0722 * linear(c[2]) }
/// Matiz de uma cor no espaço OKLCH, o mesmo que a janela usa.
fn matiz(c: [f32; 4]) -> f32 {
    let (r, g, b) = (linear(c[0]), linear(c[1]), linear(c[2]));
    let (a, m, s) = ((0.41222 * r + 0.53633 * g + 0.05145 * b).cbrt(), (0.2119 * r + 0.6807 * g + 0.1074 * b).cbrt(), (0.0883 * r + 0.28172 * g + 0.62998 * b).cbrt());
    (0.02591 * a + 0.78277 * m - 0.80868 * s).atan2(1.978 * a - 2.42859 * m + 0.45059 * s).to_degrees()
}
fn oklch(l: f32, c: f32, h: f32) -> [f32; 4] {
    let (a, b) = (c * h.to_radians().cos(), c * h.to_radians().sin());
    let (x, y, z) = ((l + 0.39634 * a + 0.2158 * b).powi(3), (l - 0.10556 * a - 0.06385 * b).powi(3), (l - 0.08948 * a - 1.29149 * b).powi(3));
    let s = |x: f32| if x <= 0.0031308 { (x * 12.92).max(0.) } else { (1.055 * x.powf(1. / 2.4) - 0.055).min(1.) };
    [s(4.07674 * x - 3.30771 * y + 0.23097 * z), s(-1.26844 * x + 2.60976 * y - 0.34132 * z), s(-0.0042 * x - 0.70342 * y + 1.70761 * z), 1.]
}

impl Tema {
    fn novo(claro: bool, cor: [f32; 4]) -> Tema {
        let t = Tema { cor, tinta: cor, ..ESCURO };
        if claro { Tema { claro, fundo: BRANCO, texto: PRETO, cinza: [0.32, 0.335, 0.38, 1.], tinta: oklch(0.46, 0.11, matiz(cor)), alfa: 0.92, ..t } } else { t }
    }
    fn com(mut self, c: &Cores) -> Tema {
        let le = |c: &Option<String>| c.is_some().then(|| crate::cor(c));
        if let Some(x) = le(&c.vidro) { self.fundo = x; self.claro = luz(x) > 0.3; }
        if let Some(x) = le(&c.texto) { self.texto = x; }
        if let Some(x) = le(&c.suave) { self.cinza = x; }
        // Em cima do jogo o vidro não desfoca: fica um pouco mais fechado que o da janela.
        if let Some(x) = c.opacidade { self.alfa = (x / 100. + 0.18).clamp(0.35, 1.); }
        if c.destaque.is_some() { self.sobre = if luz(self.cor) > 0.3 { PRETO } else { BRANCO }; }
        self
    }
    pub fn usa(claro: bool, cor: [f32; 4], cores: &Cores) {
        let cor = if cores.destaque.is_some() { crate::cor(&cores.destaque) } else { cor };
        if let Ok(mut t) = ATUAL.write() { *t = Tema::novo(claro, cor).com(cores); }
    }
    /// Realce por cima do fundo: clareia no escuro, escurece no claro.
    pub fn veu(&self, a: f32) -> [f32; 4] { if self.claro { [0., 0., 0., a * 0.75] } else { [1., 1., 1., a] } }
    /// Cor de categoria legível no fundo do tema.
    pub fn legivel(&self, c: [f32; 4]) -> [f32; 4] { if self.claro { oklch(0.47, 0.1, matiz(c)) } else { c } }
}
