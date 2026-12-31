//! Dark Souls Remastered: aberto pelo tracker, o jogo fica fora da rede e conta onde você está e para onde olha. Só leitura: nada dele é mudado.
use crate::abiotic::Olho;
use crate::darksouls3::{base, quadro};
use crate::eldenring::ler;
use crate::souls::{olho_de, versao};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// Os endereços daqui são da versão 1.03.1 (de 2022), a última do jogo.
pub fn conhecida() -> bool { versao() == Some(0x6344_ca56) }
const MUNDO: usize = 0x1c7_7e50;
const DADOS: usize = 0x1c8_a530;
const CAMERAS: usize = 0x1c7_a488;
const MARCAS: usize = 0x1c7_c5f0;
/// Quantos bytes de marcas há, na mesma ordem do save.
const TANTAS: usize = 0x1_6d00;
/// Fogueiras, chefes e itens pegos, como estão agora: onde começam e quantos bytes têm.
pub fn marcas() -> Option<(usize, usize)> { ler::<usize>(ler::<usize>(base() + MARCAS)?).filter(|p| *p != 0).map(|p| (p, TANTAS)) }

fn jogador() -> Option<usize> { ler::<usize>(ler::<usize>(base() + MUNDO)?.checked_add(0x68)?).filter(|p| *p != 0) }
/// Leste, altura e norte.
fn posicao() -> Option<[f32; 3]> { ler(ler::<usize>(ler::<usize>(jogador()? + 0x68)?.checked_add(0x28)?)?.checked_add(0x10)?) }
/// O mapa onde você está: área no byte de cima, depois o bloco.
fn mapa() -> Option<u32> { ler::<u32>(jogador()? + 0x5d0).filter(|m| (10..=18).contains(&(m >> 24))) }
fn nome() -> Option<[u16; 16]> { ler(ler::<usize>(ler::<usize>(base() + DADOS)?.checked_add(0x10)?)?.checked_add(0xa8)?) }

/// A câmera em uso e, se ela não servir, as outras que o jogo guarda ao lado.
fn camera(eu: [f32; 3]) -> Option<([f32; 16], [f32; 2])> {
    /// Qual serviu da última vez, mais um.
    static ACHADA: AtomicUsize = AtomicUsize::new(0);
    let c = ler::<usize>(base() + CAMERAS)?;
    let uso = ler::<usize>(c.checked_add(0x60)?)?;
    let cada = |k: usize| -> Option<([f32; 16], [f32; 2])> { match k { 0 => quadro(uso), 1..=0x40 => quadro(ler(uso.checked_add((k - 1) * 8)?)?), _ => quadro(ler(c.checked_add((k - 0x41) * 8)?)?) } };
    let perto = |r: &([f32; 16], [f32; 2])| (0..3).map(|k| (r.0[12 + k] - eu[k]).powi(2)).sum::<f32>() < 900.;
    if let k @ 1.. = ACHADA.load(Relaxed) && let Some(r) = cada(k - 1).filter(perto) { return Some(r); }
    (0..0x58).find_map(|k| { let r = cada(k).filter(perto)?; ACHADA.store(k + 1, Relaxed); Some(r) })
}
pub fn olho() -> Option<Olho> { let p = posicao()?; let (m, a) = camera(p)?; Some(olho_de(m, a, p, mapa())) }
pub fn agora() -> Option<([f32; 3], u32, [u16; 16])> { Some((posicao()?, mapa()?, nome()?)) }
/// O que foi lido, para o registro.
pub fn conta() -> String { let p = posicao(); format!("posição {p:?}, mapa {:x?}, câmera {:?}", mapa(), p.and_then(camera)) }
