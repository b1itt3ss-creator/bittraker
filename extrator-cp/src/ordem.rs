//! Ordem em que os objetivos aparecem: segue as ligações dos roteiros de missão, do começo do jogo em diante.
use red::{Loja, Recurso, V};
use std::collections::{HashMap, HashSet};

struct Anda<'a> { l: &'a Loja, vistos: HashSet<String>, ordem: HashMap<u32, usize> }

/// Objetivo do diário → posição na ordem da história.
pub fn ler(l: &Loja) -> HashMap<u32, usize> {
    let mut a = Anda { l, vistos: HashSet::new(), ordem: HashMap::new() };
    for q in ["base\\quest\\cyberpunk2077.quest", "ep1\\quest\\ep1.quest"] { a.arquivo(q); }
    a.ordem
}

impl Anda<'_> {
    fn arquivo(&mut self, caminho: &str) {
        if caminho.is_empty() || !self.vistos.insert(caminho.into()) { return; }
        let Ok(r) = self.l.recurso(caminho) else { return };
        let o = r.obj(0);
        self.grafo(&r, o.g("graph"), 0);
    }
    fn grafo(&mut self, r: &Recurso, g: &V, fundo: usize) {
        if fundo > 40 || !g.ha() { return; }
        let g = r.segue(g);
        let nos: Vec<V> = g.g("nodes").l().iter().map(|n| r.segue(n)).collect();
        let mut dono = HashMap::new();
        for (i, n) in nos.iter().enumerate() { for s in n.g("sockets").l() { if let V::Ref(k) = s { dono.insert(*k, i); } } }
        let segue: Vec<Vec<usize>> = nos.iter().map(|n| n.g("sockets").l().iter().flat_map(|s| r.segue(s).g("connections").l().to_vec()).filter_map(|c| if let V::Ref(d) = r.segue(&c).g("destination") { dono.get(d).copied() } else { None }).collect()).collect();
        // Há mais de uma entrada (as de teste começam no meio): sai na ordem das ligações, com cada nó depois de tudo que leva a ele.
        let comeco = |n: &V| n.classe().contains("StartNode") || n.classe().contains("InputNode");
        let mut entradas: Vec<usize> = (0..nos.len()).collect();
        entradas.sort_by_key(|i| comeco(&nos[*i]));
        let (mut visto, mut fim) = (vec![false; nos.len()], vec![]);
        for e in entradas.into_iter().rev().collect::<Vec<_>>() {
            if visto[e] { continue; }
            visto[e] = true;
            let mut pilha = vec![(e, 0)];
            while let Some((i, k)) = pilha.last_mut() {
                if let Some(&j) = segue[*i].get(*k) { *k += 1; if !visto[j] { visto[j] = true; pilha.push((j, 0)); } } else { fim.push(*i); pilha.pop(); }
            }
        }
        for i in fim.into_iter().rev() { self.no(r, &nos[i], fundo); }
    }
    fn no(&mut self, r: &Recurso, n: &V, fundo: usize) {
        match n.classe() {
            "questPhaseNodeDefinition" => { self.arquivo(n.g("phaseResource").s()); self.grafo(r, n.g("phaseGraph"), fundo + 1); }
            "questJournalNodeDefinition" => { let p = r.segue(r.segue(n.g("type")).g("path")).g("realPath").s().to_string(); let k = self.ordem.len(); if !p.is_empty() { self.ordem.entry(red::diario::hash(&p)).or_insert(k); } }
            "questSceneNodeDefinition" => self.cena(n.g("sceneFile").s()),
            _ => {}
        }
    }
    /// As cenas têm objetivos dentro delas, numa lista já na ordem em que foram escritas.
    fn cena(&mut self, caminho: &str) {
        if caminho.is_empty() || !self.vistos.insert(caminho.into()) { return; }
        let Ok(r) = self.l.recurso(caminho) else { return };
        for i in 0..r.quantos() { if r.classe(i) == "questJournalNodeDefinition" { let n = r.obj(i); self.no(&r, &n, 0); } }
    }
}
