//! Cyberpunk 2077: o que já foi feito, lido da memória do jogo sem esperar o save. Só leitura.
//! Cada sistema guarda o seu numa tabela: missões, pontos do mapa, recipientes, mochila, veículos e viagens rápidas.
//! Uma parte que não bate com o formato esperado fica de fora, e nela continua valendo o save.
use crate::abiotic::copia;
use crate::cyberpunk::{classe, nome, ponteiro};
use crate::eldenring::ler;
use std::collections::BTreeSet;
use std::ptr;
use std::sync::atomic::{Ordering::SeqCst, fence};
use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::System::Memory::{CreateFileMappingW, FILE_MAP_WRITE, MapViewOfFile, PAGE_READWRITE};

/// A memória que o programa lê: marca, vez (ímpar enquanto escreve), quantos bytes e os bytes. Sem nenhum, vale o save.
pub struct Quadro { mem: *mut u8, antes: Vec<u8> }
const CABE: usize = 4 << 20;
impl Quadro {
    pub fn novo() -> Option<Quadro> {
        let n: Vec<u16> = "Local\\BittrakerSinais\0".encode_utf16().collect();
        let mem = unsafe { let h = CreateFileMappingW(INVALID_HANDLE_VALUE, ptr::null(), PAGE_READWRITE, 0, (12 + CABE) as u32, n.as_ptr()); MapViewOfFile(h, FILE_MAP_WRITE, 0, 0, 0).Value.cast::<u8>() };
        (!mem.is_null()).then(|| { let mut q = Quadro { mem, antes: vec![1] }; q.manda(&[]); q })
    }
    pub fn manda(&mut self, b: &[u8]) {
        if b == self.antes || b.len() > CABE { return; }
        unsafe {
            let c = self.mem.cast::<u32>();
            let vez = ptr::read_volatile(c.add(1)) | 1;
            ptr::write_volatile(c.add(1), vez); fence(SeqCst);
            ptr::write_volatile(c.add(2), b.len() as u32);
            ptr::copy_nonoverlapping(b.as_ptr(), self.mem.add(12), b.len()); fence(SeqCst);
            ptr::write_volatile(c.add(1), vez.wrapping_add(1));
            ptr::write_volatile(c, 0x4b_54_4b_42);
        }
        self.antes = b.to_vec();
    }
}

/// Os sistemas de onde sai o progresso, na ordem de `NOMES`.
pub type Sistemas = [usize; 5];
pub const NOMES: [u64; 5] = [nome("gameJournalManager"), nome("gamemappinsMappinSystem"), nome("gameContainerManager"), nome("gameTransactionSystem"), nome("gameScriptableSystemsContainer")];
/// Mais que isto numa tabela é leitura de lixo.
const MUITO: usize = 400_000;

/// Uma lista do jogo: onde começa, quantos cabem e quantos há.
fn lista(o: usize, passo: usize) -> Option<Vec<u8>> {
    let (de, cabe, n): (usize, u32, u32) = (ler(o)?, ler(o + 8)?, ler(o + 12)?);
    if n == 0 { return Some(vec![]); }
    if !ponteiro(de) || n > cabe || n as usize > MUITO { return None; }
    Some(copia(de, n as usize * passo)).filter(|b| !b.is_empty())
}
fn n4(b: &[u8], o: usize) -> u32 { u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) }
fn n8(b: &[u8], o: usize) -> u64 { u64::from_le_bytes(b[o..o + 8].try_into().unwrap()) }
fn sobe<T: PartialOrd>(v: &[T]) -> bool { v.windows(2).all(|w| w[0] < w[1]) }
/// Uma tabela do jogo por chave: cada grupo aponta o primeiro nó, e cada nó o seguinte. Devolve os nós.
fn tabela(o: usize, passo: usize) -> Option<Vec<Vec<u8>>> {
    let (grupos, n, q): (usize, u32, u32) = (ler(o)?, ler(o + 8)?, ler(o + 12)?);
    let (nos, cabe, tam): (usize, u32, u32) = (ler(o + 16)?, ler(o + 24)?, ler(o + 28)?);
    if n == 0 { return Some(vec![]); }
    if tam as usize != passo || n > cabe || cabe as usize > MUITO || q as usize > MUITO || !ponteiro(grupos) || !ponteiro(nos) { return None; }
    let (g, b) = (copia(grupos, q as usize * 4), copia(nos, cabe as usize * passo));
    let mut v = Vec::with_capacity(n as usize);
    for c in g.chunks_exact(4) {
        let mut i = n4(c, 0);
        while i != u32::MAX { let k = b.get(i as usize * passo..(i as usize + 1) * passo)?; v.push(k.to_vec()); if v.len() > n as usize { return None; } i = n4(k, 0); }
    }
    (v.len() == n as usize).then_some(v)
}

/// Missões, objetivos, pontos e fragmentos: o número de cada um e o estado (1 a 4).
fn diario(s: usize) -> Option<Vec<u8>> {
    let b = lista(s + 0x108, 20)?;
    let c: BTreeSet<u32> = b.chunks_exact(20).map(|x| n4(x, 0)).collect();
    if c.len() < 100 || c.len() * 20 != b.len() || b.chunks_exact(20).any(|x| x[4] > 4) { return None; }
    Some(b.chunks_exact(20).flat_map(|x| x[..5].iter().copied()).collect())
}
/// Os pontos que saíram do mapa porque foram resolvidos.
fn apagados(s: usize) -> Option<Vec<u8>> {
    let (c, v) = (lista(s + 0x118, 4)?, lista(s + 0x128, 6)?);
    if c.len() / 4 != v.len() / 6 { return None; }
    Some(c.chunks_exact(4).zip(v.chunks_exact(6)).filter(|x| x.1[..2] == [0, 0]).flat_map(|x| x.0.to_vec()).collect())
}
/// Recipientes já pegos e itens soltos já pegos. Cada recipiente tem um bit por lugar de item, ligado enquanto ninguém pegou: zero é tudo pego.
/// A contagem de itens ao lado não serve: ela fica em zero só por chegar perto, porque o jogo passa o conteúdo para o recipiente carregado.
fn vazios(s: usize) -> Option<Vec<u8>> {
    let (soltos, estado) = (lista(s + 0x78, 8)?, lista(s + 0x88, 1)?);
    if soltos.len() != estado.len() * 8 || !sobe(&soltos.chunks_exact(8).map(|x| n8(x, 0)).collect::<Vec<_>>()) { return None; }
    // O item solto está na lista desde que foi visto. Pego é 0x11; os outros números são de quem ainda tem algo.
    let mut v: Vec<u8> = soltos.chunks_exact(8).zip(&estado).filter(|x| *x.1 == 0x11).flat_map(|x| x.0.to_vec()).collect();
    for k in tabela(s + 0x48, 0x28)? { let i = n8(&k, 8); if k[16..18] == [0, 0] && i >> 32 != 0 { v.extend(i.to_le_bytes()); } }
    Some(v)
}
/// O registro de cada item da mochila e do esconderijo.
fn itens(s: usize) -> [Option<Vec<u8>>; 2] {
    let registros = |b: &[u8]| b.chunks_exact(16).map(|i| ler::<u64>(n8(i, 0) as usize + 0x40)).collect::<Option<BTreeSet<_>>>().map(|v| v.into_iter().flat_map(u64::to_le_bytes).collect());
    let Some(donos) = tabela(s + 0x50, 0x20) else { return [None, None] };
    let l: Vec<(u64, Vec<u8>)> = donos.iter().filter_map(|k| Some((n8(k, 8), lista(ler(n8(k, 16) as usize + 0xf0)?, 16)?))).collect();
    // O esconderijo é um só, aberto por vários lugares: a maior lista que se repete, com os mesmos itens, em donos diferentes.
    let mut resto: Vec<&Vec<u8>> = l.iter().filter(|x| x.0 != 1 && x.1.len() >= 16).map(|x| &x.1).collect();
    resto.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    [l.iter().find(|x| x.0 == 1).and_then(|x| registros(&x.1)), resto.windows(2).find(|w| w[0][..8] == w[1][..8]).and_then(|w| registros(w[0]))]
}
/// Os terminais de viagem rápida já conhecidos.
fn viagens(s: usize) -> Option<Vec<u8>> {
    const QUAL: u64 = nome("FastTravelSystem");
    const PONTO: u64 = nome("gameFastTravelPointData");
    let o = lista(s + 0x58, 16)?.chunks_exact(16).map(|x| n8(x, 0) as usize).find(|o| classe(*o) == Some(QUAL))?;
    let valores: usize = ler(o + 0x38)?;
    // O lugar da lista entre os valores do sistema muda com a versão: é a que guarda pontos de viagem.
    for d in (0..0x90).step_by(8) {
        let Some(b) = lista(valores + d, 16).filter(|b| b.len() >= 16) else { continue };
        if classe(n8(&b, 0) as usize) != Some(PONTO) { continue; }
        return b.chunks_exact(16).map(|x| ler::<u64>(n8(x, 0) as usize + 0x40)).collect::<Option<Vec<_>>>().map(|v| v.into_iter().flat_map(u64::to_le_bytes).collect());
    }
    None
}
/// Os veículos da garagem, que é uma peça do jogador.
fn veiculos(corpo: usize) -> Option<Vec<u8>> {
    const QUAL: u64 = nome("vehicleGarageComponent");
    let c = lista(corpo + 0xa0, 16)?.chunks_exact(16).map(|x| n8(x, 0) as usize).find(|c| classe(*c) == Some(QUAL))?;
    Some(lista(ler::<usize>(c + 0x98)? + 0x98, 0x18)?.chunks_exact(0x18).flat_map(|x| x[..8].to_vec()).collect())
}
/// Tudo junto: de cada parte, a letra, quantos bytes e os bytes. Sem o diário não serve: é ele que diz de que campanha se trata.
pub fn agora(s: &Sistemas, corpo: usize) -> Option<Vec<u8>> {
    if s.iter().zip(NOMES).any(|(o, n)| classe(*o) != Some(n)) { return None; }
    let mut v = vec![];
    let [mochila, esconderijo] = itens(s[3]);
    for (letra, p) in [(b'j', Some(diario(s[0])?)), (b'p', apagados(s[1])), (b'b', vazios(s[2])), (b'a', mochila), (b'e', esconderijo), (b't', viagens(s[4])), (b'c', veiculos(corpo))] {
        if let Some(p) = p { v.extend((letra as u32).to_le_bytes()); v.extend((p.len() as u32).to_le_bytes()); v.extend(p); }
    }
    Some(v)
}

#[cfg(test)]
mod testes {
    use super::*;
    fn fixo(v: Vec<u64>) -> usize { Box::leak(v.into_boxed_slice()).as_ptr() as usize }
    fn par(a: u32, b: u32) -> u64 { a as u64 | (b as u64) << 32 }
    fn bytes(b: Vec<u8>) -> usize { fixo(b.chunks(8).map(|c| { let mut x = [0; 8]; x[..c.len()].copy_from_slice(c); u64::from_le_bytes(x) }).collect()) }
    /// Três recipientes em dois grupos: um pego, o cofre de Vista del Rey (só carregado: contagem zero, dinheiro dentro) e um pego com sobra na contagem. Mais um item solto pego e um só visto; o nó que sobrou de um removido não conta.
    fn recipientes(n: u32) -> usize {
        let no = |segue: u32, id: u64, bits: u64, tem: u32| [par(segue, 0), id, bits, 0x1000, par(tem, tem)];
        let nos = fixo([no(2, 1 << 40 | 1, 0, 0), no(u32::MAX, 1 << 40 | 2, 0xffff, 0), no(u32::MAX, 1 << 40 | 3, 0, 2), no(u32::MAX, 1 << 40 | 4, 0, 0)].concat());
        let mut s = vec![0u64; 64];
        s[9] = fixo(vec![par(1, 0)]) as u64; s[10] = par(n, 2); s[11] = nos as u64; s[12] = par(4, 0x28);
        s[15] = fixo(vec![1 << 41, 1 << 42]) as u64; s[16] = par(2, 2); s[17] = fixo(vec![0x32_11]) as u64; s[18] = par(2, 2);
        fixo(s)
    }
    #[test]
    fn recipientes_vazios() {
        let v = vazios(recipientes(3)).unwrap();
        assert_eq!(v.chunks_exact(8).map(|x| n8(x, 0)).collect::<BTreeSet<_>>(), [1 << 41, 1 << 40 | 1, 1 << 40 | 3].into());
        // A conta não fecha: o jogo está mexendo, ou o formato mudou. Fica o save.
        assert!(vazios(recipientes(4)).is_none() && vazios(8).is_none());
    }
    #[test]
    fn estados() {
        let faz = |n: u32, estado: u8| { let b = (0..n).flat_map(|i| { let mut x = [0u8; 20]; x[..4].copy_from_slice(&(i * 7).to_le_bytes()); x[4] = estado; x }).collect(); let mut s = vec![0u64; 40]; s[33] = bytes(b) as u64; s[34] = par(n + 5, n); fixo(s) };
        let d = diario(faz(200, 3)).unwrap();
        assert_eq!((d.len(), n4(&d, 5), d[9]), (1000, 7, 3));
        assert!(diario(faz(200, 9)).is_none() && diario(faz(3, 1)).is_none());
        // Sistema trocado de lugar: nada é publicado.
        assert!(agora(&[faz(200, 3); 5], 0).is_none());
    }
}
