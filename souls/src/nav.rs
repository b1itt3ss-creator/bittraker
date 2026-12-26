//! Por onde dá para andar, separado em andares.

/// Uma face da navegação, já no mundo.
pub struct Face { pub p: [[f32; 3]; 3] }
const CEL: f32 = 0.5;
/// O chão da fase separado em níveis: em cada nível, um lugar tem um chão só.
pub struct Niveis { x: f32, y: f32, w: usize, h: usize, /** Chãos de cada célula: altura e nível. */ cel: Vec<Vec<(f32, i8)>>, /** Cada nível, do mais fundo ao mais alto, e os metros quadrados dele. */ pub area: Vec<(i8, f32)> }
impl Niveis {
    /// `pontos` é onde o jogo acontece (inimigos, itens, fogueiras): decide qual chão é o térreo.
    pub fn separa(f: &[Face], pontos: &[[f32; 3]]) -> Niveis {
        let r = f.iter().flat_map(|t| t.p).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |r, p| [r[0].min(p[0]), r[1].min(p[1]), r[2].max(p[0]), r[3].max(p[1])]);
        let (w, h) = (((r[2] - r[0]) / CEL) as usize + 2, ((r[3] - r[1]) / CEL) as usize + 2);
        let mut cel: Vec<Vec<(f32, i8)>> = vec![vec![]; w * h];
        for t in f { varre(t, r[0], r[1], CEL, w, h, |k, z| if !cel[k].iter().any(|c| (c.0 - z).abs() < 0.9) { cel[k].push((z, 0)); }); }
        // Folhas: cresce de célula em célula por alturas parecidas, sem pisar num lugar que a folha já ocupa.
        let mut folha: Vec<Vec<u32>> = cel.iter().map(|c| vec![u32::MAX; c.len()]).collect();
        let mut dona = vec![u32::MAX; w * h];
        let mut tam: Vec<usize> = vec![];
        for ini in 0..w * h { for q in 0..cel[ini].len() {
            if folha[ini][q] != u32::MAX { continue; }
            let id = tam.len() as u32;
            let mut fila = std::collections::VecDeque::from([(ini, q)]);
            folha[ini][q] = id; dona[ini] = id;
            let mut n = 0;
            while let Some((k, q)) = fila.pop_front() {
                n += 1;
                let z = cel[k][q].0;
                let (x, y) = (k % w, k / w);
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let (a, b) = (x as isize + dx, y as isize + dy);
                    if a < 0 || b < 0 || a as usize >= w || b as usize >= h { continue; }
                    let v = b as usize * w + a as usize;
                    if dona[v] == id { continue; }
                    // Perto demais de outra volta da mesma folha, em outra altura: é uma escada passando por cima de si mesma.
                    if let Some(p) = (0..cel[v].len()).filter(|p| folha[v][*p] == u32::MAX && (cel[v][*p].0 - z).abs() < 0.75).min_by(|p, q| (cel[v][*p].0 - z).abs().total_cmp(&(cel[v][*q].0 - z).abs())) { folha[v][p] = id; dona[v] = id; fila.push_back((v, p)); }
                }
            }
            tam.push(n);
        } }
        // A folha com mais vida e tamanho é o térreo. Das outras, cada uma pega o andar livre mais perto dele: para cima se passa por cima do que já está lá, para baixo se passa por baixo.
        let vale: Vec<bool> = tam.iter().map(|n| *n as f32 * CEL * CEL >= 12.).collect();
        let mut sobre = std::collections::HashMap::<u32, std::collections::HashMap<u32, [usize; 2]>>::new();
        for k in 0..w * h { for p in 0..cel[k].len() { for q in 0..cel[k].len() { let (a, b) = (folha[k][p], folha[k][q]); if a != b && vale[a as usize] && vale[b as usize] { sobre.entry(a).or_default().entry(b).or_default()[(cel[k][p].0 > cel[k][q].0) as usize] += 1; } } } }
        let mut ordem: Vec<usize> = (0..tam.len()).filter(|i| vale[*i]).collect();
        let mut vida = vec![0usize; tam.len()];
        for p in pontos {
            let (x, y) = (((p[0] - r[0]) / CEL) as isize, ((p[1] - r[1]) / CEL) as isize);
            if x < 0 || y < 0 || x as usize >= w || y as usize >= h { continue; }
            let k = y as usize * w + x as usize;
            if let Some(q) = (0..cel[k].len()).filter(|q| (cel[k][*q].0 - p[2]).abs() < 4.).min_by(|a, b| (cel[k][*a].0 - p[2]).abs().total_cmp(&(cel[k][*b].0 - p[2]).abs())) { vida[folha[k][q] as usize] += 1; }
        }
        // Chão sem nada, como um penhasco ou o fundo de um lago, pode ser enorme e não ser o térreo.
        ordem.sort_by_key(|i| std::cmp::Reverse(((1 + vida[*i]) as f64 * (tam[*i] as f64).sqrt()) as u64));
        let mut nivel = vec![i8::MIN; tam.len()];
        for i in ordem {
            let v: Vec<(i8, [usize; 2])> = sobre.get(&(i as u32)).into_iter().flatten().filter(|x| nivel[*x.0 as usize] != i8::MIN).map(|x| (nivel[*x.0 as usize], *x.1)).collect();
            let sobe = v.iter().map(|x| x.1[1]).sum::<usize>() >= v.iter().map(|x| x.1[0]).sum::<usize>();
            // Encostar numa beirada não conta como ocupar o andar.
            let livre = |n: i8| v.iter().filter(|x| x.0 == n).map(|x| x.1[0] + x.1[1]).sum::<usize>() * 50 <= tam[i];
            nivel[i] = (0..20i8).flat_map(|d| if sobe { [d, -d] } else { [-d, d] }).find(|n| livre(*n)).unwrap_or(0);
        }
        let mut soma = std::collections::BTreeMap::<i8, f32>::new();
        for k in 0..w * h { for q in 0..cel[k].len() { let f = folha[k][q] as usize; cel[k][q].1 = nivel[f]; if vale[f] { *soma.entry(nivel[f]).or_default() += CEL * CEL; } } }
        let area: Vec<(i8, f32)> = soma.into_iter().collect();
        eprintln!("{} folhas, {} valem; níveis: {area:.0?}", tam.len(), vale.iter().filter(|v| **v).count());
        Niveis { x: r[0], y: r[1], w, h, cel, area }
    }
    /// A caixa do chão que fica a menos de `folga` metros de algum dos pontos: pedaços de navegação perdidos longe de tudo ficam de fora.
    pub fn caixa(&self, pontos: &[[f32; 3]], folga: f32) -> [f32; 4] {
        let mut perto = vec![false; self.w * self.h];
        let g = (folga / CEL) as isize;
        for p in pontos { let (x, y) = (((p[0] - self.x) / CEL) as isize, ((p[1] - self.y) / CEL) as isize); for b in (y - g).max(0)..(y + g).min(self.h as isize) { let (i, f) = ((x - g).max(0), (x + g).min(self.w as isize)); if i < f { perto[b as usize * self.w + i as usize..b as usize * self.w + f as usize].fill(true); } } }
        (0..self.w * self.h).filter(|k| perto[*k] && self.cel[*k].iter().any(|c| c.1 != i8::MIN)).fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |r, k| { let (x, y) = (self.x + (k % self.w) as f32 * CEL, self.y + (k / self.w) as f32 * CEL); [r[0].min(x), r[1].min(y), r[2].max(x), r[3].max(y)] })
    }
    /// Para o que está fora do chão andável, como um item numa beirada: o andar mais perto, com a altura pesando o dobro.
    pub fn perto(&self, p: [f32; 3]) -> Option<i8> {
        self.de(p).or_else(|| {
            let (x, y, g) = (((p[0] - self.x) / CEL) as isize, ((p[1] - self.y) / CEL) as isize, (15. / CEL) as isize);
            let mut m = (f32::MAX, None);
            for b in (y - g).max(0)..(y + g).min(self.h as isize) { for a in (x - g).max(0)..(x + g).min(self.w as isize) { for c in &self.cel[b as usize * self.w + a as usize] { if c.1 == i8::MIN { continue; } let d = ((a - x) as f32).hypot((b - y) as f32) * CEL + (c.0 - p[2]).abs() * 2.; if d < m.0 { m = (d, Some(c.1)); } } } }
            m.1
        })
    }
    /// Todo o chão com nível: o meio da célula, na altura dela.
    pub fn chao(&self) -> impl Iterator<Item = ([f32; 3], i8)> + '_ {
        self.cel.iter().enumerate().flat_map(move |(k, c)| c.iter().filter(|c| c.1 != i8::MIN).map(move |c| ([self.x + ((k % self.w) as f32 + 0.5) * CEL, self.y + ((k / self.w) as f32 + 0.5) * CEL, c.0], c.1)))
    }
    /// O nível de um ponto do mundo, pelo chão mais próximo na altura.
    pub fn de(&self, p: [f32; 3]) -> Option<i8> {
        let (x, y) = (((p[0] - self.x) / CEL) as isize, ((p[1] - self.y) / CEL) as isize);
        (0..5isize).find_map(|r| (-r..=r).flat_map(|b| (-r..=r).map(move |a| (a, b))).filter(|(a, b)| a.abs().max(b.abs()) == r).filter_map(|(a, b)| { let (x, y) = (x + a, y + b); (x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h).then(|| y as usize * self.w + x as usize) })
            .flat_map(|k| &self.cel[k]).filter(|c| c.1 != i8::MIN && (c.0 - p[2]).abs() < 4.).min_by(|a, b| (a.0 - p[2]).abs().total_cmp(&(b.0 - p[2]).abs())).map(|c| c.1))
    }
}
fn varre(t: &Face, x0: f32, y0: f32, passo: f32, w: usize, h: usize, mut f: impl FnMut(usize, f32)) {
    let [a, b, d] = t.p.map(|p| [(p[0] - x0) / passo, (p[1] - y0) / passo, p[2]]);
    let area = (b[0] - a[0]) * (d[1] - a[1]) - (b[1] - a[1]) * (d[0] - a[0]);
    if area.abs() < 1e-6 { return; }
    let lim = |e: usize, m: usize| (a[e].min(b[e]).min(d[e]).max(0.) as isize, (a[e].max(b[e]).max(d[e]).max(-1.) as isize).min(m as isize - 1));
    let ((ax, bx), (ay, by)) = (lim(0, w), lim(1, h));
    for y in ay..=by { for x in ax..=bx {
        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
        let wb = ((px - a[0]) * (d[1] - a[1]) - (py - a[1]) * (d[0] - a[0])) / area;
        let wd = ((b[0] - a[0]) * (py - a[1]) - (b[1] - a[1]) * (px - a[0])) / area;
        if wb >= -1e-3 && wd >= -1e-3 && wb + wd <= 1.001 { f(y as usize * w + x as usize, a[2] * (1. - wb - wd) + b[2] * wb + d[2] * wd); }
    } }
}
/// A altura do chão de um nível em cada ponto e se o ponto é desse nível. Onde ele não tem chão, vale o de baixo mais alto; sem nenhum, o de cima mais baixo.
#[allow(clippy::too_many_arguments)]
pub fn chao_do(f: &[Face], s: &Niveis, n: i8, x0: f32, y0: f32, passo: f32, w: usize, h: usize, folga: f32) -> (Vec<f32>, Vec<bool>) {
    let (mut c, mut nota) = (vec![f32::NAN; w * h], vec![i16::MIN; w * h]);
    for t in f { varre(t, x0, y0, passo, w, h, |k, z| {
        let q = s.y; let (x, y) = (x0 + ((k % w) as f32 + 0.5) * passo, y0 + ((k / w) as f32 + 0.5) * passo);
        let i = ((y - q) / CEL) as usize * s.w + ((x - s.x) / CEL) as usize;
        let Some(m) = s.cel.get(i).and_then(|c| c.iter().min_by(|a, b| (a.0 - z).abs().total_cmp(&(b.0 - z).abs()))).map(|c| c.1).filter(|m| *m != i8::MIN) else { return };
        let v = if m == n { 100 } else if m < n { 50 + m as i16 } else { 40 - m as i16 };
        if v > nota[k] || v == nota[k] && z > c[k] { nota[k] = v; c[k] = z; }
    }); }
    let mut do_nivel: Vec<bool> = nota.iter().map(|v| *v == 100).collect();
    // Primeiro o próprio nível se espalha até as paredes, depois os outros.
    for so in [true, false] {
        let mut borda: Vec<usize> = (0..w * h).filter(|i| !c[*i].is_nan() && do_nivel[*i] == so).collect();
        for r in 0..(if so { 1.5 } else { folga } / passo) as usize {
            let mut nova = vec![];
            for i in borda {
                let (x, y) = (i % w, i / w);
                let mut viz = |k: usize| if c[k].is_nan() || so && !do_nivel[k] { c[k] = c[i]; do_nivel[k] = do_nivel[i]; nova.push(k); };
                if x > 0 { viz(i - 1); } if x + 1 < w { viz(i + 1); } if y > 0 { viz(i - w); } if y + 1 < h { viz(i + w); }
                if r % 2 == 1 { if x > 0 && y > 0 { viz(i - w - 1); } if x + 1 < w && y > 0 { viz(i - w + 1); } if x > 0 && y + 1 < h { viz(i + w - 1); } if x + 1 < w && y + 1 < h { viz(i + w + 1); } }
            }
            borda = nova;
        }
    }
    (c, do_nivel)
}
