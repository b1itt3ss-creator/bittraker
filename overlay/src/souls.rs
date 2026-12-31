//! O que os três Dark Souls têm em comum dentro do jogo: qual deles é, para onde se olha e o aviso de posição para o tracker.
use crate::abiotic::Olho;
use crate::darksouls3::{self, base};
use crate::eldenring::{ler, Cab, Canal};
use crate::{darksouls1, darksouls2};
use std::path::PathBuf;
use std::sync::atomic::AtomicU32;
use std::sync::OnceLock;
use std::time::Duration;
use std::{fs, thread};

#[derive(Clone, Copy, PartialEq)]
pub enum Qual { Um, Dois, Tres }
pub fn qual() -> Option<Qual> {
    static Q: OnceLock<Option<Qual>> = OnceLock::new();
    *Q.get_or_init(|| match std::env::current_exe().ok()?.file_name()?.to_string_lossy().to_lowercase().as_str() { "darksoulsremastered.exe" => Some(Qual::Um), "darksoulsii.exe" => Some(Qual::Dois), "darksoulsiii.exe" => Some(Qual::Tres), _ => None })
}
pub fn aqui() -> bool { qual().is_some() }
/// Largura da tela dividida pela altura, para o jogo que não a guarda junto da câmera.
pub static PROPORCAO: AtomicU32 = AtomicU32::new(0x3fe3_8e39);
/// A data de compilação do executável: diz qual é a versão do jogo.
pub fn versao() -> Option<u32> { ler::<u32>(base() + ler::<u32>(base() + 0x3c)? as usize + 8) }

/// Da matriz da câmera (direita, cima, frente, lugar), da abertura na vertical e da proporção para o que o mapa usa: leste, sul e altura.
pub fn olho_de(m: [f32; 16], a: [f32; 2], p: [f32; 3], mapa: Option<u32>) -> Olho {
    Olho { p: [m[12], -m[14], m[13]], eu: [p[0], -p[2], p[1]], mapa: mapa.map(|m| m >> 16), giro: (-m[10]).atan2(m[8]).to_degrees(), sobe: m[9].clamp(-1., 1.).asin().to_degrees(), abre: (((a[0] / 2.).tan() * a[1]).atan() * 2.).to_degrees() }
}
pub fn olho() -> Option<Olho> {
    match qual()? { Qual::Um => darksouls1::conhecida().then(darksouls1::olho)?, Qual::Dois => darksouls2::conhecida().then(darksouls2::olho)?, Qual::Tres => darksouls3::olho() }
}

/// Para onde a câmera olha, do jeito que o Elden Ring conta e a página espera: em radianos, zero no sul.
pub fn direcao() -> f32 { olho().map_or(0., |o| (o.giro - 90.).to_radians()) }

/// No Remastered e no II: o controle, o mouse com o mapa aberto e, quatro vezes por segundo, onde você está. Vão também as marcas e, no Remastered, o inventário; o do II vem do save, que ele grava a toda hora.
pub fn iniciar(dados: PathBuf) {
    let (id, conhecida, agora, conta): (_, _, fn() -> _, fn() -> String) = match qual() {
        Some(Qual::Um) => ("darksouls1", darksouls1::conhecida(), darksouls1::agora, darksouls1::conta),
        Some(Qual::Dois) => ("darksouls2", darksouls2::conhecida(), darksouls2::agora, darksouls2::conta),
        _ => return,
    };
    let registro = dados.join(format!("{id}-overlay.log"));
    let mouse = darksouls3::mouse().is_some();
    let teclado = crate::controle::ligar_teclado().join(", ");
    let anota = move |t: &str| { let _ = fs::write(&registro, format!("mouse do jogo: {mouse}\nteclado do jogo: {teclado}\n{t}\n")); };
    thread::spawn(|| for _ in 0..60 { if crate::controle::ligar().is_ok() { break; } thread::sleep(Duration::from_secs(1)); });
    if !conhecida { anota("versão do jogo desconhecida"); return; }
    anota("esperando um personagem");
    thread::spawn(move || {
        let Some(mut canal) = Canal::novo() else { return };
        let (mut vezes, mut volta, mut lista, mut do_um) = (0, 0u32, None::<Vec<u32>>, None::<Vec<u8>>);
        loop {
            // No menu inicial não há personagem com nome.
            let a = agora().filter(|a: &([f32; 3], u32, [u16; 16])| a.2[0] != 0 && a.0.iter().all(|x| x.is_finite() && x.abs() < 1e5));
            let (pos, mapa, nome) = a.map_or(([0.; 4], 0, [0; 16]), |(p, m, n)| ([p[0], p[1], p[2], direcao()], m, n));
            // As do II são montadas aqui, uma vez por segundo.
            if id == "darksouls2" && volta % 4 == 0 { lista = a.and_then(|_| darksouls2::marcas()); }
            if id == "darksouls1" { do_um = a.and_then(|_| darksouls1::marcas()); }
            volta += 1;
            let (marcas, bloco) = if id == "darksouls1" { (do_um.as_ref().map(|m| (m.as_ptr() as usize, m.len())), 64) } else { (a.and(lista.as_ref()).filter(|l| !l.is_empty()).map(|l| (l.as_ptr() as usize, l.len() * 4)), 4) };
            canal.manda(Cab { magica: 0, vez: 0, blocos: 0, mapa, pos, nome }, marcas, bloco, &a.and_then(|_| if id == "darksouls1" { darksouls1::itens() } else { darksouls2::itens() }).unwrap_or_default());
            if a.is_some() { vezes += 1; if vezes == 20 { anota(&conta()); } }
            thread::sleep(Duration::from_millis(250));
        }
    });
}
