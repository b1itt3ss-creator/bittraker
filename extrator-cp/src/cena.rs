//! A cidade vista de cima: o mesmo terreno, as mesmas ruas e os mesmos prédios do mapa 3D do jogo.
use red::{Loja, V, malha, pacote::Pacote, textura};

#[derive(Clone, Copy, PartialEq)]
#[repr(u8)]
pub enum Tipo { Terra, Agua, Rua, Beira, Metro, Predio, Marco }
pub struct Tri { pub p: [[f32; 3]; 3], pub t: Tipo }

type M3 = [[f64; 3]; 3];
fn gira(q: [f64; 4]) -> M3 {
    let n = q.iter().map(|x| x * x).sum::<f64>().sqrt().max(1e-9);
    let [x, y, z, w] = q.map(|v| v / n);
    [[1.0 - 2.0 * (y * y + z * z), 2.0 * (x * y - z * w), 2.0 * (x * z + y * w)], [2.0 * (x * y + z * w), 1.0 - 2.0 * (x * x + z * z), 2.0 * (y * z - x * w)], [2.0 * (x * z - y * w), 2.0 * (y * z + x * w), 1.0 - 2.0 * (x * x + y * y)]]
}
fn aplica(m: &M3, p: [f64; 3]) -> [f64; 3] { std::array::from_fn(|i| m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2]) }
fn quat(v: &V) -> [f64; 4] { let q = ["i", "j", "k", "r"].map(|k| v.g(k).n()); if q.iter().all(|x| *x == 0.0) { [0.0, 0.0, 0.0, 1.0] } else { q } }

pub fn ler(l: &Loja) -> Result<Vec<Tri>, String> {
    let r = l.recurso("base\\entities\\cameras\\3dmap\\3dmap_view.ent")?;
    let b = r.bloco(r.obj(0).g("compiledData")).ok_or("o mapa 3D do jogo veio vazio")?;
    let p = Pacote::ler(&b).ok_or("o mapa 3D do jogo mudou de formato")?;
    let mut t = vec![];
    let sopa = l.recurso("base\\entities\\cameras\\3dmap\\3dmap_triangle_soup.mesh")?;
    let mats = malha::materiais(&sopa);
    let comps: Vec<V> = (0..p.quantos()).map(|i| p.obj(i)).filter(|o| o.classe().contains("MeshComponent")).collect();
    // Um componente preso a outro soma o lugar dele.
    let lugar = |c: &V| { let f = c.g("localTransform"); (f.g("Position").mundo(), quat(f.g("Orientation"))) };
    let dono = |c: &V| -> Option<V> { let h = p.segue(c.g("parentTransform")); let n = h.g("bindName").s().to_string(); (!n.is_empty()).then(|| comps.iter().find(|x| x.g("name").s() == n).cloned())? };
    for c in &comps {
        let (nome, arq) = (c.g("name").s(), c.g("mesh").s().to_string());
        let tipo = match arq.rsplit('\\').next().unwrap_or("") {
            "3dmap_terrain.mesh" | "3dmap_cliffs.mesh" => Tipo::Terra, "3dmap_water.mesh" => Tipo::Agua, "3dmap_roads.mesh" => Tipo::Rua, "3dmap_roads_borders.mesh" => Tipo::Beira, "3dmap_metro.mesh" => Tipo::Metro,
            "3dmap_triangle_soup.mesh" => Tipo::Predio, n if n.starts_with("3dmap_coll") || n.starts_with("mappin") || n == "box.w2mesh" || n.is_empty() => continue, _ => Tipo::Marco };
        if nome.contains("seethrou") { continue; }
        let (mut o, q) = lugar(c);
        let mut m = gira(q);
        if let Some(d) = dono(c) { let (po, pq) = lugar(&d); let pm = gira(pq); let a = aplica(&pm, o); o = std::array::from_fn(|i| a[i] + po[i]); m = std::array::from_fn(|i| std::array::from_fn(|k| (0..3).map(|j| pm[i][j] * m[j][k]).sum())); }
        if tipo == Tipo::Predio {
            let Some((_, v)) = mats.iter().find(|x| x.0 == c.g("meshAppearance").s()) else { continue };
            predios(l, v, o, &mut t)?;
            continue;
        }
        let e = c.g("visualScale");
        let e = if e.ha() { e.vec3() } else { [1.0; 3] };
        let Some(r) = l.recurso(&arq).ok() else { continue };
        for k in malha::ler(&r).unwrap_or_default() {
            let v: Vec<[f32; 3]> = k.pos.iter().map(|v| { let a = aplica(&m, std::array::from_fn(|i| v[i] as f64 * e[i])); std::array::from_fn(|i| (a[i] + o[i]) as f32) }).collect();
            t.extend(k.tri.iter().map(|x| Tri { p: x.map(|i| v[i as usize]), t: tipo }));
        }
    }
    Ok(t)
}
/// Cada prédio é um ponto da textura: à esquerda o lugar, no meio o giro e à direita o tamanho.
fn predios(l: &Loja, v: &[(String, V)], o: [f64; 3], t: &mut Vec<Tri>) -> Result<(), String> {
    let g = |k: &str| v.iter().find(|x| x.0 == k).map(|x| &x.1);
    let (Some(a), Some(b), Some(tex)) = (g("TransMin"), g("TransMax"), g("WorldPosTex")) else { return Ok(()) };
    let (a, b, cubo) = (a.vec3(), b.vec3(), g("CubeSize").map_or(1.0, |c| c.n()));
    let (w, h, d) = textura::numeros(&l.recurso(tex.s())?).ok_or("não consegui ler os prédios do mapa")?;
    let n = w / 3;
    for y in 0..h { for x in 0..n {
        let (p, q, s) = (d[y * w + x], d[y * w + n + x], d[y * w + n * 2 + x]);
        if s[..3].iter().all(|v| *v < 1e-5) || p[3] < 0.5 && p[..3].iter().all(|v| *v == 0.0) { continue; }
        let c: [f64; 3] = std::array::from_fn(|i| a[i] + p[i] as f64 * (b[i] - a[i]) + o[i]);
        let m = gira(q.map(|v| v as f64 * 2.0 - 1.0));
        let z = [0, 1, 2].map(|i| s[i] as f64 * cubo);
        let v: Vec<[f32; 3]> = (0..8).map(|k| { let r = aplica(&m, std::array::from_fn(|i| if k >> i & 1 == 1 { z[i] } else { -z[i] })); std::array::from_fn(|i| (r[i] + c[i]) as f32) }).collect();
        for f in [[0, 1, 3], [0, 3, 2], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 3, 7], [2, 7, 6], [0, 2, 6], [0, 6, 4], [1, 3, 7], [1, 7, 5]] { t.push(Tri { p: f.map(|i: usize| v[i]), t: Tipo::Predio }); }
    } }
    Ok(())
}
