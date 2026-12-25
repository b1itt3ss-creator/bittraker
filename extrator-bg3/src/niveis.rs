//! Tudo o que está colocado em cada nível, já em coordenadas do mundo (metros).
use crate::jogo::{objeto, Jogo, Obj};
use larian::Lsf;
use std::collections::HashSet;

/// (nível, ato). A ordem é a da campanha.
pub const NIVEIS: [(&str, &str); 10] = [("TUT_Avernus_C", "Prólogo"), ("WLD_Main_A", "Ato 1"), ("CRE_Main_A", "Ato 1"), ("SCL_Main_A", "Ato 2"), ("INT_Main_A", "Ato 2"), ("BGO_Main_A", "Ato 3"), ("CTY_Main_A", "Ato 3"), ("IRN_Main_A", "Ato 3"), ("END_Main", "Final"), ("EPI_Main_A", "Final")];

pub struct Nivel { pub itens: Vec<Obj>, pub gente: Vec<Obj>, pub gatilhos: Vec<Obj> }
#[derive(Clone, Copy)]
struct Lugar { p: [f32; 3], g: [f32; 4], e: f32 }

fn gira(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let [x, y, z, w] = q;
    let t = [2.0 * (y * v[2] - z * v[1]), 2.0 * (z * v[0] - x * v[2]), 2.0 * (x * v[1] - y * v[0])];
    [v[0] + w * t[0] + y * t[2] - z * t[1], v[1] + w * t[1] + z * t[0] - x * t[2], v[2] + w * t[2] + x * t[1] - y * t[0]]
}
fn vezes(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let ([ax, ay, az, aw], [bx, by, bz, bw]) = (a, b);
    [aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx, aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz]
}

pub fn ler(j: &Jogo, nivel: &str) -> Nivel {
    let mut n = Nivel { itens: vec![], gente: vec![], gatilhos: vec![] };
    let mut vistos = HashSet::new();
    let inicio = Lugar { p: [0.0; 3], g: [0.0, 0.0, 0.0, 1.0], e: 1.0 };
    let mut fila = vec![(nivel.to_string(), inicio, 0)];
    while let Some((nome, l, fundo)) = fila.pop() {
        for m in ["Shared", "Gustav", "GustavDev", "GustavX"] {
            for base in ["Levels", "Globals"] {
                // Os globais só valem para o nível principal e já vêm em coordenadas do mundo.
                if base == "Globals" && fundo > 0 { continue; }
                for (parte, v) in [("Items", &mut n.itens), ("Characters", &mut n.gente), ("Triggers", &mut n.gatilhos)] {
                    for mut o in objetos(j, &format!("Mods/{m}/{base}/{nome}/{parte}/_merged.lsf")) {
                        if !vistos.insert(o.id.clone()) { continue; }
                        let p = gira(l.g, o.pos.map(|x| x * l.e));
                        o.pos = [p[0] + l.p[0], p[1] + l.p[1], p[2] + l.p[2]]; o.giro = vezes(l.g, o.giro); o.escala *= l.e;
                        v.push(o);
                    }
                }
            }
            if fundo >= 4 { continue; }
            for o in objetos(j, &format!("Mods/{m}/Levels/{nome}/LevelTemplates/_merged.lsf")) {
                let Some(sub) = j.campo(&o, "SubLevelName") else { continue };
                let p = gira(l.g, o.pos.map(|x| x * l.e));
                fila.push((sub.to_string(), Lugar { p: [p[0] + l.p[0], p[1] + l.p[1], p[2] + l.p[2]], g: vezes(l.g, o.giro), e: l.e * o.escala }, fundo + 1));
            }
        }
    }
    n
}
fn objetos(j: &Jogo, arq: &str) -> Vec<Obj> {
    let Some(l) = j.arq(arq).and_then(|b| Lsf::ler(&b)) else { return vec![] };
    l.todos().filter(|x| x.nome() == "GameObjects").filter_map(|n| objeto(&n, "TemplateName")).collect()
}

/// O ponto está dentro da área do gatilho? Devolve também o tamanho da área, para escolher a menor.
pub fn dentro(t: &Obj, p: [f32; 3], folga: f32) -> Option<f32> {
    let d = [p[0] - t.pos[0], p[1] - t.pos[1], p[2] - t.pos[2]];
    let [x, y, z, w] = t.giro;
    let q = gira([-x, -y, -z, w], d);
    if let Some(m) = t.meia { return (0..3).all(|i| q[i].abs() <= m[i] * t.escala + if i == 1 { folga } else { 0.0 }).then_some(m[0] * m[2] * 4.0); }
    if t.contorno.len() < 3 || q[1] < -2.0 - folga || q[1] > t.altura + folga { return None; }
    let (mut dentro, mut area) = (false, 0.0);
    let c = &t.contorno;
    for i in 0..c.len() {
        let (a, b) = (c[i], c[(i + 1) % c.len()]);
        area += a[0] * b[1] - b[0] * a[1];
        if (a[1] > q[2]) != (b[1] > q[2]) && q[0] < (b[0] - a[0]) * (q[2] - a[1]) / (b[1] - a[1]) + a[0] { dentro = !dentro; }
    }
    dentro.then_some(area.abs() / 2.0)
}
