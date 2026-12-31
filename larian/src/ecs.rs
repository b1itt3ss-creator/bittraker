//! Entidades do save (atributo `NewAge` do `Globals.lsf` e dos `LevelCache`): quem carrega o quê, quem morreu, o que foi aberto.
//! Todo endereço dentro do bloco conta a partir do byte 0x30.
use crate::{u32_, u64_};
use std::collections::HashMap;

pub type Guid = [u8; 16];
struct Comp { tam: usize, off: usize, usos: Vec<(usize, usize, usize)> }
pub struct Entidades<'a> { b: &'a [u8], comps: HashMap<String, Comp>, quem: usize }
/// Um componente de uma entidade.
#[derive(Clone, Copy)]
pub struct Dado<'a> { b: &'a [u8], o: usize, tam: usize }

impl<'a> Dado<'a> {
    pub fn bytes(&self) -> &'a [u8] { self.b.get(self.o..self.o + self.tam).unwrap_or(&[]) }
    pub fn u32(&self, o: usize) -> Option<u32> { u32_(self.b, self.o + o) }
    pub fn u64(&self, o: usize) -> Option<u64> { u64_(self.b, self.o + o) }
    pub fn guid(&self, o: usize) -> Option<Guid> { self.b.get(self.o + o..self.o + o + 16)?.try_into().ok() }
    /// Referência a outra entidade.
    pub fn entidade(&self, o: usize) -> Option<Guid> { let p = self.u64(o)? as usize; self.b.get(p..p.checked_add(16)?)?.try_into().ok() }
    /// O que está no endereço guardado aqui.
    pub fn aponta(&self, o: usize) -> Option<Dado<'a>> { let p = self.u64(o)? as usize; (p < self.b.len()).then_some(Dado { b: self.b, o: p, tam: 0 }) }
    /// Lista de elementos de `tam` bytes guardada à parte.
    pub fn lista(&self, o: usize, tam: usize) -> impl Iterator<Item = Dado<'a>> + use<'a> {
        let (a, z) = (self.u64(o).unwrap_or(0) as usize, self.u64(o + 8).unwrap_or(0) as usize);
        let (b, z) = (self.b, if z <= self.b.len() { z } else { 0 });
        (a..z.max(a)).step_by(tam).map(move |o| Dado { b, o, tam })
    }
    pub fn texto(&self, o: usize) -> Option<String> { let (p, n) = (self.u64(o)? as usize, self.u32(o + 8)? as usize); Some(String::from_utf8_lossy(self.b.get(p..p.checked_add(n)?)?).into_owned()) }
}

impl<'a> Entidades<'a> {
    pub fn ler(cru: &'a [u8]) -> Option<Entidades<'a>> {
        let b = cru.get(0x30..)?;
        let (t, z) = (u64_(cru, 0x10)? as usize, u32_(cru, 0x20)? as usize);
        let n = (u64_(cru, 0x18)? as usize).checked_sub(z)? / 48;
        let mut nomes = vec![];
        let mut comps = HashMap::new();
        for i in 0..n {
            let o = t + z + i * 48;
            let p = t + u64_(b, o)? as usize;
            // O tamanho tem 4 bytes: os 4 seguintes podem vir com sobra da memória do jogo.
            let nome = String::from_utf8_lossy(b.get(p..p.checked_add(u32_(b, o + 8)? as usize)?)?).into_owned();
            let nome = nome.strip_prefix("game.").unwrap_or(&nome).trim_end_matches("Component").to_string();
            comps.insert(nome.clone(), Comp { tam: u32_(b, o + 24)? as usize, off: u64_(b, o + 40)? as usize, usos: vec![] });
            nomes.push(nome);
        }
        let quem = comps.get("core.v0.EntityId")?.off;
        // Cada nível carregado diz, por componente, quais entidades o têm, na ordem em que os dados estão guardados.
        let nivel = comps.get("core.v0.Level")?.off;
        let (a, z) = (u64_(b, nivel + 16)? as usize, u64_(b, nivel + 24)? as usize);
        for o in (a..z).step_by(32) {
            let (ini, qual, q) = (u64_(b, o)?, u64_(b, o + 16)? as usize, u64_(b, o + 24)? as usize);
            if ini == u64::MAX { continue; }
            if let Some(c) = nomes.get(qual).and_then(|n| comps.get_mut(n)) { c.usos.push((ini as usize, 0, q)); }
        }
        Some(Entidades { b, comps, quem })
    }
    pub fn nomes(&self) -> impl Iterator<Item = (&str, usize, usize)> { self.comps.iter().map(|(k, c)| (k.as_str(), c.tam, c.usos.iter().map(|u| u.2).sum())) }
    pub fn de<'s>(&'s self, nome: &str) -> impl Iterator<Item = (Guid, Dado<'a>)> + use<'s, 'a> {
        let c = self.comps.get(nome);
        c.into_iter().flat_map(|c| c.usos.iter().map(move |u| (c, *u))).flat_map(move |(c, (ini, base, q))| (0..q).filter_map(move |i| {
            let e = u32_(self.b, ini + i * 4)? as usize;
            let g: Guid = self.b.get(self.quem + e * 16..self.quem + e * 16 + 16)?.try_into().ok()?;
            Some((g, Dado { b: self.b, o: c.off + base + i * c.tam, tam: c.tam }))
        }))
    }
}
