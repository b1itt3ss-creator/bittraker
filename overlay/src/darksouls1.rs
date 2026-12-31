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
const FOGUEIRAS: usize = 0x1c8_a9a0;
/// As áreas, na ordem em que as marcas as guardam.
const AREAS: [u32; 18] = [0, 100, 101, 102, 110, 120, 121, 130, 131, 132, 140, 141, 150, 151, 160, 170, 180, 181];
/// A marca que os scripts do jogo dão a cada fogueira: o byte e o bit dela.
fn da_fogueira(id: u32) -> Option<(usize, u8)> {
    let (area, n) = (id / 1000 % 1000, id % 1000);
    let n = match (area, n) { (211, 950) => 992, (211, 963) => 984, (211, 961) => 976, (211, 962) => 968, (_, 950) => 920, (_, 960..=964) => 992 - (n - 960) * 8, _ => return None } as usize;
    // 1211963 é da área 12_1.
    Some((0x500 + AREAS.iter().position(|a| *a == id / 10_000)? * 0x500 + n / 32 * 4 + 3 - n % 32 / 8, 0x80 >> (n % 8)))
}
/// Fogueiras, chefes e itens pegos, como estão agora. A marca não conta as fogueiras que já vêm acesas: quem diz é o nível
/// (0 apagada), numa lista à parte, com o número em +8 e o nível em +C.
pub fn marcas() -> Option<Vec<u8>> {
    let p = ler::<usize>(ler::<usize>(base() + MARCAS)?).filter(|p| *p != 0)?;
    let mut m = vec![0u8; TANTAS];
    if !crate::eldenring::copia(p, m.as_mut_ptr(), TANTAS) { return None; }
    if let Some(lista) = (|| ler::<usize>(ler::<usize>(ler::<usize>(base() + FOGUEIRAS)?.checked_add(0xb68)?)?.checked_add(0x28)?))() {
        let mut e = ler::<usize>(lista);
        for _ in 0..80 {
            let Some(no) = e.filter(|e| *e != lista) else { break };
            let Some([id, nivel]) = no.checked_add(0x10).and_then(ler::<usize>).and_then(|i| i.checked_add(8)).and_then(ler::<[u32; 2]>) else { break };
            if (1..=100).contains(&nivel) && let Some((i, b)) = da_fogueira(id) { m[i] |= b; }
            e = ler(no);
        }
    }
    Some(m)
}

/// Tudo o que você tem agora, como (item com o tipo no topo, quantidade): 2048 lugares de 28 bytes, iguais aos do save.
pub fn itens() -> Option<Vec<[u32; 2]>> {
    let de = ler::<usize>(ler::<usize>(base() + DADOS)?.checked_add(0x10)?)?.checked_add(0x680)?;
    let mut b = vec![0u8; 2048 * 28];
    crate::eldenring::copia(de, b.as_mut_ptr(), b.len()).then(|| cheios(&b))
}
/// Em cada lugar: tipo, número, quantidade e mais quatro números.
fn cheios(b: &[u8]) -> Vec<[u32; 2]> {
    b.chunks_exact(28).map(|e| [0, 4, 8].map(|i| u32::from_le_bytes(e[i..i + 4].try_into().unwrap()))).filter(|e| e[1] != u32::MAX && e[2] > 0).map(|e| [e[0] & 0xf000_0000 | e[1] & 0x0fff_ffff, e[2]]).collect()
}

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

#[cfg(test)]
mod testes {
    #[test]
    fn lugares_cheios() {
        let l = |t: u32, i: u32, n: u32| [t, i, n, 1, 1, 0, 0].iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>();
        assert_eq!(super::cheios(&[l(0x4000_0000, 292, 6), l(0, u32::MAX, 0), l(0, 802_000, 1), l(0x2000_0000, 126, 0)].concat()), [[0x4000_0124, 6], [802_000, 1]]);
    }
    /// As marcas daqui e as que o Bittraker usa no save são as mesmas.
    #[test]
    fn marca_das_fogueiras() {
        let t = include_str!("../../nucleo/src/leitores/darksouls1.rs");
        let t = &t[t.find("// Fogueiras.").unwrap()..t.find("// Chefes.").unwrap()];
        let pares: Vec<Vec<u32>> = t.split('(').skip(1).map(|p| p.split(')').next().unwrap().split(", ").map(|n| n.parse().unwrap()).collect()).collect();
        assert_eq!(pares.len(), 44);
        for p in pares {
            let n = (p[1] % 1000) as usize;
            let area = super::AREAS.iter().position(|a| *a == p[1] / 10_000 % 1000).unwrap();
            assert_eq!(super::da_fogueira(p[0]), Some((0x500 + area * 0x500 + n / 32 * 4 + 3 - n % 32 / 8, 0x80 >> (n % 8))), "{p:?}");
        }
    }
}
