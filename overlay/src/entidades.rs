//! Baldur's Gate 3: onde o jogo guarda cada coisa do mundo, lido da memória dele. Só leitura.
//! Tudo no jogo é uma entidade feita de peças (`eoc::inventory::MemberComponent`, `ls::CameraComponent`…). Entidades com as mesmas peças
//! moram numa mesma classe, e a classe diz quais são: saber se um item foi pego é saber se a dele tem a peça de quem está num inventário.
//! O número de cada peça muda com a versão: é achado pelo nome, e os mundos pelo formato, sem endereço fixo.
use crate::abiotic::copia;
use crate::eldenring::ler;
use std::collections::{HashMap, HashSet};

fn n4(b: &[u8], o: usize) -> u32 { u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) }
fn n8(b: &[u8], o: usize) -> usize { usize::from_le_bytes(b[o..o + 8].try_into().unwrap()) }
fn f4(b: &[u8], o: usize) -> f32 { f32::from_le_bytes(b[o..o + 4].try_into().unwrap()) }
fn aponta(p: usize) -> bool { p > 0xffff && p >> 47 == 0 && p % 8 == 0 }
/// Mais que isto numa lista é leitura de lixo.
const MUITO: usize = 1 << 20;
/// Uma lista do jogo dentro de `b`: onde começa e quantos há.
fn lista(b: &[u8], o: usize) -> Option<(usize, usize)> { let (p, cabe, n) = (n8(b, o), n4(b, o + 8) as usize, n4(b, o + 12) as usize); (n == 0 || aponta(p) && n <= cabe && cabe <= MUITO).then_some((p, n)) }
/// Uma parte da memória que pode ter páginas sem dono: o que falta fica zerado.
fn inteira((de, n): (usize, usize)) -> Vec<u8> { let mut v = Vec::with_capacity(n); while v.len() < n { let k = (n - v.len()).min(4096 - (de + v.len()) % 4096); let b = copia(de + v.len(), k); if b.is_empty() { v.resize(v.len() + k, 0); } else { v.extend(b); } } v }

/// O número das peças que interessam.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pecas { dentro: usize, aberto: usize, item: usize, camera: usize }
const NOMES: [&str; 4] = ["eoc::inventory::MemberComponent", "eoc::item::HasOpenedComponent", "eoc::item::ItemComponent", "ls::CameraComponent"];
impl Pecas {
    /// Ao abrir, o jogo encadeia um registro por tipo: onde fica o número, o nome, o tamanho dele e o registro anterior.
    /// Há várias correntes com os mesmos nomes; a das classes é a que tem os quatro e nenhum aviso de um quadro só.
    fn achar(dados: (usize, usize), b: &[u8]) -> Option<Pecas> {
        let (lo, hi) = (dados.0, dados.0 + b.len());
        let dentro = |p: usize| p >= lo && p + 32 <= hi && p % 8 == 0;
        let mut nos: HashMap<usize, (usize, usize)> = HashMap::new();
        let mut nomes: Vec<(usize, String)> = vec![];
        for o in (0..b.len().saturating_sub(31)).step_by(8) {
            let (v, n, t, antes) = (n8(b, o), n8(b, o + 8), n4(b, o + 16) as usize, n8(b, o + 24));
            if v < lo || v + 4 > hi || n < 0x10000 || n >> 47 != 0 || !(8..400).contains(&t) || antes != 0 && !dentro(antes) { continue; }
            let s = copia(n, t + 1);
            if s.len() != t + 1 || s[t] != 0 || !s[..t].iter().all(|c| (0x20..0x7f).contains(c)) { continue; }
            nos.insert(lo + o, (v, antes));
            let s = String::from_utf8(s[..t].to_vec()).ok()?;
            if NOMES.contains(&s.as_str()) || s.ends_with("OneFrameComponent") && !s.contains('<') { nomes.push((lo + o, s)); }
        }
        let fim = |mut x: usize| { for _ in 0..100_000 { match nos.get(&x) { Some((_, a)) if *a != 0 => x = *a, _ => break } } x };
        let mut por: HashMap<usize, ([Option<usize>; 4], bool)> = HashMap::new();
        for (no, s) in &nomes {
            let e = por.entry(fim(*no)).or_default();
            match NOMES.iter().position(|n| n == s) { Some(i) => { let n = n4(b, nos[no].0 - lo) as usize; e.0[i] = (n < 2048).then_some(n); } None => e.1 = true }
        }
        // Sem quadro único primeiro; se a versão misturar, a corrente em que os números são menores.
        let mut v: Vec<_> = por.into_values().filter_map(|(n, um)| { let [a, b, c, d] = n; Some((um, Pecas { dentro: a?, aberto: b?, item: c?, camera: d? })) }).collect();
        v.sort_by_key(|x| (x.0, x.1.dentro));
        v.first().map(|x| x.1)
    }
}

/// Uma classe: as peças dela, um bit por número.
const CLASSE: usize = 0x200;
fn classes(mundo: usize) -> Option<Vec<Vec<u8>>> {
    let d = copia(ler::<usize>(mundo + 0x210).filter(|p| aponta(*p))?, 16);
    let (l, n) = if d.is_empty() { return None } else { lista(&d, 0)? };
    if !(50..100_000).contains(&n) { return None; }
    let b = copia(l, n * 8);
    if b.is_empty() { return None; }
    Some(b.chunks_exact(8).map(|c| copia(n8(c, 0), CLASSE)).filter(|c| !c.is_empty()).collect())
}
fn tem(c: &[u8], peca: usize) -> bool { c[peca / 8] >> (peca % 8) & 1 == 1 }

/// De onde se chega ao mundo do servidor, ao do cliente e às peças.
pub struct Mundos { jogo: (usize, usize), dados: (usize, usize), /** Procuras seguidas sem câmera. */ sem: u32, pecas: Pecas, /** Valor global que aponta quem conhece o mundo e o nome de cada entidade. */ servidor: usize, /** Valor global e quanto somar. */ cliente: Option<(usize, usize)> }
impl Mundos {
    /// Só com uma campanha aberta.
    pub fn achar(jogo: (usize, usize), dados: (usize, usize)) -> Option<Mundos> {
        let b = inteira(dados);
        let pecas = Pecas::achar(dados, &b)?;
        let fora = |p: usize| aponta(p) && !(p >= jogo.0 && p < jogo.0 + jogo.1);
        let servidor = (0..b.len() - 7).step_by(8).find(|o| {
            let c = if fora(n8(&b, *o)) { copia(n8(&b, *o), 0x20) } else { vec![] };
            !c.is_empty() && fora(n8(&c, 0)) && fora(n8(&c, 0x18)) && ids(n8(&c, 0x18)).is_some_and(|v| v.len() > 200) && classes(n8(&c, 0)).is_some_and(|c| c.len() > 50 && c.iter().any(|c| tem(c, pecas.item)))
        })? + dados.0;
        Some(Mundos { jogo, dados, sem: 0, pecas, servidor, cliente: None })
    }
    fn procura_cliente(&self) -> Option<(usize, usize)> {
        let (b, base, j) = (inteira(self.dados), self.dados.0, self.jogo);
        let fora = |p: usize| aponta(p) && !(p >= j.0 && p < j.0 + j.1);
        let mut nao = HashSet::new();
        for o in (0..b.len() - 7).step_by(8) {
            let p = n8(&b, o);
            if !fora(p) { continue; }
            for (i, w) in dentro_de(p).into_iter().enumerate() {
                if !fora(w) || !nao.insert(w) { continue; }
                if !cameras(w, self.pecas.camera).is_empty() { return Some((base + o, i * 8)); }
            }
        }
        None
    }
    /// Cada item do nível: o nome (16 bytes) e o estado, 1 dentro de um inventário e 2 já aberto. Em ordem, para comparar.
    pub fn itens(&self) -> Option<Vec<u8>> {
        let c = copia(ler::<usize>(self.servidor)?, 0x20);
        if c.is_empty() { return None; }
        let mut estado: HashMap<u64, u8> = HashMap::new();
        for c in classes(n8(&c, 0))?.iter().filter(|c| tem(c, self.pecas.item)) {
            let (l, n) = lista(c, 0x1e0)?;
            let e = tem(c, self.pecas.dentro) as u8 | (tem(c, self.pecas.aberto) as u8) << 1;
            let b = copia(l, n * 8);
            if b.len() != n * 8 { return None; }
            for x in b.chunks_exact(8) { estado.insert(n8(x, 0) as u64, e); }
        }
        let mut v: Vec<[u8; 17]> = ids(n8(&c, 0x18))?.into_iter().filter_map(|(g, e)| { let mut x = [0; 17]; x[..16].copy_from_slice(&g); x[16] = *estado.get(&e)?; Some(x) }).collect();
        v.sort_unstable();
        (v.len() > 100).then(|| v.concat())
    }
    fn achadas(&self) -> Vec<usize> { self.cliente.and_then(|(g, o)| ler::<usize>(ler::<usize>(g)?.checked_add(o)?)).map_or(vec![], |w| cameras(w, self.pecas.camera)) }
    /// As câmeras do jogo aberto. O endereço de cada uma dura enquanto a partida dura. Num carregamento ainda não há nenhuma: procura de novo, cada vez mais espaçado.
    pub fn cameras(&mut self) -> Vec<usize> {
        let v = self.achadas();
        if !v.is_empty() { self.sem = 0; return v; }
        self.sem += 1;
        if !self.sem.is_power_of_two() && self.sem % 16 != 0 { return v; }
        self.cliente = self.procura_cliente();
        self.achadas()
    }
}
/// Duas leituras seguidas de [`Mundos::itens`]: onde discordam, fica o que se sabia.
pub fn confirma(antes: &[u8], a: &[u8], b: &[u8]) -> Vec<u8> {
    let m = |v: &[u8]| -> HashMap<[u8; 16], u8> { v.chunks_exact(17).map(|x| (x[..16].try_into().unwrap(), x[16])).collect() };
    let (antes, a, b) = (m(antes), m(a), m(b));
    let todos: std::collections::BTreeSet<&[u8; 16]> = antes.keys().chain(a.keys()).chain(b.keys()).collect();
    todos.into_iter().filter_map(|g| { let e = if a.get(g) == b.get(g) { a.get(g) } else { antes.get(g) }?; Some(g.iter().copied().chain([*e]).collect::<Vec<_>>()) }).flatten().collect()
}
/// O que um objeto do jogo aponta. Ele pode passar de uma página de memória para a outra.
fn dentro_de(p: usize) -> Vec<usize> { inteira((p, 0x400)).chunks_exact(8).map(|w| n8(w, 0)).collect() }
/// O nome de cada entidade e o número dela.
fn ids(o: usize) -> Option<Vec<([u8; 16], u64)>> {
    let b = copia(o + 8, 0x40);
    if b.is_empty() { return None; }
    let ((k, n), v) = (lista(&b, 0x20)?, n8(&b, 0x30));
    if n == 0 || !aponta(v) { return None; }
    let (k, v) = (copia(k, n * 16), copia(v, n * 8));
    (k.len() == n * 16 && v.len() == n * 8).then(|| k.chunks_exact(16).zip(v.chunks_exact(8)).map(|(k, v)| (k.try_into().unwrap(), n8(v, 0) as u64)).collect())
}
/// Tamanho da peça de câmera.
const PASSO: usize = 0xb0;
fn cameras(mundo: usize, peca: usize) -> Vec<usize> {
    let mut v = vec![];
    for c in classes(mundo).into_iter().flatten().filter(|c| tem(c, peca)) {
        // Os números das peças da classe e a coluna de cada uma.
        let (Some((k, n)), Some((_, q))) = (lista(&c, 0x1a0), lista(&c, 0x1e0)) else { continue };
        if q == 0 || n == 0 || n > 4096 { continue; }
        let k = copia(k, n * 2);
        let Some(i) = k.chunks_exact(2).position(|x| u16::from_le_bytes([x[0], x[1]]) as usize == peca) else { continue };
        let Some(col) = ler::<u8>(n8(&c, 0x1b0) + i) else { continue };
        let Some(b) = ler::<usize>(n8(&c, 0x138)).filter(|p| aponta(*p)).and_then(|p| ler::<usize>(p + col as usize * 16)).filter(|p| aponta(*p)) else { continue };
        for i in 0..q.min(64) { if let Some(o) = ler::<usize>(b + i * PASSO + 8).filter(|p| aponta(*p)) && Camera::ler(o).is_some() { v.push(o); } }
    }
    v
}

/// A câmera como o jogo a usa neste quadro.
#[derive(Clone, Copy)]
pub struct Camera { /** O ponto que ela segue. */ pub meio: [f32; 3], /** Mundo para tela: x, y e quanto está à frente. */ m: [[f32; 4]; 4] }
impl Camera {
    pub fn ler(o: usize) -> Option<Camera> { Camera::de(&copia(o, 0x1d0)) }
    /// A própria câmera se confere: ela está no lugar dela, à frente de nada, e o ponto que segue cai no meio da tela.
    fn de(b: &[u8]) -> Option<Camera> {
        if b.len() < 0x1d0 { return None; }
        let v = |o: usize| std::array::from_fn::<f32, 3, _>(|i| f4(b, o + i * 4));
        let c = Camera { meio: v(0x4c), m: std::array::from_fn(|i| std::array::from_fn(|k| f4(b, 0x190 + i * 16 + k * 4))) };
        let olho = v(0x100);
        if !c.m.iter().flatten().chain(&c.meio).chain(&olho).all(|x| x.is_finite() && x.abs() < 1e6) || c.meio == [0.; 3] { return None; }
        let ((p, frente), d) = (c.ve(c.meio), (0..3).map(|i| (c.meio[i] - olho[i]).powi(2)).sum::<f32>().sqrt());
        (d > 0.5 && (frente - d).abs() < 0.05 * d + 0.5 && p[0].abs() < 0.2 && p[1].abs() < 0.2 && c.frente(olho).abs() < 0.5).then_some(c)
    }
    fn linha(&self, p: [f32; 3], k: usize) -> f32 { p[0] * self.m[0][k] + p[1] * self.m[1][k] + p[2] * self.m[2][k] + self.m[3][k] }
    fn frente(&self, p: [f32; 3]) -> f32 { self.linha(p, 3) }
    /// De -1 a 1 em cada eixo, para baixo é mais, e quanto está à frente.
    pub fn ve(&self, p: [f32; 3]) -> ([f32; 2], f32) { let f = self.frente(p); let d = f.abs().max(1e-3); ([self.linha(p, 0) / d, -self.linha(p, 1) / d], f) }
}

#[cfg(test)]
mod testes {
    use super::*;
    /// A câmera lida do jogo em 2026-12-31, no Templo da Mão Espalmada.
    fn real() -> Vec<u8> {
        let mut b = vec![0u8; 0x1d0];
        let mut poe = |o: usize, v: &[u32]| for (i, x) in v.iter().enumerate() { b[o + i * 4..o + i * 4 + 4].copy_from_slice(&x.to_le_bytes()); };
        poe(0x4c, &[0x4112ccdf, 0xc0ccae32, 0xc47bcb0e]);
        poe(0x100, &[0x4184c546, 0x3fb71add, 0xc47a7a6a]);
        poe(0x190, &[0xbf1ff42d, 0xbf82d804, 0x3881b5c1, 0xbf1e5251, 0xb30a4f8b, 0x3fba62f2, 0x3888cbd9, 0xbf26f891, 0x3f61afa2, 0xbf39783f, 0x3837dcd2, 0xbee06b50, 0x445f691b, 0xc431bfac, 0x3e123cdd, 0xc3d5faea]);
        b
    }
    #[test]
    fn camera_do_jogo() {
        let c = Camera::de(&real()).unwrap();
        let ([x, y], f) = c.ve(c.meio);
        assert!(x.abs() < 0.02 && y.abs() < 0.02 && (f - 12.).abs() < 0.3, "{x} {y} {f}");
        // Um metro acima de quem ela segue fica mais alto na tela; atrás da câmera, a conta diz que é atrás.
        assert!(c.ve([c.meio[0], c.meio[1] + 1., c.meio[2]]).0[1] < y - 0.05);
        assert!(c.ve([30., 14., -991.]).1 < 0.);
        // Fora do lugar, não é câmera.
        let mut b = real(); b[0x4c..0x50].copy_from_slice(&500f32.to_le_bytes());
        assert!(Camera::de(&b).is_none() && Camera::de(&[0; 0x1d0]).is_none() && Camera::de(&[]).is_none());
    }
    /// Visto no jogo em 2026-12-31: quem apontava o mundo estava a 368 bytes do fim da página, e o ponteiro 0x3D0 adiante, na outra.
    #[test]
    fn objeto_em_duas_paginas() {
        let m = vec![0u8; 3 * 4096];
        let p = (m.as_ptr() as usize).next_multiple_of(4096) + 4096 - 368;
        unsafe { ((p + 0x3d0) as *mut usize).write_volatile(0x15c26b13500); }
        assert_eq!(dentro_de(p)[0x3d0 / 8], 0x15c26b13500);
        drop(m);
    }
    #[test]
    fn so_vale_o_que_se_repete() {
        let v = |l: &[(u8, u8)]| l.iter().flat_map(|(g, e)| [[*g; 16].as_slice(), &[*e]].concat()).collect::<Vec<u8>>();
        let antes = v(&[(1, 0), (2, 0), (3, 0), (4, 0)]);
        // 1 foi pego; 2 sumiu só numa leitura; 3 sumiu de vez; 5 apareceu; 6 só passou.
        assert_eq!(confirma(&antes, &v(&[(1, 1), (4, 0), (5, 0), (6, 1)]), &v(&[(1, 1), (2, 0), (4, 0), (5, 0)])), v(&[(1, 1), (2, 0), (4, 0), (5, 0)]));
        assert_eq!(confirma(&antes, &antes, &antes), antes);
    }
    #[test]
    fn numero_pelo_nome() {
        let mut nomes: Vec<Vec<u8>> = NOMES.iter().map(|n| [n.as_bytes(), &[0]].concat()).collect();
        nomes.push(b"esv::AlgoOneFrameComponent\0".to_vec());
        // Duas correntes com os mesmos nomes: a segunda tem um aviso de um quadro só.
        let mut d = vec![0u64; 100];
        let base = d.as_ptr() as usize;
        let mut antes = 0;
        for (i, (n, v)) in [(0, 0x369), (1, 0x37b), (2, 0x386), (3, 0x72f)].into_iter().chain([(0, 0x3de), (1, 0x3f1), (2, 0x400), (3, 0x405), (4, 0x10)]).enumerate() {
            if i == 4 { antes = 0; }
            d[90 + i] = v;
            let o = i * 5;
            (d[o], d[o + 1], d[o + 2], d[o + 3]) = ((base + (90 + i) * 8) as u64, nomes[n].as_ptr() as u64, nomes[n].len() as u64 - 1, antes);
            antes = (base + o * 8) as u64;
        }
        let b: Vec<u8> = d.iter().flat_map(|x| x.to_le_bytes()).collect();
        assert_eq!(Pecas::achar((base, b.len()), &b), Some(Pecas { dentro: 0x369, aberto: 0x37b, item: 0x386, camera: 0x72f }));
    }
}
