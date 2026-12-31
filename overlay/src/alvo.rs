//! O item que a pessoa escolheu no mapa: fica marcado no mundo, com o mesmo ícone do mapa, até ser pego ou ela tirar.
//! É à parte do passo da rota. Um por personagem, guardado num arquivo do tracker.
use crate::pinos::metros;
use crate::{bussola::VERDE, Fontes, BRANCO};
use hudhook::imgui::{DrawListMut, TextureId, Ui};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

#[derive(Clone, PartialEq, Debug, Serialize, Deserialize)]
pub struct Alvo { /** A folha do mapa onde ele está. */ #[serde(default)] pub c: usize, pub p: [f32; 3], pub n: String, /** Já estava feito quando foi escolhido (uma viagem já liberada, por exemplo): fica até ela tirar. */ #[serde(default)] pub ja: bool }
impl Alvo { pub fn e(&self, p: [f32; 3], n: &str) -> bool { (0..3).all(|i| (self.p[i] - p[i]).abs() < 0.05) && self.n == n } }

/// O escolhido de agora e o arquivo onde cada personagem tem o seu.
pub struct Alvos { arquivo: PathBuf, quem: String, pub atual: Option<Alvo> }
impl Alvos {
    pub fn novo(arquivo: PathBuf) -> Self { Alvos { arquivo, quem: String::new(), atual: None } }
    fn todos(&self) -> BTreeMap<String, Alvo> { fs::read(&self.arquivo).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default() }
    /// Progresso novo: de quem é e se um ponto já foi feito (`None`: não existe mais). O que foi pego deixa de ser alvo.
    pub fn progresso(&mut self, quem: &str, feito: impl Fn(&Alvo) -> Option<bool>) {
        if quem != self.quem { self.quem = quem.into(); self.atual = if quem.is_empty() { None } else { self.todos().remove(quem) }; }
        if self.atual.as_ref().is_some_and(|a| match feito(a) { None => true, Some(f) => f && !a.ja }) { self.troca(None); }
    }
    /// Um clique no ponto: escolhe, ou tira se já era ele.
    pub fn clica(&mut self, a: Alvo) { let mesmo = self.atual.as_ref().is_some_and(|x| x.e(a.p, &a.n)); self.troca((!mesmo).then_some(a)); }
    fn troca(&mut self, a: Option<Alvo>) {
        self.atual = a;
        // Sem saber de quem é, vale só enquanto o jogo está aberto.
        if self.quem.is_empty() { return; }
        let mut t = self.todos();
        match &self.atual { Some(a) => { t.insert(self.quem.clone(), a.clone()); } None => { t.remove(&self.quem); } }
        let _ = fs::write(&self.arquivo, serde_json::to_string(&t).unwrap_or_default());
    }
}

/// O botão esquerdo desceu no mapa do jogo. Curto e parado é um clique; andando, é o mapa que se move, e segurado, a viagem do jogo.
/// O jogo recebe tudo como sempre: para ele, um toque curto não faz nada.
pub struct Toque { pub em: [f32; 2], pub quando: Instant, /** O ponto embaixo dele e onde aparecia na tela: `None` até olhar. */ pub ponto: Option<([f32; 3], String, [f32; 2])> }
#[derive(PartialEq, Debug)]
pub enum Virou { Espera, Clique, Nada }
impl Toque {
    /// `pino`: onde o ponto aparece agora. O jogo pode prender o cursor ao mover, então conta também o que o mapa andou.
    pub fn passo(&self, mouse: [f32; 2], pino: Option<[f32; 2]>, apertado: bool, agora: Instant, e: f32) -> Virou {
        let longe = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
        let Some((_, _, antes)) = &self.ponto else { return Virou::Nada };
        if longe(mouse, self.em) > 6. * e || pino.is_none_or(|p| longe(p, *antes) > 8. * e) || agora - self.quando > Duration::from_millis(450) { return Virou::Nada; }
        if apertado { Virou::Espera } else { Virou::Clique }
    }
}

/// O pino de uma categoria, o mesmo do mapa: a imagem de todos, a posição nela, quantas fileiras há e a cor, se a imagem faltar.
#[derive(Clone, Copy)]
pub struct Icone { pub folha: Option<TextureId>, pub cat: usize, pub linhas: f32, pub cor: [f32; 4] }
impl Icone {
    /// `p`: a ponta do pino.
    pub fn desenha(&self, l: &DrawListMut, p: [f32; 2], t: f32, a: f32) {
        let Some(f) = self.folha else { l.add_circle(p, 6. * t, [self.cor[0], self.cor[1], self.cor[2], a]).filled(true).build(); return };
        let (u, w, h) = ((self.cat % 16) as f32 * 64., (self.cat / 16) as f32 * 96., self.linhas * 160.);
        l.add_image(f, [p[0] - 12. * t, p[1] - 33. * t], [p[0] + 12. * t, p[1] + 3. * t]).uv_min([u / 1024., w / h]).uv_max([(u + 64.) / 1024., (w + 96.) / h]).col([1., 1., 1., a]).build();
    }
}

/// Onde uma marca do mundo cai na tela: no lugar, ou na borda, com a direção.
pub enum Lugar { Vista([f32; 2]), Borda([f32; 2], [f32; 2]) }
/// `v`: de -1 a 1 em cada eixo, e quanto está à frente. `folga` puxa a seta para dentro, para duas não se cobrirem.
pub fn lugar(([x, y], frente): ([f32; 2], f32), [larg, alt]: [f32; 2], folga: f32) -> Lugar {
    let q = [larg / 2. * (1. + x), alt / 2. * (1. + y)];
    if frente > 0. && (0.05 * larg..0.95 * larg).contains(&q[0]) && (0.08 * alt..0.9 * alt).contains(&q[1]) { return Lugar::Vista(q); }
    // Atrás de você a conta inverte os lados; a seta vai pelo lado mais curto.
    let (mut dx, dy) = (x * larg, y * alt);
    if frente <= 0. && dx.abs() < 1. { dx = 1.; }
    let (dx, dy) = if frente > 0. { (dx, dy) } else { (dx.signum() * larg, 0.) };
    let n = dx.hypot(dy).max(1e-3);
    let (dx, dy) = (dx / n, dy / n);
    let r = (larg * 0.44 / dx.abs().max(1e-3)).min(alt * 0.38 / dy.abs().max(1e-3)) - folga;
    Lugar::Borda([larg / 2. + dx * r, alt / 2. + dy * r], [dx, dy])
}

/// O item no mundo: o pino dele com a distância embaixo; fora da vista, o pino na borda com a seta.
/// `verde`: um ponto redondo no lugar exato e a seta da mesma cor. `alto`: quanto ele está acima ou abaixo.
pub fn no_mundo(ui: &Ui, fontes: Option<Fontes>, onde: Lugar, m: f32, alto: Option<String>, i: Icone, verde: bool, e: f32) {
    let d = ui.get_background_draw_list();
    let preto = |a: f32| [0., 0., 0., a];
    let texto = |c: [f32; 2]| { let t = alto.as_ref().map_or_else(|| metros(m), |a| format!("{}, {a}", metros(m))); let _f = fontes.map(|f| ui.push_font(f.pequena)); let c = [c[0] - ui.calc_text_size(&t)[0] / 2., c[1]]; for (a, b) in [(-1., 0.), (1., 0.), (0., -1.), (0., 1.), (1., 1.)] { d.add_text([c[0] + a * e, c[1] + b * e], preto(0.7), &t); } d.add_text(c, BRANCO, &t); };
    match onde {
        // Ao lado do item, a marca não tapa o que se vai pegar.
        Lugar::Vista(q) if verde => {
            let a = if m < 2. { 0.45 } else { 1. };
            for (r, cor) in [(9., preto(0.8 * a)), (7., [VERDE[0], VERDE[1], VERDE[2], a])] { d.add_circle(q, r * e, cor).filled(true).num_segments(32).build(); }
            i.desenha(&d, [q[0], q[1] - 13. * e], 1.5 * e, a);
            texto([q[0], q[1] + 12. * e]);
        }
        Lugar::Vista(q) => { i.desenha(&d, q, 1.5 * e, if m < 2. { 0.45 } else { 1. }); texto([q[0], q[1] + 7. * e]); }
        Lugar::Borda(c, [dx, dy]) => {
            let s = |a: f32, b: f32| [c[0] + (dx * a - dy * b) * e, c[1] + (dy * a + dx * b) * e];
            for (g, cor) in [(3., preto(0.75)), (0., if verde { VERDE } else { BRANCO })] { d.add_triangle(s(13. + g * 1.6, 0.), s(-4. - g, 9. + g), s(-4. - g, -9. - g), cor).filled(true).build(); }
            let q = [c[0] - dx * 32. * e, c[1] - dy * 38. * e + 16. * e];
            i.desenha(&d, q, 1.2 * e, 1.);
            texto([q[0], q[1] + 5. * e]);
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    fn cofre() -> Alvo { Alvo { c: 0, p: [-784., -88.5, 9.6], n: "Cofre".into(), ja: false } }
    #[test]
    fn um_por_personagem_ate_ser_pego() {
        let f = std::env::temp_dir().join(format!("bittraker-alvo-{}.json", std::process::id()));
        let _ = fs::remove_file(&f);
        let (falta, pego) = (|_: &Alvo| Some(false), |_: &Alvo| Some(true));
        let mut a = Alvos::novo(f.clone());
        a.progresso("v1", falta);
        a.clica(cofre());
        // Clicar em outro troca; no mesmo, tira.
        let arma = Alvo { c: 0, p: [-785.5, -88.5, 9.4], n: "Arma solta".into(), ja: false };
        a.clica(arma.clone()); assert_eq!(a.atual, Some(arma.clone()));
        a.clica(arma); assert_eq!(a.atual, None);
        a.clica(cofre());
        // Outro personagem não vê; o dono vê de novo, mesmo reabrindo o jogo.
        a.progresso("v2", falta); assert_eq!(a.atual, None);
        let mut a = Alvos::novo(f.clone());
        assert_eq!(a.atual, None);
        a.progresso("v1", falta); assert_eq!(a.atual, Some(cofre()));
        // Pego: some, e não volta ao reabrir.
        a.progresso("v1", pego); assert_eq!(a.atual, None);
        let mut a = Alvos::novo(f.clone());
        a.progresso("v1", falta); assert_eq!(a.atual, None);
        // Pego com o jogo fechado, ou um ponto que não existe mais.
        a.clica(cofre());
        for r in [Some(true), None] { let mut b = Alvos::novo(f.clone()); a.clica(cofre()); if a.atual.is_none() { a.clica(cofre()); } b.progresso("v1", |_| r); assert_eq!(b.atual, None); }
        // O que já estava feito quando foi escolhido fica até ela tirar.
        let viagem = Alvo { ja: true, ..cofre() };
        let mut a = Alvos::novo(f.clone());
        a.progresso("v1", falta); a.clica(viagem.clone()); a.progresso("v1", pego); assert_eq!(a.atual, Some(viagem));
        let _ = fs::remove_file(f);
    }
    #[test]
    fn clique_nao_e_arrasto() {
        let t0 = Instant::now();
        let t = Toque { em: [500., 500.], quando: t0, ponto: Some(([0.; 3], "Cofre".into(), [500., 517.])) };
        let em = |ms| t0 + Duration::from_millis(ms);
        let parado = Some([500., 517.]);
        assert_eq!(t.passo([500., 500.], parado, true, em(80), 1.), Virou::Espera);
        assert_eq!(t.passo([502., 501.], parado, false, em(120), 1.), Virou::Clique);
        // O mouse andou, o mapa andou com o cursor preso, segurou para viajar, ou não havia ponto embaixo.
        assert_eq!(t.passo([520., 500.], parado, true, em(80), 1.), Virou::Nada);
        assert_eq!(t.passo([500., 500.], Some([540., 517.]), true, em(80), 1.), Virou::Nada);
        assert_eq!(t.passo([500., 500.], parado, true, em(600), 1.), Virou::Nada);
        assert_eq!(Toque { ponto: None, ..t }.passo([500., 500.], None, false, em(80), 1.), Virou::Nada);
    }
    #[test]
    fn seta_na_borda() {
        let tela = [1920., 1080.];
        assert!(matches!(lugar(([0., 0.], 5.), tela, 0.), Lugar::Vista([x, y]) if x == 960. && y == 540.));
        assert!(matches!(lugar(([3., 0.], 5.), tela, 0.), Lugar::Borda([x, _], [dx, _]) if x > 1700. && dx > 0.99));
        // Atrás, à esquerda.
        assert!(matches!(lugar(([-0.2, 0.], -5.), tela, 0.), Lugar::Borda([x, _], [dx, _]) if x < 200. && dx < -0.99));
    }
}
