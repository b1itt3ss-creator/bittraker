//! O mapa interativo: o desenho, os gestos, o painel de categorias e o cartão do ponto escolhido.
use crate::entrada::{Entrada, Mudou};
use crate::frases::{self, mil};
use crate::imagens::{Imagens, Trato};
use crate::mundo::{Monte, Mundo, raio};
use crate::fichas::Aberta;
use crate::listas::Lista;
use crate::pecas::*;
use crate::perfil::{Desenho, MEU};
use crate::tema::{Tema, h, tema};
use gpui::{prelude::*, *};
use idioma::{tf, tr};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq)]
pub struct Cam { x: f32, y: f32, s: f32 }
struct Voo { de: Cam, para: Cam, t: Instant, dura: f32 }
/// O que o mapa pede à janela: algo para o núcleo, que vai como veio; mostrar o mapa; ou reportar um ponto.
pub enum Pede { Programa(Value), NoMapa, Relata(String), /** A qualidade do desenho do mapa. */ Nitidez }

pub struct Mapa {
    pub jogo: String, pub pasta: PathBuf, pub m: Mundo, /** Quantas vezes mais fino que o comum é o desenho. */ pub fino: f32, /** Em que ciclo o personagem está. */ pub jornada: i64, /** O desenho dele é compilado aqui, então dá para escolher a qualidade. */ pub desenhado: bool, pub seguir: bool, /** Há escolhas para guardar. */ pub mudou: bool,
    pub cam: Option<Cam>, voo: Option<Voo>, area: Bounds<Pixels>, pub sel: Vec<usize>, alvos: Vec<(f32, f32, f32, Vec<usize>)>, puxa: Option<(Point<Pixels>, f32)>, dica: Option<(Point<Pixels>, Vec<usize>)>,
    /** A ficha aberta por cima de tudo. */ pub aberta: Option<Aberta>, pub rola_ficha: ScrollHandle, /** Partes fechadas que a pessoa abriu na ficha. */ pub aberto: bool, /** As listas de itens e de missões. */ pub lista: Lista, destaque: Option<(String, Vec<(f32, f32, usize)>)>, sem_lado: bool, /** A lista de regiões ou a de folhas, aberta. */ menu: Option<Lugares>, solto: Solto<Lugares>, busca: Entity<Entrada>, foco: FocusHandle, /** O ponto da pessoa que está sendo escrito. */ edita: Option<Edita>, rola: ScrollHandle,
}
#[derive(Clone, Copy, PartialEq)]
enum Lugares { Regiao, Folha }
struct Edita { id: String, x: f32, y: f32, camada: usize, nome: Entity<Entrada>, texto: Entity<Entrada> }
impl EventEmitter<Pede> for Mapa {}

const PINO: &str = "M7.1 28.64A15 15 0 1 1 32.9 28.64Q26.75 36 20 43Q13.25 36 7.1 28.64Z";
fn svg40(dentro: &str) -> String { format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 46">{dentro}</svg>"#) }
/// Pinta uma forma de uma cor só. O nome identifica o desenho no cache da placa.
fn forma(w: &mut Window, cx: &App, nome: String, svg: impl FnOnce() -> String, b: Bounds<Pixels>, cor: Hsla, giro: Option<f32>) {
    let mut m = TransformationMatrix::unit();
    if let Some(g) = giro { let c = b.center().scale(w.scale_factor()); m = m.translate(c).rotate(radians(g)).translate(point(-c.x, -c.y)); }
    let _ = w.paint_svg(b, nome.into(), Some(svg().as_bytes()), m, cor, cx);
}
fn caixa(x: f32, y: f32, l: f32, a: f32) -> Bounds<Pixels> { Bounds::new(point(px(x), px(y)), size(px(l), px(a))) }
/// Texto centrado, com contorno escuro para se ler sobre o desenho.
fn escreve(w: &mut Window, cx: &mut App, t: &str, x: f32, y: f32, tam: f32, peso: FontWeight, cor: Hsla, contorno: Option<(Hsla, f32)>) {
    let mut fonte = w.text_style().font();
    fonte.weight = peso;
    let run = |c| [TextRun { len: t.len(), font: fonte.clone(), color: c, background_color: None, underline: None, strikethrough: None }];
    let l = w.text_system().shape_line(t.to_string().into(), px(tam), &run(cor), None);
    let (a, o) = (px(tam * 1.3), point(px(x) - l.width / 2., px(y - tam * 0.65)));
    if let Some((c, grosso)) = contorno {
        let s = w.text_system().shape_line(t.to_string().into(), px(tam), &run(c), None);
        for (dx, dy) in [(-1.3, 0.), (1.3, 0.), (0., -1.3), (0., 1.3), (-1., -1.), (1., 1.), (1., -1.), (-1., 1.)] { let _ = s.paint(o + point(px(dx * grosso), px(dy * grosso)), a, TextAlign::Left, None, w, cx); }
    }
    let _ = l.paint(o, a, TextAlign::Left, None, w, cx);
}
/// Você no mapa: uma gota virada para onde a câmera olha.
fn gota(m: f32) -> String {
    let (r, p, d) = (8. + m, 1.4 + m, 12.6f32);
    let b = (6.6f32 / d).acos();
    let (c, s) = (b.cos(), b.sin());
    format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-20 -20 40 40"><path d="M{} {}A{r} {r} 0 1 1 {} {}L{} {}A{p} {p} 0 0 1 {} {}Z"/></svg>"#, c * r, s * r, c * r, -s * r, d + c * p, -s * p, d + c * p, s * p)
}
const FACHO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-64 -64 128 128"><defs><radialGradient id="g" gradientUnits="userSpaceOnUse" cx="0" cy="0" r="64"><stop offset=".1" stop-color="#fff" stop-opacity=".7"/><stop offset="1" stop-color="#fff" stop-opacity="0"/></radialGradient></defs><path d="M0 0L55 -32.700A64 64 0 0 1 55 32.700Z" fill="url(#g)"/></svg>"##;

/// O que desenhar para um item, uma categoria ou um ponto.
pub enum Figura { Arquivo(PathBuf), Traco(String) }
pub fn fig_item(m: &Mundo, pasta: &std::path::Path, k: usize) -> Figura {
    let i = &m.itens[k];
    match (&i.i, m.perfil.simbolo.get(&m.perfil.cats[i.g].id)) { (None, Some(s)) => Figura::Traco(s.clone()), (n, _) => Figura::Arquivo(pasta.join(format!("icones/item/{}.png", n.as_deref().unwrap_or("0")))) }
}
fn fig_de(pasta: &std::path::Path, d: &Desenho) -> Figura { match d { Desenho::Icone(n) => Figura::Arquivo(pasta.join(format!("icones/local/{n}.png"))), Desenho::Traco(t) => Figura::Traco(t.clone()) } }
pub fn fig_cat(m: &Mundo, pasta: &std::path::Path, g: usize) -> Figura { match (&m.perfil.cats[g].des, m.amostra[g]) { (Some(d), _) => fig_de(pasta, d), (None, Some(i)) => fig_item(m, pasta, i), _ => Figura::Traco(String::new()) } }
impl Mapa {
    pub fn novo(jogo: &str, pasta: PathBuf, m: Mundo, cx: &mut Context<Self>) -> Self {
        let busca = cx.new(|cx| Entrada::nova(tr("Buscar categoria, item ou lugar"), Some(LUPA), 60, cx));
        cx.subscribe(&busca, |_: &mut Self, _, _: &Mudou, cx| cx.notify()).detach();
        Mapa { jogo: jogo.into(), pasta, m, fino: 1., jornada: 0, desenhado: false, seguir: false, mudou: false, cam: None, voo: None, area: Bounds::default(), sel: vec![], alvos: vec![], puxa: None, dica: None, aberta: None, rola_ficha: ScrollHandle::new(), aberto: false, lista: Lista::nova(cx), destaque: None, sem_lado: false, menu: None, solto: Solto::default(), busca, foco: cx.focus_handle(), edita: None, rola: ScrollHandle::new() }
    }
    pub fn escolhas(&self) -> Value { let mut v = self.m.escolhas(); v["lado"] = self.sem_lado.into(); if let Some(c) = self.cam { v["cam"] = json!({ "x": c.x, "y": c.y, "s": c.s }); } v }
    pub fn lembra(&mut self, v: &Value) {
        self.m.lembra(v);
        self.sem_lado = v["lado"] == true;
        let c = &v["cam"];
        self.cam = (|| Some(Cam { x: c["x"].as_f64()? as f32, y: c["y"].as_f64()? as f32, s: c["s"].as_f64()? as f32 }))();
    }
    // ---- câmera
    fn lados(&self) -> (f32, f32) { (self.area.size.width.as_f32(), self.area.size.height.as_f32()) }
    /// Tamanho do desenho da folha à vista.
    fn folha(&self) -> (f32, f32, f32, f32) { let c = &self.m.perfil.cam[self.m.camada]; let b = c.b; (b[0] * 256., b[1] * 256., if self.m.perfil.adapta { c.w - 6. } else { (b[2] + 1. - b[0]) * 256. }, if self.m.perfil.adapta { c.h - 6. } else { (b[3] + 1. - b[1]) * 256. }) }
    /// Vai a uma folha: o andar volta ao de costume dela.
    fn troca_folha(&mut self, k: usize) { if self.m.camada != k { self.m.camada = k; self.m.andar = self.m.perfil.andar_padrao; } self.m.muda(); }
    fn minimo(&self) -> f32 { let (b, (l, a)) = (self.m.perfil.cam[self.m.camada].b, self.lados()); (l / (b[2] + 1. - b[0])).min(a / (b[3] + 1. - b[1])) / 256. }
    fn maximo(&self) -> f32 { (1.6 * self.fino).max(3.2) }
    fn prende(&self, c: Cam) -> Cam { let b = self.m.perfil.cam[self.m.camada].b; Cam { s: c.s.min(self.maximo()).max(self.minimo().min(self.maximo())), x: c.x.clamp(b[0] * 256., (b[2] + 1.) * 256.), y: c.y.clamp(b[1] * 256., (b[3] + 1.) * 256.) } }
    fn inicio(&mut self) {
        if let Some(e) = self.m.eu.as_ref().filter(|e| e.camada < self.m.perfil.cam.len()) { self.m.camada = e.camada; }
        self.m.andar = self.m.eu.as_ref().and_then(|e| e.andar).or(self.m.perfil.andar_padrao);
        self.m.muda();
        let (b, s) = (self.m.perfil.cam[self.m.camada].b, self.minimo());
        self.cam = Some(match &self.m.eu { Some(e) => Cam { x: e.x, y: e.y, s: s.max(0.45) }, None => Cam { x: (b[0] + b[2] + 1.) * 128., y: (b[1] + b[3] + 1.) * 128., s } });
    }
    fn voar(&mut self, x: f32, y: f32, s: f32, dura: f32) { let para = self.prende(Cam { x, y, s }); let de = self.cam.unwrap_or(para); self.cam = Some(de); self.voo = Some(Voo { de, para, t: Instant::now(), dura }); self.mudou = true; }
    fn na_tela(&self, x: f32, y: f32) -> (f32, f32) { let (c, (l, a)) = (self.cam.unwrap(), self.lados()); ((x - c.x) * c.s + l / 2., (y - c.y) * c.s + a / 2.) }
    fn no_mapa(&self, x: f32, y: f32) -> (f32, f32) { let (c, (l, a)) = (self.cam.unwrap(), self.lados()); ((x - l / 2.) / c.s + c.x, (y - a / 2.) / c.s + c.y) }
    /// Aproxima mantendo o que está debaixo do ponteiro.
    fn zoom(&mut self, k: f32, x: f32, y: f32, suave: bool) {
        let Some(c) = self.cam else { return };
        let (l, a) = self.lados();
        let (mx, my) = self.no_mapa(x, y);
        let s = (self.voo.as_ref().map_or(c.s, |v| v.para.s) * k).min(self.maximo()).max(self.minimo());
        let (nx, ny) = (mx - (x - l / 2.) / s, my - (y - a / 2.) / s);
        if suave { self.voar(nx, ny, s, 0.14) } else { self.cam = Some(self.prende(Cam { x: nx, y: ny, s })); self.voo = None; self.mudou = true; }
    }
    pub fn focar(&mut self, k: usize, cx: &mut Context<Self>) {
        let Some(p) = self.m.marcas[k].p else { return };
        self.sel = vec![k]; self.edita = None; self.seguir = false; self.aberta = None;
        self.m.camada = p.camada;
        if self.m.perfil.adapta { self.m.andar = p.andar; }
        self.m.muda();
        cx.emit(Pede::NoMapa);
        self.voar(p.x, p.y, self.cam.map_or(0., |c| c.s).max(1.1), 0.65);
        cx.notify();
    }
    /// Mostra um lugar que não é um ponto do mapa, ou todos os de um item.
    pub fn realca(&mut self, nome: String, l: Vec<(f32, f32, usize)>, cx: &mut Context<Self>) {
        let Some(&(x, y, c)) = l.first() else { return };
        self.sel.clear(); self.seguir = false; self.aberta = None;
        if l.len() == 1 || !l.iter().any(|p| p.2 == self.m.camada) { self.troca_folha(c); }
        let ps: Vec<(f32, f32)> = l.iter().filter(|p| p.2 == self.m.camada).map(|p| (p.0, p.1)).collect();
        self.destaque = Some((nome, l));
        if ps.len() > 1 { self.enquadra(&ps, 300., 1.2) } else { self.voar(x, y, self.cam.map_or(0., |c| c.s).max(1.1), 0.65) }
        cx.emit(Pede::NoMapa);
        cx.notify();
    }
    /// Aproxima até caberem todos.
    fn enquadra(&mut self, l: &[(f32, f32)], folga: f32, teto: f32) {
        let Some(&(x, y)) = l.first() else { return };
        let (ax, ay, bx, by) = l.iter().fold((x, y, x, y), |a, p| (a.0.min(p.0), a.1.min(p.1), a.2.max(p.0), a.3.max(p.1)));
        let (larg, alt) = self.lados();
        self.voar((ax + bx) / 2., (ay + by) / 2., teto.min(larg / (bx - ax + folga)).min(alt / (by - ay + folga)), 0.65);
    }
    pub fn usa_onde(&mut self, o: &Value, vivo: bool, cx: &mut Context<Self>) {
        let Some(e) = self.m.onde(o, vivo) else { return };
        if self.m.eu.as_ref() == Some(&e) { return }
        if self.seguir && vivo && e.camada < self.m.perfil.cam.len() {
            if self.m.camada != e.camada { self.troca_folha(e.camada); }
            // Mudou de andar: o mapa acompanha.
            if self.m.perfil.inteiro && self.m.andar != e.andar && self.m.eu.as_ref().map(|x| x.andar) != Some(e.andar) { self.m.andar = e.andar; self.m.muda(); }
            self.voar(e.x, e.y, self.cam.map_or(0., |c| c.s).max(0.9), 0.24);
        }
        self.m.eu = Some(e);
        cx.notify();
    }
    // ---- figuras
    pub fn fig_item(&self, k: usize) -> Figura { fig_item(&self.m, &self.pasta, k) }
    pub fn fig_cat(&self, g: usize) -> Figura { fig_cat(&self.m, &self.pasta, g) }
    pub fn fig_ponto(&self, k: usize) -> Figura {
        if let Some(i) = self.m.item_do_pino(k) { return self.fig_item(i); }
        let m = &self.m.marcas[k];
        match m.ic { Some(i) if m.t == "local" => Figura::Arquivo(self.pasta.join(format!("icones/local/{i}.png"))), _ => self.fig_cat(m.g[0]) }
    }
    /// A figura como elemento, num quadrado.
    pub fn figura(f: &Figura, lado: f32, apagada: bool, t: &Tema, cx: &mut App) -> Div {
        let d = div().flex().flex_none().items_center().justify_center().size(px(lado));
        match f {
            Figura::Arquivo(p) => d.children(Imagens::pega(cx, p, 96, Trato::Normal).map(|i| img(i).size_full().object_fit(ObjectFit::Contain).grayscale(apagada))),
            Figura::Traco(p) => d.child(svg().data(traco(p, 2., 2.).as_bytes()).size_full().text_color(if apagada { t.apagado } else { t.texto })),
        }
    }
    // ---- desenho
    fn desenha(&mut self, b: Bounds<Pixels>, w: &mut Window, cx: &mut Context<Self>) {
        let t = tema(cx);
        self.area = b;
        let (larg, alt) = self.lados();
        if larg < 2. || alt < 2. { return }
        if self.cam.is_none() { self.inicio(); }
        if let Some(v) = &self.voo {
            let k = (v.t.elapsed().as_secs_f32() / v.dura).min(1.);
            let e = 1. - (1. - k).powi(3);
            self.cam = Some(Cam { s: v.de.s * (v.para.s / v.de.s).powf(e), x: v.de.x + (v.para.x - v.de.x) * e, y: v.de.y + (v.para.y - v.de.y) * e });
            if k >= 1. { self.voo = None } else { w.request_animation_frame(); }
        }
        let c = self.prende(self.cam.unwrap());
        self.cam = Some(c);
        let (ox, oy, s, dpr) = (b.origin.x.as_f32(), b.origin.y.as_f32(), c.s, w.scale_factor());
        let papel = match self.m.perfil.papel { Some(p) => p.into(), None if t.claro => h(0xd9dce3ff), None => t.fundo };
        w.paint_quad(fill(b, papel));
        self.azulejos(ox, oy, dpr, papel, w, cx);
        if let Some((_, l)) = &self.destaque { for &(x, y, c) in l { if c == self.m.camada { let (x, y) = self.na_tela(x, y); let r = (4. + s * 2.).min(8.); if x > -20. && y > -20. && x < larg + 20. && y < alt + 20. { w.paint_quad(quad(caixa(ox + x - r, oy + y - r, r * 2., r * 2.), px(r), t.cor, px(1.5), h(0x000000cc), BorderStyle::Solid)); } } } }
        self.alvos.clear();
        let mut nomes = vec![];
        for g in self.m.montes(s, &self.sel) {
            let (x, y) = self.na_tela(g.x, g.y);
            if x < -40. || y < -40. || x > larg + 40. || y > alt + 40. { continue }
            if g.ms.len() > 1 { self.monte(&g, x, y, ox, oy, &t, w, cx) } else { self.pino(g.ms[0], x, y, ox, oy, &mut nomes, &t, w, cx) }
        }
        // Os nomes vão depois de todos os pinos, para nenhum ficar por cima.
        for (n, x, y) in nomes { escreve(w, cx, &self.m.marcas[n].n, ox + x, oy + y + 9., 13., FontWeight::SEMIBOLD, h(0xffffffff), Some((h(0x000000b0), 1.))); }
        if s < 0.55 && self.m.regiao.is_empty() {
            let mut usados: Vec<(f32, f32, f32)> = vec![];
            for r in &self.m.rotulos {
                if r.camada != self.m.camada { continue }
                let ((x, y), l) = (self.na_tela(r.x, r.y), r.n.chars().count() as f32 * 5. + 14.);
                if x < -90. || y < -20. || x > larg + 90. || y > alt + 20. || usados.iter().any(|u| (u.0 - x).abs() < u.2 + l && (u.1 - y).abs() < 24.) { continue }
                usados.push((x, y, l));
                // As letras do nome de um lugar são espaçadas, com um fio de espaço entre elas.
                let n: String = r.n.chars().flat_map(|c| [c, '\u{200a}']).collect();
                escreve(w, cx, n.trim_end(), ox + x, oy + y, if s < 0.2 { 14. } else { 17. }, FontWeight::BOLD, h(0xf6ecd2ff), Some((h(0x0b0c10b3), 1.7)));
            }
        }
        if let Some(e) = self.m.eu.as_ref().filter(|e| e.camada == self.m.camada) {
            let (x, y) = self.na_tela(e.x, e.y);
            let (x, y) = (ox + x, oy + y);
            if e.vivo {
                let g = Some(e.ang + std::f32::consts::FRAC_PI_2);
                forma(w, cx, "facho".into(), || FACHO.into(), caixa(x - 64., y - 64., 128., 128.), h(0x5caeffff), g);
                forma(w, cx, "gota-fora".into(), || gota(2.6), caixa(x - 20., y - 20., 40., 40.), h(0xffffffff), g);
                forma(w, cx, "gota".into(), || gota(0.), caixa(x - 20., y - 20., 40., 40.), h(0x2f86f7ff), g);
            } else { w.paint_quad(quad(caixa(x - 10.5, y - 10.5, 21., 21.), px(10.5), h(0x2f86f7ff), px(2.6), h(0xffffffff), BorderStyle::Solid)); }
        }
    }
    fn azulejos(&mut self, ox: f32, oy: f32, dpr: f32, fundo: Hsla, w: &mut Window, cx: &mut Context<Self>) {
        let (c, fi, (larg, alt)) = (self.cam.unwrap(), self.fino, self.lados());
        let camada = &self.m.perfil.cam[self.m.camada];
        let (b, id, inteiro, andar) = (camada.b, camada.pasta.clone(), self.m.perfil.inteiro, self.m.andar);
        let (fx, fy, fl, fa) = self.folha();
        let zf = 5 + fi.log2().ceil() as i32;
        let z0 = ((fi / (c.s * dpr)).log2() + 0.35).floor().clamp(0., zf as f32) as i32;
        let (ax, ay) = self.na_tela(fx, fy);
        let papel = caixa(ox + ax, oy + ay, fl * c.s, fa * c.s);
        let (x0, y0) = self.no_mapa(0., 0.);
        let (x1, y1) = self.no_mapa(larg, alt);
        // Do grosso ao fino: enquanto o fino não chega, aparece o borrão do grosso.
        let mut niveis = vec![zf, (z0 + 2).min(zf), z0];
        niveis.dedup();
        w.with_content_mask(Some(ContentMask { bounds: papel }), |w| for z in niveis {
            let n = (z as f32).exp2();
            let lado = 256. * n / fi;
            let lim = |i: usize| ((if i < 2 { b[i] * fi } else { (b[i] + 1.) * fi - 1. }) / n).floor() as i32;
            for x in lim(0).max((x0 / lado).floor() as i32)..=lim(2).min((x1 / lado).floor() as i32) { for y in lim(1).max((y0 / lado).floor() as i32)..=lim(3).min((y1 / lado).floor() as i32) {
                let (px0, py0) = self.na_tela(x as f32 * lado, y as f32 * lado);
                // Em pixels inteiros da tela, senão aparece uma linha entre um azulejo e outro.
                let (px1, py1) = self.na_tela((x + 1) as f32 * lado, (y + 1) as f32 * lado);
                let r = |v: f32| (v * dpr).round() / dpr;
                let (ax, ay) = (r(ox + px0), r(oy + py0));
                let q = caixa(ax, ay, r(ox + px1) - ax, r(oy + py1) - ay);
                // O térreo e, por cima, o andar escolhido. Nos jogos em que cada andar é um desenho inteiro, só ele.
                let terreo = !inteiro || andar.unwrap_or(0) == 0 && self.m.tem_andar(z, x, y, 0);
                let acima = andar.filter(|&a| (!inteiro || a != 0) && self.m.tem_andar(z, x, y, a));
                // Sem desenho neste lugar: o borrão do nível grosso não pode aparecer.
                if !terreo && acima.is_none() { w.paint_quad(fill(q, fundo)); continue }
                for pasta in [terreo.then(|| id.clone()), acima.map(|a| format!("{id}a{a}"))].into_iter().flatten() {
                    let Some(i) = Imagens::pega(cx, &self.pasta.join(format!("mapa/{pasta}/{z}/{x}_{y}.jpg")), 0, Trato::Azulejo) else { continue };
                    let (bx, by) = (q.size.width / (i.size(0).width.0 - 2) as f32, q.size.height / (i.size(0).height.0 - 2) as f32);
                    let maior = Bounds { origin: q.origin - point(bx, by), size: size(q.size.width + bx * 2., q.size.height + by * 2.) };
                    w.with_content_mask(Some(ContentMask { bounds: q }), |w| { let _ = w.paint_image(maior, maior, Corners::default(), i, 0, false); });
                }
            } }
        });
    }
    fn monte(&mut self, g: &Monte, x: f32, y: f32, ox: f32, oy: f32, t: &Tema, w: &mut Window, cx: &mut App) {
        let (r, on) = (raio(g.ms.len()), g.ms.iter().any(|k| self.sel.contains(k)));
        let (n, f) = g.ms.iter().filter(|&&k| self.m.conta(k)).fold((0, 0), |(n, f), &k| (n + 1, f + self.m.feita(k) as usize));
        w.paint_quad(quad(caixa(ox + x - r - 1.5, oy + y - r - 1.5, r * 2. + 3., r * 2. + 3.), px(r + 1.5), if on { t.cor } else { h(0x12141ae8) }, px(3.), h(0xffffff40), BorderStyle::Solid));
        // Quanto já foi feito, em 24 pedaços: poucos desenhos diferentes para a placa guardar.
        let p = if f == 0 { 0 } else { (f * 24 / n).max(1) };
        if p > 0 {
            let l = r + 1.5;
            forma(w, cx, format!("arco{p}"), || { let a = p.min(23) as f32 / 24. * std::f32::consts::TAU; format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-20 -20 40 40" fill="none" stroke="black" stroke-width="2.4"><path d="M0 -18.8A18.8 18.8 0 {} 1 {} {}{}"/></svg>"#, (a > std::f32::consts::PI) as u8, a.sin() * 18.8, -a.cos() * 18.8, if p == 24 { "A18.8 18.8 0 0 1 0 -18.8" } else { "" }) }, caixa(ox + x - l, oy + y - l, l * 2., l * 2.), t.cor, None);
        }
        let q = if g.ms.len() > 999 { tr("1 mil+").to_string() } else { g.ms.len().to_string() };
        escreve(w, cx, &q, ox + x, oy + y, if r > 18. { 14. } else { 12.5 }, FontWeight::SEMIBOLD, if on { t.escuro } else { h(0xffffffff) }, None);
        self.alvos.push((x, y, r + 2., g.ms.clone()));
    }
    fn pino(&mut self, n: usize, x: f32, y: f32, ox: f32, oy: f32, nomes: &mut Vec<(usize, f32, f32)>, t: &Tema, w: &mut Window, cx: &mut App) {
        let (on, f, s) = (self.sel.contains(&n), self.m.feita(n), self.cam.unwrap().s);
        let k = if on { 1.2 } else { 1. } * if self.m.agrupa { 1. } else { (0.5 + s * 0.7).clamp(0.5, 1.) };
        // Em passos, para a placa não guardar um desenho novo a cada quadro do zoom.
        let k = (k * 16.).round() / 16.;
        let (forca, cor) = (if f && !on { 0.55 } else { 1. }, self.m.perfil.cats[self.m.tipo(n)].cor);
        let q = caixa(ox + x - 20. * k, oy + y - 43. * k, 40. * k, 46. * k);
        let cy = y - 22. * k;
        forma(w, cx, "pino".into(), || svg40(&format!(r#"<path d="{PINO}" stroke="black" stroke-width="3.6"/>"#)), q, h(0x00000099).opacity(0.6 * forca), None);
        forma(w, cx, "pino-dentro".into(), || svg40(&format!(r#"<path d="{PINO}"/>"#)), q, h(0x1a1d25ff).opacity(forca), None);
        forma(w, cx, format!("pino-borda{on}"), || svg40(&format!(r#"<path d="{PINO}" fill="none" stroke="black" stroke-width="{}"/>"#, if on { 2.8 } else { 2. })), q, if on { h(0xffffffff) } else { Hsla::from(cor).opacity(forca) }, None);
        match self.fig_ponto(n) {
            Figura::Arquivo(p) => if let Some(i) = Imagens::pega(cx, &p, 96, if f && !on { Trato::Apagada } else { Trato::Normal }) {
                let (z, l) = (i.size(0), 25. * k);
                let e = l / z.width.0.max(z.height.0) as f32;
                let (a, b) = (z.width.0 as f32 * e, z.height.0 as f32 * e);
                let q = caixa(ox + x - a / 2., oy + cy - b / 2., a, b);
                let _ = w.paint_image(q, q, Corners::default(), i, 0, false);
            },
            Figura::Traco(d) => { let l = 23. * k; let nome = format!("t{d}"); forma(w, cx, nome, || traco(&d, 2., 2.), caixa(ox + x - l / 2., oy + cy - l / 2., l, l), h(0xffffffff).opacity(forca), None) }
        }
        if f {
            let (a, b, r) = (ox + x + 11.25 * k, oy + cy - 11.25 * k, 6.5 * k);
            w.paint_quad(fill(caixa(a - r, b - r, r * 2., r * 2.), t.cor).corner_radii(px(r)));
            forma(w, cx, "visto".into(), || traco(VISTO, 0., 4.), caixa(a - r * 0.75, b - r * 0.75, r * 1.5, r * 1.5), t.escuro, None);
        }
        let m = &self.m.marcas[n];
        if m.t == "local" && s > 0.6 || s > 1.2 && (m.t == self.m.perfil.viagem || m.t == "chefe" || m.t == "companheiro") || m.t == MEU && s > 0.3 { nomes.push((n, x, y)); }
        self.alvos.push((x, cy, 15. * k + 3., vec![n]));
    }
    fn alvo(&self, x: f32, y: f32) -> Option<&Vec<usize>> { self.alvos.iter().map(|a| ((a.0 - x).hypot(a.1 - y), a)).filter(|(d, a)| *d <= a.2).min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, a)| &a.3) }
    // ---- gestos
    fn local(&self, p: Point<Pixels>) -> (f32, f32) { ((p.x - self.area.left()).as_f32(), (p.y - self.area.top()).as_f32()) }
    fn aperta(&mut self, e: &MouseDownEvent, w: &mut Window, cx: &mut Context<Self>) { w.focus(&self.foco, cx); self.puxa = Some((e.position, 0.)); self.voo = None; self.dica = None; self.menu = None; cx.notify(); }
    fn anda(&mut self, e: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(c) = self.cam else { return };
        if let Some((de, foi)) = self.puxa.filter(|_| e.pressed_button == Some(MouseButton::Left)) {
            let d = e.position - de;
            let foi = foi + d.x.as_f32().abs() + d.y.as_f32().abs();
            self.puxa = Some((e.position, foi));
            self.cam = Some(self.prende(Cam { x: c.x - d.x.as_f32() / c.s, y: c.y - d.y.as_f32() / c.s, s: c.s }));
            if foi > 4. { self.seguir = false; }
            self.mudou = true;
            return cx.notify();
        }
        self.puxa = None;
        let (x, y) = self.local(e.position);
        let a = self.alvo(x, y).cloned();
        if a.as_ref() != self.dica.as_ref().map(|d| &d.1) { self.dica = a.map(|a| (point(px(x), px(y)), a)); cx.notify(); }
    }
    fn solta(&mut self, e: &MouseUpEvent, cx: &mut Context<Self>) {
        let Some((_, foi)) = self.puxa.take() else { return };
        if foi > 4. { return }
        let (x, y) = self.local(e.position);
        cx.notify();
        self.edita = None;
        let Some(g) = self.alvo(x, y).cloned() else { self.sel.clear(); self.m.muda(); return };
        let s = self.cam.unwrap().s;
        if g.len() > 1 && s < self.maximo() * 0.95 {
            let ps: Vec<_> = g.iter().filter_map(|&k| self.m.marcas[k].p).collect();
            let lim = |f: fn(f32, f32) -> f32, i: f32| ps.iter().fold((i, i), |a, p| (f(a.0, p.x), f(a.1, p.y)));
            let ((ax, ay), (bx, by), (l, a)) = (lim(f32::min, f32::MAX), lim(f32::max, f32::MIN), self.lados());
            if (bx - ax).max(by - ay) > 8. { let z = (l / (bx - ax + 20.)).min(a / (by - ay + 20.)) * 0.6; return self.voar((ax + bx) / 2., (ay + by) / 2., (s * 1.9).max(z), 0.65); }
        }
        self.sel = g;
    }
    fn tecla(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) {
        let Some(c) = self.cam else { return };
        let ((l, a), q) = (self.lados(), 90. / c.s);
        match e.keystroke.key.as_str() {
            "left" => self.voar(c.x - q, c.y, c.s, 0.24), "right" => self.voar(c.x + q, c.y, c.s, 0.24), "up" => self.voar(c.x, c.y - q, c.s, 0.24), "down" => self.voar(c.x, c.y + q, c.s, 0.24),
            "+" | "=" => self.zoom(1.6, l / 2., a / 2., true), "-" => self.zoom(1. / 1.6, l / 2., a / 2., true),
            "escape" if self.aberta.is_some() => self.aberta = None,
            "escape" if !self.sel.is_empty() || self.destaque.is_some() || self.edita.is_some() => { self.sel.clear(); self.destaque = None; self.edita = None; }
            _ => return,
        }
        cx.stop_propagation(); cx.notify();
    }
    fn edita(&mut self, id: &str, n: &str, d: &str, (x, y, camada): (f32, f32, usize), w: &mut Window, cx: &mut Context<Self>) {
        let campo = |dica: &'static str, t: &str, max, cx: &mut Context<Self>| { let t = t.to_string(); cx.new(|cx| { let mut e = Entrada::nova(tr(dica), None, max, cx); e.poe(&t, cx); e }) };
        let (nome, texto) = (campo("Nome", n, 60, cx), campo("Anotação (opcional)", d, 500, cx));
        for c in [&nome, &texto] { cx.subscribe(c, |s: &mut Self, _, e: &Mudou, cx| if matches!(e, Mudou::Enter) { s.salva_meu(false, cx) }).detach(); }
        let foco = nome.focus_handle(cx);
        w.focus(&foco, cx);
        self.sel.clear();
        self.edita = Some(Edita { id: id.into(), x: x.round(), y: y.round(), camada, nome, texto });
        cx.notify();
    }
    fn salva_meu(&mut self, apaga: bool, cx: &mut Context<Self>) {
        let Some(e) = self.edita.take() else { return };
        let mut l = self.m.notas().as_array().cloned().unwrap_or_default();
        l.retain(|n| n["id"] != e.id.as_str());
        if !apaga {
            let agora = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
            let nome = e.nome.read(cx).texto.trim().to_string();
            l.push(json!({ "id": if e.id.is_empty() { format!("meu{agora}") } else { e.id }, "n": if nome.is_empty() { tr("Ponto seu").to_string() } else { nome }, "d": e.texto.read(cx).texto.trim(), "p": [e.x, e.y, e.camada] }));
        }
        let l = Value::from(l);
        self.m.usa_notas(&l);
        cx.emit(Pede::Programa(json!({ "c": "notas", "jogo": self.jogo, "notas": l })));
        cx.notify();
    }
    pub fn tira_destaque(&mut self) { self.destaque = None; }
    fn mexe(&mut self, cx: &mut Context<Self>) { self.m.muda(); self.mudou = true; cx.notify(); }

    // ---- painel de categorias
    fn linha_cat(&mut self, g: usize, por: String, t: &Tema, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (on, c) = (self.m.ligados.contains(&g), self.m.contas().cats[g]);
        let f = self.fig_cat(g);
        let quantos = if self.m.perfil.so_conta(g) || c.0 == 0 && !self.m.perfil.mede(g) { mil(c.1) } else { format!("{}/{}", mil(c.0), mil(c.1)) };
        let (s2, texto, grupo) = (t.s2, t.texto, SharedString::from(format!("cat{g}")));
        div().group(grupo.clone()).flex().items_center().rounded(px(8.)).hover(move |x| x.bg(s2))
            .child(div().id(("cat", g)).flex().flex_1().min_w_0().items_center().gap(px(10.)).px(px(6.)).py(px(3.)).cursor_pointer().text_color(if on { t.texto } else { t.apagado }).on_click(cx.listener(move |s, _, _, cx| { if !s.m.ligados.remove(&g) { s.m.ligados.insert(g); } s.mexe(cx) }))
                .child(Self::figura(&f, 28., !on, t, cx)).child(div().flex_1().min_w_0().child(div().line_height(relative(1.25)).child(tr(&self.m.perfil.cats[g].n).to_string())).when(!por.is_empty(), |d| d.child(div().truncate().text_size(px(12.5)).text_color(t.suave).child(por)))).child(div().text_size(px(13.)).text_color(if on { t.suave } else { t.apagado }).child(quantos)))
            .child(div().id(("so", g)).px_2().text_size(px(13.)).text_color(t.suave).cursor_pointer().invisible().group_hover(grupo, |x| x.visible()).hover(move |x| x.text_color(texto)).child(tr("só")).on_click(cx.listener(move |s, _, _, cx| { let so = s.m.ligados.len() == 1 && s.m.ligados.contains(&g); s.m.ligados = if so { (0..s.m.perfil.cats.len()).filter(|&k| !s.m.perfil.cats[k].off).collect() } else { [g].into() }; s.mexe(cx) })))
    }
    pub fn linha_res(id: (&'static str, usize), f: &Figura, n: String, d: String, pego: bool, t: &Tema, cx: &mut App) -> Stateful<Div> {
        let s3 = t.s3;
        div().id(id).flex().items_center().gap(px(10.)).p(px(6.)).rounded(px(10.)).cursor_pointer().hover(move |x| x.bg(s3)).child(Self::figura(f, 36., pego, t, cx))
            .child(div().flex_1().min_w_0().child(div().font_weight(FontWeight::SEMIBOLD).line_height(relative(1.3)).text_color(if pego { t.suave } else { t.texto }).child(n)).when(!d.is_empty(), |x| x.child(div().text_size(px(13.)).text_color(t.suave).child(d))))
    }
    fn painel(&mut self, t: &Tema, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let q = self.busca.read(cx).texto.trim().to_string();
        let mut l = div().id("achados").flex().flex_col().flex_1().min_h_0().overflow_y_scroll().track_scroll(&self.rola).gap_3().pr_3().pb_5();
        if q.is_empty() {
            let perto = self.m.perto();
            if !perto.is_empty() {
                let escala = self.m.perfil.cam[self.m.camada].escala;
                let mut d = div().flex().flex_col().p_2().rounded(px(12.)).bg(t.s2).child(div().px(px(6.)).pb_1().text_size(px(14.)).font_weight(FontWeight::BOLD).child(tr("Mais perto de você")));
                for (k, x, y) in perto { let f = self.fig_ponto(k); d = d.child(Self::linha_res(("perto", k), &f, self.m.marcas[k].n.clone(), format!("{} m, {}", mil((x.hypot(y) / escala).round() as usize), frases::rumo(x, y)), false, t, cx).py(px(3.)).on_click(cx.listener(move |s, _, _, cx| s.focar(k, cx)))); }
                l = l.child(d);
            }
            let (f, total) = { let c = self.m.contas(); (c.feitos, c.total) };
            let onde = if self.m.regiao.is_empty() { format!("{} {}", tr("itens pegos"), self.m.perfil.txt("total")) } else { tf!("itens pegos em {}", self.m.regiao) };
            let onde = if self.jornada > 0 { format!("{onde}{}{}", tr(", no NG+"), self.jornada) } else { onde };
            l = l.child(div().child(div().text_size(px(20.)).font_weight(FontWeight::BOLD).child(tf!("{} de {}", mil(f), mil(total)))).child(div().text_size(px(13.5)).text_color(t.suave).mb_2().child(onde)).child(barra(f as f32 / total.max(1) as f32, t)))
                .children(self.escolhe_regiao(t, cx))
                .child(chave("faltam", tr("Só o que falta"), self.m.faltam, t).on_click(cx.listener(|s, _, _, cx| { s.m.faltam ^= true; s.mexe(cx) })))
                .child(chave("nao-tenho", self.m.perfil.txt_ou("esconde", "Esconder o que já tenho na mochila").to_string(), self.m.nao_tenho, t).on_click(cx.listener(|s, _, _, cx| { s.m.nao_tenho ^= true; s.mexe(cx) })))
                .child(chave("agrupa", tr("Juntar pontos próximos"), self.m.agrupa, t).on_click(cx.listener(|s, _, _, cx| { s.m.agrupa ^= true; s.mexe(cx) })))
                .child(div().flex().gap_2().child(botao("tudo", tr("Mostrar tudo"), false, t).flex_1().on_click(cx.listener(|s, _, _, cx| { s.m.ligados = (0..s.m.perfil.cats.len()).collect(); s.mexe(cx) }))).child(botao("nada", tr("Esconder tudo"), false, t).flex_1().on_click(cx.listener(|s, _, _, cx| { s.m.ligados.clear(); s.mexe(cx) }))));
            for k in 0..self.m.perfil.grupos.len() {
                let (n, tinta, tem) = { let g = &self.m.perfil.grupos[k]; (g.n.clone(), g.tinta, g.tem.clone()) };
                let gs: Vec<usize> = { let c = self.m.contas(); tem.filter(|&g| c.cats[g].1 > 0).collect() };
                if gs.is_empty() { continue }
                let (aberto, todos) = (!self.m.fechados.contains(&n), gs.iter().all(|g| self.m.ligados.contains(g)));
                let (nome, liga, texto) = (n.clone(), gs.clone(), t.texto);
                let topo = div().flex().items_center().border_b_2().border_color(tinta).pb(px(6.)).pt_2()
                    .child(div().id(("grupo", k)).flex().flex_1().items_center().gap_2().cursor_pointer().font_weight(FontWeight::BOLD).child(ic(if aberto { CIMA } else { BAIXO }, 16., t.suave)).child(tr(&n).to_string()).on_click(cx.listener(move |s, _, _, cx| { if !s.m.fechados.remove(&nome) { s.m.fechados.insert(nome.clone()); } s.mudou = true; cx.notify() })))
                    .child(div().id(("todos", k)).text_size(px(13.5)).text_color(t.suave).cursor_pointer().hover(move |x| x.text_color(texto)).child(tr(if todos { "Nenhum" } else { "Todos" })).on_click(cx.listener(move |s, _, _, cx| { for g in &liga { if todos { s.m.ligados.remove(g); } else { s.m.ligados.insert(*g); } } s.mexe(cx) })));
                let mut d = div().flex().flex_col().child(topo);
                if aberto { for g in gs { d = d.child(self.linha_cat(g, String::new(), t, cx)); } }
                l = l.child(d);
            }
            l = l.child(div().text_size(px(13.5)).text_color(t.suave).child(tr("Botão direito no mapa cria um ponto seu.")));
        } else {
            let titulo = |x: &'static str| div().font_weight(FontWeight::BOLD).text_size(px(15.)).child(tr(x));
            let (cats, (is, ms)) = (self.m.busca_cats(&q), self.m.busca(&q));
            let nada = cats.is_empty() && is.is_empty() && ms.is_empty();
            if !cats.is_empty() { let mut d = div().child(titulo("Categorias")); for (g, por) in cats { d = d.child(self.linha_cat(g, por, t, cx)); } l = l.child(d); }
            if !is.is_empty() { let mut d = div().child(titulo("Itens")); for i in is { let (f, tem) = (self.fig_item(i), self.m.pego(i)); let x = &self.m.itens[i]; d = d.child(Self::linha_res(("item", i), &f, x.n.clone(), format!("{}{}", tr(&self.m.perfil.cats[x.g].n), if tem { tr(", já tem") } else { "" }), false, t, cx).on_click(cx.listener(move |s, _, _, cx| { s.abre(Aberta::Item(i), cx) }))); } l = l.child(d); }
            if !ms.is_empty() { let mut d = div().child(titulo("Lugares, chefes e pessoas")); for k in ms { let f = self.fig_ponto(k); let m = &self.m.marcas[k]; let onde = [tr(&self.m.perfil.cats[m.g[0]].um), if m.l == m.n { &m.r } else { &m.l }].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", "); d = d.child(Self::linha_res(("lugar", k), &f, m.n.clone(), onde, false, t, cx).on_click(cx.listener(move |s, _, _, cx| s.focar(k, cx)))); } l = l.child(d); }
            if nada { l = l.child(div().text_color(t.suave).child(tr("Nada com esse nome."))); }
        }
        div().id("filtros").occlude().absolute().left(px(28.)).top(px(84.)).bottom(px(96.)).flex().flex_col().w(px(320.)).gap_3().pt_4().pl_4().rounded(px(26.)).overflow_hidden().bg(t.painel).border_1().border_color(t.risco).shadow(sombra(t)).child(div().pr_4().child(self.busca.clone())).child(l)
    }
    /// Um botão que abre uma lista de lugares junto dele. `l`: títulos sem número e escolhas com ele.
    fn escolhe(&mut self, qual: Lugares, nome: String, largo: f32, l: impl FnOnce(&Self) -> Vec<(Option<usize>, String, bool)>, t: &Tema, cx: &mut Context<Self>) -> Div {
        let (s3, papel, k) = (t.s3, t.papel, qual as usize);
        let b = div().id(("lugares", k)).flex().items_center().gap_2().h(px(40.)).px(px(14.)).rounded(px(14.)).bg(t.s2).cursor_pointer().hover(move |x| x.bg(s3)).child(div().flex_1().min_w_0().truncate().child(nome)).child(ic(BAIXO, 16., t.suave)).on_click(cx.listener(move |s, _, _, cx| { s.solto.abre(&mut s.menu, qual); cx.notify() }));
        let lista = (self.menu == Some(qual)).then(|| {
            let l = l(self).into_iter().enumerate().map(|(n, (k, nome, on))| match k {
                None => div().px_3().pt_2().pb_1().text_size(px(13.)).font_weight(FontWeight::BOLD).text_color(t.suave).child(nome).into_any_element(),
                Some(k) => div().id(("lugar-da-lista", n)).px_3().py(px(6.)).rounded(px(8.)).cursor_pointer().when(on, |x| x.bg(s3)).hover(move |x| x.bg(s3)).child(nome).on_click(cx.listener(move |s, _, _, cx| { s.menu = None; match qual { Lugares::Regiao => s.usa_regiao(k, cx), Lugares::Folha => s.usa_folha(k, cx) } })).into_any_element(),
            }).collect::<Vec<_>>();
            deferred(anchored().snap_to_window_with_margin(px(12.)).child(div().id("lista-de-lugares").occlude().mt_1().w(px(largo)).max_h(px(420.)).overflow_y_scroll().p_2().rounded(px(14.)).bg(papel).border_1().border_color(t.risco).shadow(sombra(t)).text_color(t.texto).children(l).on_mouse_down_out(cx.listener(|s, _, _, cx| { s.solto.fecha(&mut s.menu); cx.notify() })))).with_priority(2)
        });
        div().child(b).children(lista)
    }
    fn todas_as_regioes(&self) -> String { tr(if self.m.perfil.adapta { "Todos os lugares" } else { "Todas as regiões" }).into() }
    fn escolhe_regiao(&mut self, t: &Tema, cx: &mut Context<Self>) -> Option<Div> {
        if self.m.regioes.is_empty() { return None }
        let nome = if self.m.regiao.is_empty() { self.todas_as_regioes() } else { self.m.regiao.clone() };
        Some(self.escolhe(Lugares::Regiao, nome, 300., |s| std::iter::once((Some(0), s.todas_as_regioes(), s.m.regiao.is_empty())).chain(s.m.regioes.iter().enumerate().map(|(k, r)| (Some(k + 1), r.clone(), *r == s.m.regiao))).collect(), t, cx))
    }
    /// Mostra só uma região, e leva até ela.
    fn usa_regiao(&mut self, k: usize, cx: &mut Context<Self>) {
        self.m.regiao = if k == 0 { String::new() } else { self.m.regioes[k - 1].clone() };
        let ps: Vec<_> = self.m.marcas.iter().filter(|m| k > 0 && m.r == self.m.regiao).filter_map(|m| m.p).collect();
        if let Some(p) = ps.first() {
            self.m.andar = None;
            if !ps.iter().any(|p| p.camada == self.m.camada) { self.m.camada = p.camada; }
            let l: Vec<_> = ps.iter().filter(|p| p.camada == self.m.camada).map(|p| (p.x, p.y)).collect();
            self.enquadra(&l, 200., 1.5);
        }
        self.mexe(cx);
    }
    fn usa_folha(&mut self, k: usize, cx: &mut Context<Self>) {
        self.m.camada = k; self.m.andar = self.m.perfil.andar_padrao; self.sel.clear(); self.seguir = false;
        let b = self.m.perfil.cam[k].b;
        self.voar((b[0] + b[2] + 1.) * 128., (b[1] + b[3] + 1.) * 128., self.minimo() * if self.m.perfil.adapta { 1. } else { 1.3 }, 0.65);
        self.mexe(cx);
    }
    /// As folhas do mapa: abas quando são poucas, uma lista por parte da história quando são muitas, e os andares.
    fn folhas(&mut self, t: &Tema, cx: &mut Context<Self>) -> Div {
        if !self.m.perfil.adapta { return div().flex().gap_1().children((0..self.m.perfil.cam.len()).map(|k| folha(("camada", k), tr(&self.m.perfil.cam[k].n).to_string(), k == self.m.camada, t).on_click(cx.listener(move |s, _, _, cx| s.usa_folha(k, cx))))) }
        let nome = self.m.perfil.cam[self.m.camada].n.clone();
        let lista = self.escolhe(Lugares::Folha, nome, 320., |s| {
            let cam = &s.m.perfil.cam;
            let mut atos: Vec<&str> = vec![];
            for c in cam { if !atos.contains(&c.ato.as_str()) { atos.push(&c.ato); } }
            atos.into_iter().flat_map(|a| {
                let mut l: Vec<usize> = (0..cam.len()).filter(|&k| cam[k].ato == a).collect();
                l.sort_by(|&x, &y| cam[x].o.unwrap_or(99.).total_cmp(&cam[y].o.unwrap_or(99.)).then(s.m.por_folha[y].len().cmp(&s.m.por_folha[x].len())));
                (!a.is_empty()).then(|| (None, a.to_string(), false)).into_iter().chain(l.into_iter().map(|k| (Some(k), cam[k].n.clone(), k == s.m.camada))).collect::<Vec<_>>()
            }).collect()
        }, t, cx).w(px(230.));
        let andares = self.m.andares_daqui();
        let mut d = div().flex().gap_1().items_center().child(lista);
        if andares.len() > 1 { for (n, a) in std::iter::once(None).chain(andares.into_iter().map(Some)).enumerate() {
            let nome = match a { None => tr("Todos").to_string(), Some(0) => tr("Térreo").into(), Some(a) if a > 0 => format!("+{a}"), Some(a) => format!("−{}", -a) };
            d = d.child(folha(("andar", n), nome, self.m.andar == a, t).on_click(cx.listener(move |s, _, _, cx| { s.m.andar = a; s.mexe(cx) })));
        } }
        d
    }
    // ---- cartão do ponto escolhido
    fn cartao(&mut self, t: &Tema, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (larg, alt) = self.lados();
        self.cam?;
        let pos = match (&self.edita, self.sel.first()) { (Some(e), _) => Some((e.x, e.y, e.camada)), (None, Some(&k)) => self.m.marcas[k].p.map(|p| (p.x, p.y, p.camada)), _ => return None };
        let caixa = div().id("ficha").absolute().occlude().w(px(330.)).flex().flex_col().gap_3().p_4().rounded(px(16.)).bg(t.flut).border_1().border_color(t.risco).shadow(sombra(t)).overflow_y_scroll();
        // Acima do ponto quando cabe; senão, ao lado dele.
        let (x, y) = pos.filter(|p| p.2 == self.m.camada).map_or((larg, 0.), |p| self.na_tela(p.0, p.1));
        let caixa = if larg < 700. { caixa.left(px(12.)).right(px(12.)).bottom(px(12.)).w_auto().max_h(px(alt * 0.55)) }
            else if y > 300. { caixa.left(px((x - 165.).clamp(12., (larg - 342.).max(12.)))).bottom(px((alt - y + 50.).max(12.))).max_h(px((y - 62.).min(440.))) }
            else { let e = if x + 372. > larg { x - 360. } else { x + 30. }; caixa.left(px(e.clamp(12., (larg - 342.).max(12.)))).top(px((y - 60.).max(12.))).max_h(px((alt - y.max(72.) + 36.).min(440.))) };
        let fecha = redondo("fecha-ficha", X, 30., t).on_click(cx.listener(|s, _, _, cx| { s.sel.clear(); s.edita = None; s.m.muda(); cx.notify() }));
        let titulo = |n: String| div().flex_1().min_w_0().text_size(px(17.)).font_weight(FontWeight::BOLD).line_height(relative(1.25)).child(n);
        if let Some(e) = &self.edita {
            let velho = !e.id.is_empty();
            return Some(caixa.child(div().flex().items_center().child(titulo(tr(if velho { "Editar ponto" } else { "Novo ponto seu" }).into())).child(fecha)).child(e.nome.clone()).child(e.texto.clone())
                .child(div().flex().gap_2().child(botao("salva", tr("Salvar"), true, t).on_click(cx.listener(|s, _, _, cx| s.salva_meu(false, cx)))).when(velho, |d| d.child(botao("apaga", tr("Apagar"), false, t).on_click(cx.listener(|s, _, _, cx| s.salva_meu(true, cx)))))).into_any_element());
        }
        if self.sel.len() > 1 {
            let mut d = caixa.child(div().flex().items_center().child(titulo(tf!("{} pontos neste lugar", self.sel.len()))).child(fecha));
            for k in self.sel.clone() { let f = self.fig_ponto(k); let m = &self.m.marcas[k]; let sub = if m.i.is_empty() { tr(&self.m.perfil.cats[m.g[0]].um).to_string() } else { frases::como(&self.m.perfil, m) }; d = d.child(Self::linha_res(("varios", k), &f, m.n.clone(), sub, self.m.feita(k), t, cx).on_click(cx.listener(move |s, _, _, cx| s.focar(k, cx)))); }
            return Some(d.into_any_element());
        }
        let k = self.sel[0];
        let (figura, cor, feito) = (self.fig_ponto(k), self.m.perfil.cats[self.m.tipo(k)].cor, self.m.feita(k));
        let m = &self.m.marcas[k];
        let mut onde: Vec<&str> = vec![];
        for x in [if m.i.is_empty() { tr(&self.m.perfil.cats[m.g[0]].um) } else { "" }, &m.l, &m.r] { if !x.is_empty() && x != m.n && !onde.contains(&x) { onde.push(x); } }
        let selo = div().flex().flex_none().items_center().justify_center().size(px(48.)).rounded_full().border_2().border_color(cor).bg(h(0x0c0c0eff)).child(Self::figura(&figura, 30., false, &Tema { texto: h(0xffffffff), ..*t }, cx));
        let mut d = caixa.child(div().flex().gap_3().items_start().child(selo).child(div().flex_1().min_w_0().child(titulo(m.n.clone())).child(div().text_size(px(13.5)).text_color(t.suave).child(onde.join(", ")))).when(m.t != MEU, |e| { let r = frases::junta(&[&m.n, &m.l, &m.f.first().map_or(m.id.clone(), |f| f.to_string())]); e.child(redondo("relata", BANDEIRA, 30., t).on_click(cx.listener(move |_, _, _, cx| cx.emit(Pede::Relata(r.clone()))))) }).child(fecha));
        let frase = frases::ponto(&self.m.perfil, m, feito);
        if !frase.is_empty() { d = d.child(div().child(frase)); }
        if !m.d.is_empty() { d = d.child(div().p_3().rounded(px(10.)).bg(t.s2).text_size(px(14.)).child(m.d.clone())); }
        if m.apx { d = d.child(aviso(tr("O jogo só diz a área deste. O ponto marca o centro dela."), t)); }
        let mut lista: Vec<(usize, String, String, bool)> = m.i.iter().map(|&(i, q, f)| (i, if q > 1 { format!("{} ×{q}", self.m.itens[i].n) } else { self.m.itens[i].n.clone() }, if self.m.flag(f) { self.m.perfil.txt("pego").into() } else if self.m.tem(i) { self.m.perfil.txt("outro").into() } else { tr("Falta").into() }, self.m.flag(f))).collect();
        if let Some(l) = m.loja { lista.extend(self.m.lojas[l].v.iter().map(|(i, o)| { let tem = self.m.tem(*i); (*i, self.m.itens[*i].n.clone(), format!("{}{}", frases::oferta(&self.m.perfil, o), if tem { self.m.perfil.txt_ou("loja", ", você tem") } else { "" }), tem) })); }
        let (loja, nome, mi, ate) = (m.loja, m.n.clone(), m.mi, m.ate);
        // Quem vende tem a lista no fim; o que há num ponto vem antes do resto.
        let extra = self.m.extra_ponto(k);
        if loja.is_some() { d = d.children(self.blocos(extra, 5, &nome, t, cx)); if self.m.abiotico.is_some() && !lista.is_empty() { d = d.child(div().font_weight(FontWeight::BOLD).child(tr("Oferece"))); } } else if !extra.is_empty() && lista.is_empty() { d = d.children(self.blocos(extra, 5, &nome, t, cx)); }
        if !lista.is_empty() { let mut u = div().flex().flex_col(); for (n, (i, nome, sub, pego)) in lista.into_iter().enumerate() { let f = self.fig_item(i); u = u.child(Self::linha_res(("ficha-item", n), &f, nome, sub, pego, t, cx).on_click(cx.listener(move |s, _, _, cx| { s.abre(Aberta::Item(i), cx) }))); } d = d.child(u); if loja.is_none() { let extra = self.m.extra_ponto(k); d = d.children(self.blocos(extra, 5, &nome, t, cx)); } }
        if let Some(l) = loja { let l = self.m.extra_loja(l); d = d.children(self.blocos(l, 6, &nome, t, cx)); }
        let m = &self.m.marcas[k];
        let perto = |x: String| div().text_size(px(13.5)).text_color(t.suave).child(x);
        if let (Some(e), Some(p)) = (self.m.eu.as_ref().filter(|e| e.vivo), m.p.filter(|p| self.m.eu.as_ref().is_some_and(|e| e.camada == p.camada))) {
            let (a, dif) = (((p.x - e.x).hypot(p.y - e.y) / self.m.perfil.cam[p.camada].escala).round() as usize, p.alt.map_or(0., |a| a - e.alt).round());
            d = d.child(perto(tf!("A {} m de você", mil(a)) + &if dif.abs() > 8. { format!(", {} m {}", dif.abs(), tr(if dif > 0. { "acima" } else { "abaixo" })) } else { String::new() }));
        }
        let atalho = |id: &'static str, antes: String, alvo: usize, resto: String, cx: &mut Context<Self>| { let tinta = t.tinta; div().flex().flex_wrap().gap_1().text_size(px(13.5)).text_color(t.suave).child(antes).child(div().id(id).text_color(tinta).font_weight(FontWeight::SEMIBOLD).cursor_pointer().hover(|x| x.underline()).child(self.m.marcas[alvo].n.clone()).on_click(cx.listener(move |s, _, _, cx| s.focar(alvo, cx)))).child(resto) };
        if let Some(e) = m.entrada { d = d.child(atalho("entrada", tr("Entrada:").into(), e, tf!("a {} m", mil(self.m.distancia(e, k).round() as usize)), cx)); }
        if let Some((g, dist)) = self.m.viagem_perto(k) { let falta = if self.m.feita(g) || self.m.perfil.falta_viagem.is_empty() { String::new() } else { format!(" ({})", tr(&self.m.perfil.falta_viagem)) }; d = d.child(atalho("viagem", tf!("{} mais perto:", tr(&self.m.perfil.nome_viagem)), g, tf!("a {} m", mil((dist / self.m.perfil.cam[self.m.camada_de(k)].escala).round() as usize)) + &falta, cx)); }
        let mao = self.m.a_mao(k);
        let mut pe = div().flex().flex_wrap().gap_2();
        let mut algum = true;
        if m.t == MEU { let (id, n, x) = (m.id.clone(), m.n.clone(), m.d.clone()); let p = m.p.unwrap(); pe = pe.child(botao("edita", tr("Editar"), false, t).on_click(cx.listener(move |s, _, w, cx| s.edita(&id, &n, &x, (p.x, p.y, p.camada), w, cx)))); }
        else if !mao.is_empty() { pe = pe.child(botao("mao", tr(if feito { "Desmarcar" } else { "Marcar como feito" }), false, t).on_click(cx.listener(move |s, _, _, cx| for x in &mao { cx.emit(Pede::Programa(json!({ "c": "marcar", "jogo": s.jogo, "chave": format!("mapa:{x}"), "feito": !feito }))) }))); }
        else { algum = mi.is_some() || ate.is_some(); }
        if let Some(q) = mi { pe = pe.child(botao("ver-missao", tr("Ver missão"), false, t).on_click(cx.listener(move |s, _, _, cx| s.abre(Aberta::Missao(q), cx)))); }
        if let Some(p) = ate { pe = pe.child(botao("ver-destino", tr("Ver destino"), false, t).on_click(cx.listener(move |s, _, _, cx| { s.realca(tr("Destino do portal").into(), vec![(p.x, p.y, p.camada)], cx); if p.andar.is_some() { s.m.andar = p.andar; s.m.muda(); } }))); }
        if algum { d = d.child(pe); }
        Some(d.into_any_element())
    }
    fn dica_na_tela(&self, t: &Tema) -> Option<impl IntoElement + use<>> {
        let (p, ms) = self.dica.as_ref()?;
        let (larg, alt) = self.lados();
        let (n, d) = if ms.len() > 1 { let mut l: Vec<&str> = vec![]; for &k in ms { let n = self.m.marcas[k].n.as_str(); if !l.contains(&n) { l.push(n); } if l.len() > 4 { break } } (tf!("{} pontos", ms.len()), format!("{}{}", l[..l.len().min(4)].join(", "), if l.len() > 4 { "…" } else { "" })) } else { let m = self.m.marcas.get(ms[0])?; (m.n.clone(), m.l.clone()) };
        Some(div().absolute().left((p.x + px(16.)).min(px(larg - 250.))).top((p.y + px(16.)).min(px(alt - 70.))).max_w(px(240.)).px(px(11.)).py(px(7.)).rounded(px(10.)).bg(t.flut).shadow(sombra(t)).text_size(px(13.5)).line_height(relative(1.35)).child(div().font_weight(FontWeight::SEMIBOLD).child(n)).child(div().text_color(t.suave).child(d)))
    }
}
impl Render for Mapa {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tema(cx);
        let eu = cx.entity();
        let lado = if self.sem_lado { 40. } else { 384. };
        let camadas = div().absolute().left(px(lado)).top(px(86.)).p_1().rounded(px(20.)).bg(t.flut).shadow(sombra(&t)).occlude().child(self.folhas(&t, cx));
        let chip = |id: &'static str, on: bool| div().id(id).flex().items_center().gap_2().px_3().py(px(7.)).rounded(px(10.)).font_weight(FontWeight::SEMIBOLD).cursor_pointer().shadow(sombra(&t)).bg(if on { h(0x4aa3ffff) } else { t.flut }).text_color(if on { h(0x06121fff) } else { t.texto });
        let chips = div().absolute().left(px(lado)).top(px(144.)).flex().gap_2().children(self.destaque.as_ref().map(|(n, l)| chip("limpa", false).child(format!("{n}  {}", l.iter().filter(|p| p.2 == self.m.camada).count())).child(ic(X, 15., t.suave)).on_click(cx.listener(|s, _, _, cx| { s.destaque = None; cx.notify() }))))
            .when(self.m.eu.as_ref().is_some_and(|e| e.vivo), |d| d.child(chip("seguir", self.seguir).child(tr(if self.seguir { "Seguindo você" } else { "Seguir você" })).on_click(cx.listener(|s, _, _, cx| { s.seguir ^= true; if let Some(e) = s.m.eu.clone().filter(|_| s.seguir) { s.m.camada = e.camada; s.m.andar = e.andar; s.m.muda(); s.voar(e.x, e.y, s.cam.map_or(0., |c| c.s).max(0.9), 0.65); } cx.notify() }))));
        let zoom = div().absolute().right(px(28.)).bottom(px(28.)).flex().flex_col().p_1().gap(px(2.)).rounded(px(24.)).bg(t.flut).shadow(sombra(&t)).occlude()
            .child(redondo("mais", "M12 5v14M5 12h14", 38., &t).on_click(cx.listener(|s, _, _, cx| { let (l, a) = s.lados(); s.zoom(1.7, l / 2., a / 2., true); cx.notify() })))
            .child(redondo("menos", "M5 12h14", 38., &t).on_click(cx.listener(|s, _, _, cx| { let (l, a) = s.lados(); s.zoom(1. / 1.7, l / 2., a / 2., true); cx.notify() })))
            .when(self.m.eu.is_some(), |d| d.child(redondo("eu", "M12 3v3M12 18v3M3 12h3M18 12h3M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8z", 38., &t).on_click(cx.listener(|s, _, _, cx| if let Some(e) = s.m.eu.clone() { s.m.camada = e.camada; s.m.andar = e.andar; s.m.muda(); s.voar(e.x, e.y, s.cam.map_or(0., |c| c.s).max(0.9), 0.65); cx.notify() }))))
            .when(self.desenhado, |d| d.child(redondo("nitidez", crate::compila::ENGRENAGEM, 38., &t).tooltip(dica(tr("Qualidade do mapa"))).on_click(cx.listener(|_, _, _, cx| cx.emit(Pede::Nitidez)))));
        let recolhe = div().id("recolhe").absolute().left(px(if self.sem_lado { 0. } else { 348. })).top(relative(0.5)).mt(px(-28.)).w(px(26.)).h(px(56.)).flex().items_center().justify_center().rounded_r(px(10.)).bg(t.flut).cursor_pointer().occlude().child(ic(if self.sem_lado { VAI } else { VOLTA }, 16., t.suave)).on_click(cx.listener(|s, _, _, cx| { s.sem_lado ^= true; s.mudou = true; cx.notify() }));
        let cursor = if self.puxa.is_some() { CursorStyle::ClosedHand } else if self.dica.is_some() { CursorStyle::PointingHand } else { CursorStyle::OpenHand };
        let area = div().id("area").absolute().inset_0().overflow_hidden().track_focus(&self.foco).cursor(cursor)
            .on_mouse_down(MouseButton::Left, cx.listener(|s, e, w, cx| s.aperta(e, w, cx)))
            .on_mouse_down(MouseButton::Right, cx.listener(|s, e: &MouseDownEvent, w, cx| if s.cam.is_some() { let (x, y) = s.local(e.position); let p = s.no_mapa(x, y); let c = s.m.camada; s.edita("", "", "", (p.0, p.1, c), w, cx) }))
            .on_mouse_move(cx.listener(|s, e, _, cx| s.anda(e, cx))).on_mouse_up(MouseButton::Left, cx.listener(|s, e, _, cx| s.solta(e, cx))).on_mouse_up_out(MouseButton::Left, cx.listener(|s, _, _, _| s.puxa = None))
            .on_scroll(cx.listener(|s, e: &ScrollEvent, _, cx| { let (x, y) = s.local(e.position); let d = e.delta.pixel_delta(px(33.)).y.as_f32(); s.zoom((d * 0.0048).exp(), x, y, matches!(e.delta, ScrollDelta::Lines(_))); s.dica = None; cx.notify() }))
            .on_key_down(cx.listener(|s, e, _, cx| s.tecla(e, cx)))
            .child(canvas(|_, _, _| (), move |b, _, w, cx| eu.update(cx, |s, cx| s.desenha(b, w, cx))).absolute().size_full())
            .child(recolhe).child(camadas).child(chips).child(zoom).children(self.dica_na_tela(&t));
        let area = area.children(self.cartao(&t, cx));
        let painel = (!self.sem_lado).then(|| self.painel(&t, cx));
        div().relative().size_full().child(area).children(painel)
    }
}
