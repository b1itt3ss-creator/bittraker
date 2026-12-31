//! Dark Souls II (Scholar of the First Sin): aberto pelo tracker, o jogo fica fora da rede e conta onde você está, e a linha "Tela cheia" do menu de vídeo ganha a janela sem bordas.
//! O código do jogo não é mudado: são dois ponteiros de uma tabela dele, só na memória. Quem tira a moldura é o tracker, pelo Windows (`nucleo/src/bordas.rs`).
use crate::abiotic::{Olho, copia};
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

// ---- o que já foi feito
/// Quantos mapas o jogo lembra e o tamanho do que ele guarda de cada um, como no save.
const MAPAS: usize = 42;
const POR_MAPA: usize = 0xc08;
/// As duas peças de um objeto que guardam um item (a classe de cada uma) e onde, dentro da peça, está o item.
const COM_ITEM: [(usize, usize); 2] = [(0x160_eb68, 0x40), (0x160_ea88, 0x68)];
/// A peça que leva a outro objeto, nos objetos do tipo 4.
const DENTRO: usize = 0x161_6078;
fn n4(b: &[u8], o: usize) -> u32 { u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) }

/// A classe de uma peça, sem chamar o jogo: a primeira função da tabela dela só devolve um endereço fixo, que se lê do código.
fn classe(peca: usize) -> Option<usize> {
    let f: usize = ler(ler::<usize>(peca)?)?;
    let c: [u8; 7] = ler(f)?;
    if c[..3] != [0x48, 0x8b, 0x05] { return None; }
    ler(f.checked_add(7)?.checked_add_signed(i32::from_le_bytes(c[3..].try_into().unwrap()) as isize)?)
}
/// A peça de um objeto que é da classe pedida, ou de uma que venha dela. Erro: o objeto não está como se espera.
fn peca(objeto: usize, qual: usize) -> Option<Option<usize>> {
    let quer: usize = ler(base() + qual)?;
    if quer == 0 { return Some(None); }
    let mut p: usize = ler(objeto + 0x18)?;
    for _ in 0..64 {
        if p == 0 { return Some(None); }
        let mut c = classe(p)?;
        for _ in 0..16 { if c == quer { return Some(Some(p)); } if c == 0 { break; } c = ler(c + 8)?; }
        p = ler(p + 0x10)?;
    }
    None
}
/// Os itens de um mapa carregado: o número de cada um e se já foi pego.
fn itens_do_mapa(mapa: usize) -> Option<Vec<(u32, bool)>> {
    let r: usize = ler(mapa + 0x160)?;
    let (l, n): (usize, u32) = (ler(r + 0x10)?, ler(r + 0x18)?);
    if n > 0x4000 { return None; }
    let mut v = vec![];
    for i in 0..n as usize {
        let mut o: usize = ler(l + i * 8)?;
        if ler::<u8>(o + 0xa2)? == 4 { o = match peca(o, DENTRO)? { Some(p) => ler(p + 0x48)?, None => continue }; }
        for (q, d) in COM_ITEM { if let Some(p) = peca(o, q)? { let id: u32 = ler(p + d + 8)?; if id != 0 { v.push((id, ler::<u8>(p + d + 0x12)? != 0)); } break; } }
    }
    Some(v)
}
/// Os itens pegos nos mapas que o jogo lembra, menos os dos carregados: desses, o que vale é o que está no mapa.
fn lembrados(b: &[u8], carregados: &[u32]) -> Option<Vec<u32>> {
    let mut v = vec![];
    for m in b.chunks_exact(POR_MAPA).filter(|m| n4(m, 0) != u32::MAX && !carregados.contains(&n4(m, 0))) {
        let n = n4(m, 4) as usize;
        if n > 192 { return None; }
        v.extend((0..n).filter(|i| n4(m, 0x908 + i * 4) >> 24 & 1 == 1).map(|i| n4(m, 0x608 + i * 4)).filter(|i| *i != 0));
    }
    Some(v)
}
/// Fogueiras acesas: o número de cada uma e um byte com o primeiro bit ligado.
fn acesas(b: &[u8]) -> Vec<u32> { b.chunks_exact(0x18).filter(|f| f[2] & 1 == 1).map(|f| u16::from_le_bytes([f[0], f[1]]) as u32).filter(|i| *i != 0).collect() }
include!("../../nucleo/src/leitores/darksouls2_chefes.rs");
/// Fogueiras acesas, chefes vencidos e itens do chão já pegos, como estão agora: os mesmos números que o leitor do save tira. Se algo não estiver como se espera, nada, e vale o save.
pub fn marcas() -> Option<Vec<u32>> {
    let f = de(&[0x70, 0x58])?;
    let (l, n): (usize, u32) = (ler(f + 0x20)?, ler(f + 0x28)?);
    if !(1..=128).contains(&n) { return None; }
    let b = copia(l, n as usize * 0x18);
    if b.is_empty() { return None; }
    let mut v = acesas(&b);
    let b = copia(de(&[0x70, 0x28, 0x10])? + 8, CONTADORES * 4);
    if b.is_empty() { return None; }
    v.extend(vencidos(&b));
    let (mundo, guarda) = (de(&[0x38, 8])?, de(&[0x38, 0x1f8])?);
    let quantos: i16 = ler(mundo + 0x1b6)?;
    let mut carregados = vec![];
    for i in 0..usize::try_from(quantos).ok().filter(|q| *q <= 64)? {
        let m: usize = ler(mundo + 0x38 + i * 8)?;
        // Só o mapa que terminou de carregar.
        if m == 0 || ler::<i8>(m + 0x1e0)? < 0xc || ler::<usize>(m + 0x160)? == 0 { continue; }
        carregados.push(ler(m + 8)?);
        v.extend(itens_do_mapa(m)?.into_iter().filter(|x| x.1).map(|x| x.0));
    }
    let b = copia(guarda + 0x24, MAPAS * POR_MAPA);
    if b.is_empty() { return None; }
    v.extend(lembrados(&b, &carregados)?);
    v.sort_unstable();
    v.dedup();
    Some(v)
}

// ---- o que você tem
/// A mochila: 3840 lugares de 0x28 bytes, com o número do item em +0x14, e a roda dos que estão livres.
const LUGAR: usize = 0x28;
const LUGARES: usize = 0xf00;
const LIVRES: usize = 0x25828;
/// O número de cada item da mochila. A quantidade não é lida: sai sempre 1.
pub fn itens() -> Option<Vec<[u32; 2]>> {
    let m = de(&[0xa8, 0x10, 0x10, 0x10])? + LUGAR;
    let b = copia(m, LUGARES * LUGAR);
    if b.is_empty() { return None; }
    na_mochila(&b, m, ler(m - LUGAR + LIVRES)?)
}
/// `m`: onde `b` estava na memória. `livre`: um dos lugares livres; cada um aponta o seguinte.
fn na_mochila(b: &[u8], m: usize, livre: usize) -> Option<Vec<[u32; 2]>> {
    let mut vagos = vec![false; b.len() / LUGAR];
    let mut p = livre;
    while p != 0 {
        let o = p.checked_sub(m).filter(|o| o % LUGAR == 0 && o / LUGAR < vagos.len())?;
        if std::mem::replace(&mut vagos[o / LUGAR], true) { break; }
        p = u64::from_le_bytes(b[o..o + 8].try_into().unwrap()) as usize;
    }
    Some(b.chunks_exact(LUGAR).zip(vagos).filter(|x| !x.1).map(|x| n4(x.0, 0x14)).filter(|i| *i != 0 && *i != u32::MAX).map(|i| [i, 1]).collect())
}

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
#[cfg(test)]
mod testes_do_feito {
    use super::*;
    /// Quatro lugares: dois em uso e dois livres em roda, um deles com o item que saiu dali.
    #[test]
    fn mochila() {
        let (m, mut b) = (0x1000, vec![0u8; 4 * LUGAR]);
        let mut poe = |k: usize, outro: usize, item: u32| { b[k * LUGAR..k * LUGAR + 8].copy_from_slice(&(outro as u64).to_le_bytes()); b[k * LUGAR + 0x14..k * LUGAR + 0x18].copy_from_slice(&item.to_le_bytes()); };
        poe(0, 0, 60360000); poe(1, m + 3 * LUGAR, 999); poe(2, 0, 1210000); poe(3, m + LUGAR, 0);
        assert_eq!(na_mochila(&b, m, m + LUGAR).unwrap(), [[60360000, 1], [1210000, 1]]);
        assert_eq!(na_mochila(&b, m, 0).unwrap().len(), 3);
        // Fora da mochila, a leitura está errada: vale o save.
        assert!(na_mochila(&b, m, m + 4 * LUGAR).is_none() && na_mochila(&b, m, m + 4).is_none());
        assert_eq!(vencidos(&[0u8; 128]), [0u32; 0]);
    }
    /// Dois mapas lembrados, um deles carregado agora; no outro, um item pego e um não. Fogueira apagada com o bit do ascético não conta.
    #[test]
    fn feitos() {
        let mut b = vec![0xffu8; MAPAS * POR_MAPA];
        let mut poe = |k: usize, mapa: u32, l: &[(u32, u32)]| { let m = &mut b[k * POR_MAPA..(k + 1) * POR_MAPA]; m[..4].copy_from_slice(&mapa.to_le_bytes()); m[4..8].copy_from_slice(&(l.len() as u32).to_le_bytes()); for (i, x) in l.iter().enumerate() { m[0x608 + i * 4..][..4].copy_from_slice(&x.0.to_le_bytes()); m[0x908 + i * 4..][..4].copy_from_slice(&x.1.to_le_bytes()); } };
        poe(0, 10, &[(100, 1 << 24), (101, 0x40_0000)]);
        poe(1, 20, &[(200, 1 << 24)]);
        assert_eq!(lembrados(&b, &[]).unwrap(), [100, 200]);
        assert_eq!(lembrados(&b, &[20]).unwrap(), [100]);
        b[4] = 0xff;
        assert!(lembrados(&b, &[]).is_none());
        let mut f = vec![0u8; 0x48];
        (f[0], f[1], f[2], f[0x18], f[0x1a], f[0x30], f[0x32]) = (0x5a, 0x0a, 1, 7, 2, 9, 3);
        assert_eq!(acesas(&f), [2650, 9]);
        assert!(classe(8).is_none() && peca(8, 0).is_none());
    }
}
