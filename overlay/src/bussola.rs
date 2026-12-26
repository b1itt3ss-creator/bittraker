//! Um ponto verde na bússola do Elden Ring, na direção da etapa atual.
//! O jogo guarda o ângulo que a bússola dele mostra e se ela está na tela: usar o mesmo número faz o ponto andar junto com ela.
use crate::{eldenring::{jogador, ler}, pinos::metros, Fontes};
use eldenring::cs::CSFeManImp;
use fromsoftware_shared::FromStatic;
use hudhook::imgui::Ui;
use std::mem::offset_of;
use std::sync::Mutex;

/// Dentro dos valores da interface: ligada (um byte; os três seguintes são sobra) e, 4 adiante, o ângulo, em graus, 90 à frente do norte.
const LIGADA: usize = 0xff0;
/// Medidas do `01_000_fe.gfx`, na tela de 1920×1080: a volta inteira, a metade do que aparece e a altura da linha.
const VOLTA: f32 = 816.;
const LADO: f32 = 160.;
const LINHA: f32 = 135.;
pub const VERDE: [f32; 4] = [0.27, 0.93, 0.42, 1.];

/// Para onde a câmera olha, em graus a partir do norte; nada se a bússola não está na tela.
pub fn olhar() -> Option<f32> {
    #[cfg(test)]
    if let Some(v) = crate::foto::eu() { return Some(v[3]); }
    let f = CSFeManImp::instance_ptr().ok().filter(|p| !p.is_null())? as usize + offset_of!(CSFeManImp, frontend_values) + LIGADA;
    let b: [u8; 8] = ler(f)?;
    // No carregamento o jogo deixa o último valor, mas não há personagem.
    jogador()?;
    let a = angulo(b);
    anota(a.is_some(), b);
    a
}
/// Só o primeiro byte diz se está ligada: os três seguintes vêm com lixo diferente a cada vez que o jogo abre.
fn angulo(b: [u8; 8]) -> Option<f32> {
    let a = f32::from_le_bytes([b[4], b[5], b[6], b[7]]);
    (b[0] != 0 && a.is_finite() && a.abs() < 1e4).then_some((a - 90.).rem_euclid(360.))
}
/// Guarda o que foi lido quando a bússola liga ou desliga (as 20 primeiras vezes), para conferir se o ponto sumir.
fn anota(liga: bool, b: [u8; 8]) {
    static ANTES: Mutex<(Option<bool>, String)> = Mutex::new((None, String::new()));
    let Ok(mut a) = ANTES.lock() else { return };
    if a.0 == Some(liga) || a.1.lines().count() >= 20 { return; }
    a.0 = Some(liga);
    a.1 += &format!("{} {b:02x?}\n", if liga { "ligada" } else { "desligada" });
    if let Some(p) = std::env::var_os("TRACKER_OVERLAY").and_then(|o| Some(std::path::Path::new(&o).parent()?.join("eldenring-bussola.log"))) { let _ = std::fs::write(p, &a.1); }
}
/// Quantos pixels à direita do centro fica um ponto a (x para leste, y para sul) de você.
fn desvio(olhar: f32, x: f32, y: f32) -> f32 { ((x.atan2(-y).to_degrees() - olhar + 180.).rem_euclid(360.) - 180.) * VOLTA / 360. }

pub fn desenha(ui: &Ui, fontes: Option<Fontes>, olhar: f32, (x, y): (f32, f32)) {
    let [larg, alt] = ui.io().display_size;
    // A interface do jogo é 16:9 no meio da tela.
    let e = (larg / 1920.).min(alt / 1080.);
    let d = desvio(olhar, x, y);
    let (cx, cy) = (larg / 2. + d.clamp(-LADO, LADO) * e, alt / 2. + (LINHA - 540.) * e);
    let l = ui.get_background_draw_list();
    let com = |a: f32| [VERDE[0], VERDE[1], VERDE[2], a];
    let preto = |a: f32| [0., 0., 0., a];
    if d.abs() > LADO {
        // Fora do que a bússola mostra: uma seta na ponta, para o lado mais curto.
        let s = d.signum() * e;
        let p = |k: f32| [[cx + (9. + k) * s, cy], [cx - (4. + k) * s, cy - (8. + k * 1.4) * e], [cx - (4. + k) * s, cy + (8. + k * 1.4) * e]];
        for (k, c) in [(2., preto(0.75)), (0., VERDE)] { let [a, b, c2] = p(k); l.add_triangle(a, b, c2, c).filled(true).build(); }
    } else {
        for (r, c) in [(13., com(0.16)), (10., com(0.22)), (7.5, preto(0.8)), (6., VERDE)] { l.add_circle([cx, cy], r * e, c).filled(true).num_segments(24).build(); }
        l.add_circle([cx - 1.6 * e, cy - 1.8 * e], 1.7 * e, [1., 1., 1., 0.75]).filled(true).num_segments(10).build();
    }
    let _f = fontes.map(|f| ui.push_font(f.pequena));
    let t = metros(x.hypot(y));
    let q = [cx - ui.calc_text_size(&t)[0] / 2., cy + 12. * e];
    for (a, b) in [(-1., 0.), (1., 0.), (0., -1.), (0., 1.), (1., 1.)] { l.add_text([q[0] + a * e, q[1] + b * e], preto(0.7), &t); }
    l.add_text(q, [0.78, 1., 0.84, 1.], &t);
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn sobra_nao_conta() {
        let b = |liga: u8, lixo: [u8; 3], a: f32| { let a = a.to_le_bytes(); [liga, lixo[0], lixo[1], lixo[2], a[0], a[1], a[2], a[3]] };
        assert_eq!(angulo(b(1, [0; 3], 100.)), Some(10.));
        assert_eq!(angulo(b(1, [0x80, 0xf2, 0xc5], 100.)), Some(10.));
        assert_eq!(angulo(b(0, [0x80, 0xf2, 0xc5], 100.)), None);
        assert_eq!(angulo(b(1, [0; 3], f32::NAN)), None);
    }
    #[test]
    fn direcao() {
        let perto = |a: f32, b: f32| assert!((a - b).abs() < 0.5, "{a} {b}");
        // Medido no jogo: olhando 131,14° a oeste do norte, o sul estava 111 px à esquerda do centro e o oeste, 93 à direita.
        perto(desvio(-131.14, 0., 100.), -110.7);
        perto(desvio(-131.14, -100., 0.), 93.3);
        perto(desvio(0., 0., -50.), 0.);
        perto(desvio(350., 0., -50.), 22.7);
        perto(desvio(-10., 0., -50.), 22.7);
        assert!(desvio(0., 50., -50.) > 0. && desvio(0., -50., -50.) < 0.);
    }
}
