//! Dark Souls II (Scholar of the First Sin): aberto pelo tracker, o jogo fica fora da rede e conta onde você está, e a linha "Tela cheia" do menu de vídeo ganha a janela sem bordas.
//! O código do jogo não é mudado: são dois ponteiros de uma tabela dele, só na memória. Quem tira a moldura é o tracker, pelo Windows (`launcher/src/bordas.rs`).
use crate::abiotic::Olho;
use crate::darksouls3::{base, matriz, troca};
use crate::eldenring::ler;
use crate::souls::{olho_de, versao, PROPORCAO};
use std::mem::transmute;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::fs;

/// Os endereços daqui são da versão 1.0.3 (de 2022), a última do jogo.
pub fn conhecida() -> bool { versao() == Some(0x6322_ef1d) }

// ---- onde você está
/// O objeto de onde saem todos os outros.
const JOGO: usize = 0x161_48f0;
fn de(campos: &[usize]) -> Option<usize> { campos.iter().try_fold(ler::<usize>(base() + JOGO)?, |o, c| ler::<usize>(o.checked_add(*c)?).filter(|p| *p != 0)) }
/// Leste, altura e norte.
fn posicao() -> Option<[f32; 3]> { ler(de(&[0xd0, 0xf8, 0xf0])? + 0x20) }
/// A área onde você está, como no save: área no byte de cima, depois o bloco.
fn mapa() -> Option<u32> {
    let m = de(&[0x38])?;
    let (i, l): (i32, usize) = (ler(m + 0x170)?, ler(m + 0x10)?);
    let n: i32 = ler(l.checked_add(0x18)?)?;
    if !(0..n).contains(&i) { return None; }
    ler::<u32>(ler::<usize>(l + 0x20)?.checked_add(i as usize * 4)?).filter(|m| (10..=50).contains(&(m >> 24)))
}
fn nome() -> Option<[u16; 16]> { ler(de(&[0xa8, 0xc0])? + 0x24) }
/// A vista em uso: matriz e os números que vêm depois dela.
fn vista() -> Option<([f32; 16], [f32; 20])> {
    let c = de(&[0x20])?;
    let i: i32 = ler(c + 0x48)?;
    [2, i].into_iter().filter(|i| (0..6).contains(i)).find_map(|i| { let v = c + 0x50 + i as usize * 0x90; Some((ler(v)?, ler(v + 0x40)?)).filter(|v: &([f32; 16], [f32; 20])| matriz(&v.0)) })
}
pub fn olho() -> Option<Olho> {
    let (p, (m, n)) = (posicao()?, vista()?);
    Some(olho_de(m, [Some(n[4]).filter(|x| (0.2..2.4).contains(x)).unwrap_or(0.768), f32::from_bits(PROPORCAO.load(Relaxed))], p, mapa()))
}
pub fn agora() -> Option<([f32; 3], u32, [u16; 16])> { Some((posicao()?, mapa()?, nome()?)) }
/// O que foi lido, para o registro.
pub fn conta() -> String { format!("posição {:?}, mapa {:x?}, vista {:?}", posicao(), mapa(), vista()) }

// ---- a janela sem bordas no menu de vídeo

/// As duas funções das linhas de ligar e desligar: mudar o valor e desenhar. (vaga na tabela, a função original)
const MUDA: (usize, usize) = (0x156_1390, 0x7_d670);
const DESENHA: (usize, usize) = (0x156_1398, 0x7_d690);
/// Põe um texto solto num campo do menu.
const ESCREVE: usize = 0x2_99c0;
/// O número da linha "Tela cheia".
const TELA: i32 = 6;
const ESCOLHA: &str = "darksouls2-janela.txt";
static SEM_BORDAS: AtomicBool = AtomicBool::new(false);
static ONDE: OnceLock<PathBuf> = OnceLock::new();

pub fn iniciar(dados: PathBuf) {
    let f = dados.join(ESCOLHA);
    SEM_BORDAS.store(fs::read_to_string(&f).is_ok_and(|t| t == "sem bordas"), Relaxed);
    let _ = ONDE.set(f);
    if conhecida() { troca(&[(MUDA, muda as *const () as usize), (DESENHA, desenha as *const () as usize)]); }
}

/// 0 é tela cheia, 1 é janela e 2 é sem bordas. Para o jogo, as duas últimas são a mesma.
fn proxima(cheia: bool, sem_bordas: bool, direita: bool) -> u8 {
    let agora = if cheia { 0 } else { 1 + sem_bordas as u8 };
    (agora + if direita { 1 } else { 2 }) % 3
}
#[repr(C)]
struct Troca { /** 1 é para a esquerda e 2 para a direita. */ lado: i32, valor: u8 }

unsafe extern "system" fn muda(linha: *const i32, t: *const Troca) -> u8 {
    unsafe {
        if *linha != TELA || ![1, 2].contains(&(*t).lado) { return transmute::<usize, unsafe extern "system" fn(*const i32, *const Troca) -> u8>(base() + MUDA.1)(linha, t); }
        let q = proxima((*t).valor != 0, SEM_BORDAS.load(Relaxed), (*t).lado == 2);
        // Ir para a tela cheia não apaga a escolha: se a pessoa desistir na confirmação, o jogo volta para a janela de antes.
        if q != 0 {
            SEM_BORDAS.store(q == 2, Relaxed);
            if let Some(f) = ONDE.get() { let _ = fs::write(f, if q == 2 { "sem bordas" } else { "" }); }
        }
        (q == 0) as u8
    }
}
unsafe extern "system" fn desenha(linha: *const i32, campo: *const u8, resto: usize) {
    unsafe {
        transmute::<usize, unsafe extern "system" fn(*const i32, *const u8, usize)>(base() + DESENHA.1)(linha, campo, resto);
        if *linha == TELA && *campo.add(0x5a0) == 0 && SEM_BORDAS.load(Relaxed) {
            static TEXTO: OnceLock<Vec<u16>> = OnceLock::new();
            let t = TEXTO.get_or_init(|| idioma::tr("Janela sem bordas").encode_utf16().chain([0]).collect());
            transmute::<usize, unsafe extern "system" fn(*const u8, *const u16)>(base() + ESCREVE)(campo.add(0x390), t.as_ptr());
        }
    }
}

#[cfg(test)]
#[test]
fn volta_completa() {
    let anda = |mut e: u8, direita| (0..3).map(|_| { e = proxima(e == 0, e == 2, direita); e }).collect::<Vec<_>>();
    assert_eq!(anda(0, true), [1, 2, 0]);
    assert_eq!(anda(0, false), [2, 1, 0]);
}
