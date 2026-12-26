//! O recorte de cada área: a folha, os andares com algum ponto e a numeração deles.
use crate::{Fase, Fonte, Lugar, R, Tesouro, cena, desenho, nav};

/// Metros por ponto do desenho.
pub const PASSO: f32 = 0.25;

pub struct Planta { /** Canto de cima e canto de baixo da folha, em metros. */ pub r: [f32; 4], pub fase: Fase, pub niveis: nav::Niveis, /** Nível da navegação e o andar que ele é na tela: 0 é o que tem mais pontos. */ pub andares: Vec<(i8, i32)>, /** Já montada, quando o recorte precisou dela. */ pub cena: Option<cena::Cena> }
impl Planta {
    pub fn ler(j: &impl Fonte, i: usize) -> R<Planta> {
        let mut fase = j.fase(i)?;
        let niveis = nav::Niveis::separa(&fase.faces, &fase.vivos);
        let c = niveis.caixa(&fase.vivos, 30.);
        let c = if c[0] > c[2] { niveis.caixa(&fase.faces.iter().map(|t| t.p[0]).collect::<Vec<_>>(), 1.) } else { c };
        let mut r = [c[0] - 12., c[1] - 12., c[2] + 12., c[3] + 12.];
        let mut cena = None;
        if fase.vivos.is_empty() { let c = j.cena(i)?; r = visto(&c, &fase.faces, &niveis, r); cena = Some(c); }
        let dentro = |q: [f32; 3]| q[0] >= r[0] && q[1] >= r[1] && q[0] <= r[2] && q[1] <= r[3];
        fase.tesouros.retain(|t| dentro(t.pos) && !t.ganhos.is_empty());
        // A mesma fogueira aparece em mais de uma versão do lugar.
        let mut l: Vec<Lugar> = vec![];
        for q in std::mem::take(&mut fase.lugares) { if dentro(q.pos) && !l.iter().any(|x| x.grupo == q.grupo && x.nome == q.nome && (x.pos[0] - q.pos[0]).hypot(x.pos[1] - q.pos[1]) < 5.) { l.push(q); } }
        fase.lugares = l;
        // Só os andares com algum ponto. Numa arena vazia, o menor chão de tamanho decente: os maiores são planos de teste invisíveis.
        let mut n = std::collections::BTreeMap::<i8, usize>::new();
        for q in fase.tesouros.iter().map(|t| t.pos).chain(fase.lugares.iter().map(|f| f.pos)) { if let Some(a) = niveis.perto(q) { *n.entry(a).or_default() += 1; } }
        if n.is_empty() { n.extend(niveis.area.iter().filter(|a| a.1 >= 1000.).min_by(|a, b| a.1.total_cmp(&b.1)).map(|a| (a.0, 1))); }
        let base = n.iter().rev().max_by_key(|a| a.1).ok_or("nenhum andar")?.0;
        let ordem = n.keys().position(|k| k == base).unwrap() as i32;
        let andares = n.keys().enumerate().map(|(i, k)| (*k, i as i32 - ordem)).collect();
        Ok(Planta { r, fase, niveis, andares, cena })
    }
    pub fn andar(&self, q: [f32; 3]) -> Option<i32> { let n = self.niveis.perto(q)?; self.andares.iter().find(|a| a.0 == n).map(|a| a.1) }
    /// Onde há chão, em quadros de 4 metros: `[quadro, andar, altura]` em fila. É por aqui que se sabe em que andar está quem joga.
    pub fn chao(&self) -> serde_json::Value {
        let (l, w) = (4., ((self.r[2] - self.r[0]) / 4.) as i32 + 1);
        let mut v = std::collections::BTreeSet::new();
        for (p, n) in self.niveis.chao() {
            if p[0] < self.r[0] || p[1] < self.r[1] || p[0] > self.r[2] || p[1] > self.r[3] { continue; }
            if let Some(a) = self.andares.iter().find(|a| a.0 == n) { v.insert([((p[1] - self.r[1]) / l) as i32 * w + ((p[0] - self.r[0]) / l) as i32, a.1, (p[2] / 3.).round() as i32 * 3]); }
        }
        serde_json::json!({ "l": l, "w": w, "v": v.into_iter().flatten().collect::<Vec<_>>() })
    }
    /// Pontos do desenho em cada lado, sempre inteiros.
    pub fn tamanho(&self) -> (usize, usize) { (((self.r[2] - self.r[0]) / PASSO) as usize, ((self.r[3] - self.r[1]) / PASSO) as usize) }
    /// Tudo que perto de `q` é do grupo pedido, com um andar custando mais que o caminho no plano.
    pub fn perto<'a>(&'a self, q: &Tesouro, grupo: &str) -> Option<&'a Lugar> {
        self.fase.lugares.iter().filter(|l| l.grupo == grupo).min_by(|a, b| { let d = |f: &[f32; 3]| (f[0] - q.pos[0]).hypot(f[1] - q.pos[1]) + (f[2] - q.pos[2]).abs() * 3.; d(&a.pos).total_cmp(&d(&b.pos)) })
    }
}
/// Aperta a caixa até o que aparece no desenho: há arenas de 40 metros num chão de 500.
fn visto(c: &cena::Cena, n: &[nav::Face], s: &nav::Niveis, r: [f32; 4]) -> [f32; 4] {
    let (w, h) = ((r[2] - r[0]) as usize, (r[3] - r[1]) as usize);
    let mut v = [w, h, 0, 0];
    for k in s.area.iter().map(|a| a.0) {
        let (ch, _) = nav::chao_do(n, s, k, r[0], r[1], 1., w, h, 5.);
        let (o, _) = desenho::pinta(c, &desenho::Vista { x: r[0], y: r[1], passo: 1., w, h, chao: Some(&ch), vale: None, junta: 1 });
        for (i, p) in o.chunks_exact(3).enumerate() { if p.iter().map(|x| *x as u32).sum::<u32>() > 110 { v = [v[0].min(i % w), v[1].min(i / w), v[2].max(i % w), v[3].max(i / w)]; } }
    }
    if v[2] <= v[0] || v[3] <= v[1] { return r; }
    [(r[0] + v[0] as f32 - 10.).max(r[0]), (r[1] + v[1] as f32 - 10.).max(r[1]), (r[0] + v[2] as f32 + 10.).min(r[2]), (r[1] + v[3] as f32 + 10.).min(r[3])]
}
