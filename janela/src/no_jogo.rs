//! O que o overlay desenha dentro do jogo vem daqui: os pontos do mapa, os passos que faltam e uma imagem com os pinos.
//! Quem lê é o `overlay/`: os nomes dos campos são os que ele espera.
use crate::frases::{junta, mil, ponto, preco};
use crate::inicio::{lista, perdido, texto};
use crate::mapa::{Figura, fig_cat};
use crate::mundo::{Lugar, Marca, Mundo, longe};
use crate::perfil::MEU;
use idioma::{tf, tr};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};

/// Uma casa depois da vírgula basta para o overlay, e o arquivo fica pequeno.
fn dec(x: f64) -> Value { let v = (x * 10.).round() / 10.; if v.fract() == 0. { (v as i64).into() } else { v.into() } }
fn mil_avos(x: f32) -> Value { let v = (x as f64 * 1000.).round() / 1000.; if v.fract() == 0. { (v as i64).into() } else { v.into() } }
/// O começo de um texto comprido, sem cortar uma palavra.
fn curto(t: &str) -> String { if t.chars().count() <= 220 { return t.into() } let c: String = t.chars().take(220).collect(); c.rsplit_once(char::is_whitespace).map_or(c.as_str(), |x| x.0).to_string() + "…" }
fn cats(m: &Mundo) -> Value { m.perfil.cats.iter().enumerate().map(|(k, c)| json!({ "id": c.id, "n": tr(&c.n), "off": c.off, "mede": m.perfil.mede(k), "cor": crate::tema::hexa(c.cor) })).collect() }
fn grupos(m: &Mundo) -> Value { m.perfil.grupos.iter().map(|g| json!([tr(&g.n), crate::tema::hexa(g.tinta), g.tem.clone().collect::<Vec<_>>()])).collect() }
fn linhas(m: &Mundo) -> usize { m.perfil.cats.len().div_ceil(16) }
fn nome_item(m: &Mundo, i: &(usize, u32, Option<i64>)) -> String { let n = &m.itens[i.0].n; if i.1 > 1 { format!("{n} ×{}", i.1) } else { n.clone() } }

/// Que jogo é, para o que muda de um para o outro.
#[derive(Clone, Copy, PartialEq)]
enum Qual { Bg3, Abiotico, Cyberpunk, Souls }
use Qual::*;
fn qual(m: &Mundo) -> Option<Qual> { Some(match m.perfil.jogo.as_str() { "baldursgate3" => Bg3, "abioticfactor" => Abiotico, "cyberpunk2077" => Cyberpunk, j if j.starts_with("darksouls") => Souls, _ => return None }) }
/// Do mapa para o mundo do jogo, em metros.
fn em(m: &Mundo, q: Qual, x: f32, y: f32, c: usize) -> (Value, Value) {
    let c = &m.perfil.cam[c];
    let (px, pz, k, d) = (x as f64, y as f64, c.passo as f64, if q == Abiotico { 100. } else { 1. });
    if q == Bg3 { (dec(c.x as f64 + px / 10.), dec(c.z as f64 - pz / 10.)) } else { (dec((c.x as f64 + px * k) / d), dec((c.z as f64 + pz * k) / d)) }
}
fn mundo(m: &Mundo, q: Qual, p: &Lugar) -> Vec<Value> { let (x, z) = em(m, q, p.x, p.y, p.camada); let a = p.alt.map_or(if q == Bg3 { 0.into() } else { Value::Null }, mil_avos); if q == Bg3 { vec![x, a, z] } else { vec![x, z, a] } }
/// As categorias de um ponto. O que não tem nenhuma guarda a dos pontos da pessoa, que não é dele.
fn categorias(m: &Mundo, a: &Marca) -> Value { a.g.iter().filter(|&&g| a.t == MEU || m.perfil.cats[g].id != MEU).copied().collect() }

/// Os passos que faltam, com o lugar de cada um, e o resto do que não é ponto. O Elden Ring usa só o `no_mapa`.
fn cabeca(m: &Mundo, v: &Value, q: Qual) -> Value {
    let cam = &m.perfil.cam;
    let (bg3, abf, cp, souls) = (q == Bg3, q == Abiotico, q == Cyberpunk, q == Souls);
    let mundo = |p: &Lugar| mundo(m, q, p);
    let mut faltam = Map::new();
    for p in lista(&v["fases"]).iter().flat_map(|f| lista(&f["passos"])) {
        if p["feito"] == true || perdido(p) { continue }
        let Some(k) = m.alvo(p).and_then(|a| m.ponto_do(a)) else { continue };
        let a = &m.marcas[k];
        let Some(o) = a.p else { continue };
        let j = if bg3 {
            // O ponto de viagem que ajuda a chegar: o mais perto já liberado, ou o mais perto de todos.
            let mut vi: Vec<_> = m.viagens.iter().copied().filter(|&q| q != k).filter_map(|q| Some((q, longe(m.marcas[q].p.filter(|p| p.camada == o.camada)?, o)))).collect();
            vi.sort_by(|a, b| a.1.total_cmp(&b.1));
            let w = vi.iter().find(|q| m.feita(q.0)).or(vi.first()).map(|&(q, d)| format!("{}, {}{}", m.marcas[q].n, tf!("a {} m do objetivo", mil((d / 10.).round() as usize)), if m.feita(q) { "" } else { tr(" (ainda não liberado)") }));
            json!({ "nv": cam[o.camada].nivel, "p": mundo(&o), "n": junta(&[&a.l, &a.r]), "v": w })
        } else if souls { json!({ "c": o.camada, "p": mundo(&o), "n": junta(&[&a.l, if a.t == m.perfil.viagem { &a.n } else { &a.q }]), "a": o.andar }) }
        else { json!({ "c": if cp { 0 } else { o.camada }, "p": mundo(&o), "n": junta(&[&a.l, &a.r]) }) };
        faltam.insert(texto(&p["id"]), j);
    }
    let mut j = json!({ "passos": faltam, "cats": cats(m), "grupos": grupos(m), "linhas": linhas(m), "marcas": {} });
    if bg3 { j["lados"] = m.lados.clone(); return j }
    if cp { j["quem"] = v["personagem"]["chave"].as_str().unwrap_or("").into(); }
    // O overlay usa centímetros nas folhas.
    let cem = |x: f32| dec(x as f64 * if abf { 1. } else { 100. });
    j["camadas"] = cam.iter().enumerate().take(if cp { 1 } else { usize::MAX }).map(|(k, c)| {
        let andares = if abf { c.andares.clone() } else if cp { json!([[0, 0]]) } else { let l: BTreeSet<i32> = m.marcas.iter().filter_map(|a| a.p.filter(|p| p.camada == k)?.andar).collect(); if l.is_empty() { json!([[0, 0]]) } else { l.iter().map(|a| json!([a, 0])).collect() } };
        let mut f = json!({ "n": c.n, "x": cem(c.x), "z": cem(c.z), "w": c.w, "h": c.h, "passo": cem(c.passo), "andares": andares, "junto": abf && c.ato == cam[0].ato });
        // Nos Souls, o número do mapa do jogo: a área e o bloco.
        if souls { f["mapa"] = c.id.get(1..3).and_then(|a| Some(a.parse::<i64>().ok()? * 256 + c.id.get(4..)?.parse::<i64>().ok()?)).into(); }
        f
    }).collect();
    j["vias"] = if abf { m.marcas.iter().filter_map(|a| { let (p, v) = (a.p?, a.ate?); (v.camada != p.camada).then(|| json!({ "c": p.camada, "p": mundo(&p), "vai": v.camada, "n": a.n })) }).collect() } else { json!([]) };
    j["rotulos"] = m.rotulos.iter().map(|r| { let (x, z) = em(m, q, r.x, r.y, r.camada); json!([r.n, x, z, r.camada]) }).collect();
    j
}
/// Um ponto do mapa: a folha dele e o que o overlay mostra.
fn ponto_no_jogo(m: &Mundo, q: Qual, k: usize) -> Option<(String, Value)> {
    let (bg3, abf, souls) = (q == Bg3, q == Abiotico, q == Souls);
    let a = &m.marcas[k];
    let o = a.p?;
    if (abf || souls) && !m.existe(a) { return None }
    let feita = m.feita(k);
    let diz = ponto(&m.perfil, a, feita);
    let l = |x: &[String]| x.iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join("\n");
    let junto = |n: usize| a.i.iter().take(n).map(|i| nome_item(m, i)).collect::<Vec<_>>().join(", ");
    let mut nome = a.n.clone();
    let sobre = if abf {
        let pr = a.extra.as_ref().map_or(vec![], |e| e.pr.iter().map(|k| m.num.get(k).map_or(k.as_str(), |&i| m.itens[i].n.as_str())).collect());
        l(&[curto(&a.d), diz, junto(6), if pr.is_empty() { String::new() } else { format!("{} {}", tr("Precisa de:"), pr.join(", ")) }])
    } else if bg3 {
        let c = &m.perfil.cats[a.g[0]];
        if nome.is_empty() { nome = a.i.first().map_or_else(|| tr(if c.um.is_empty() { &c.n } else { &c.um }).to_string(), |i| nome_item(m, i)); }
        let tem = a.i.len() > 1 || a.i.first().is_some_and(|i| nome_item(m, i) != nome);
        l(&[curto(&a.d), diz, if tem { format!("{}{}{}.", tr("Tem: "), junto(5), if a.i.len() > 5 { tf!(" e mais {}", a.i.len() - 5) } else { String::new() }) } else { String::new() }, a.r.clone()])
    } else if souls {
        if nome.is_empty() { nome = a.i.first().map_or(String::new(), |i| m.itens[i.0].n.clone()); }
        l(&[a.d.clone(), diz, if a.i.len() > 1 || a.i.first().is_some_and(|i| i.1 > 1) { junto(usize::MAX) } else { String::new() }])
    } else { l(&[curto(&a.d), diz]) };
    let mut r = mundo(m, q, &o);
    r.extend([categorias(m, a), (feita as u8).into(), nome.into(), sobre.into()]);
    if souls { r.push(o.andar.into()); }
    Some((if bg3 { m.perfil.cam[o.camada].nivel.clone() } else if q == Cyberpunk { "0".into() } else { o.camada.to_string() }, r.into()))
}

/// No Elden Ring o overlay desenha no mapa do próprio jogo, então os pontos vão nas medidas do mapa.
fn no_mapa(m: &Mundo, k: usize, lugar: &HashMap<usize, usize>) -> Option<Value> {
        let a: &Marca = &m.marcas[k];
        let p = a.p?;
        let graca = (a.t != m.perfil.viagem).then(|| m.viagens.iter().filter(|&&g| m.existe(&m.marcas[g])).filter_map(|&g| Some((g, longe(m.marcas[g].p.filter(|q| q.camada == p.camada)?, p)))).min_by(|a, b| a.1.total_cmp(&b.1))).flatten();
        let um = if a.i.is_empty() { tr(&m.perfil.cats[a.g[0]].um).to_string() } else { String::new() };
        let um = if um.is_empty() && a.i.is_empty() { tr(&m.perfil.cats[a.g[0]].n).to_string() } else { um };
        let mut s: Vec<&str> = vec![];
        for x in [um.as_str(), &a.l, &a.r] { if !x.is_empty() && x != a.n && !s.contains(&x) { s.push(x); } }
        let area = if a.apx { tr("O jogo só diz a área deste. O ponto marca o centro dela.") } else { "" };
        let d = [a.d.as_str(), area].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ");
        Some(json!({ "x": mil_avos(p.x), "y": mil_avos(p.y), "c": p.camada, "h": p.alt.map(mil_avos), "g": categorias(m, a), "n": a.n, "s": s.join(", "), "falta": ponto(&m.perfil, a, false), "feito": ponto(&m.perfil, a, true), "d": d, "f": a.f, "so": a.so.map(|s| (s.0, s.1 as u8)), "e": a.entrada.and_then(|e| lugar.get(&e)), "id": a.id,
            "i": a.i.iter().map(|i| json!([m.itens[i.0].g, nome_item(m, i), i.2, m.itens[i.0].ids.first()])).collect::<Vec<_>>(),
            "v": a.loja.map_or(vec![], |l| m.lojas[l].v.iter().map(|(k, o)| format!("{}: {}", m.itens[*k].n, preco(o.a, o.b))).collect()), "p": graca.map(|(g, d)| json!([m.marcas[g].n, d.round() as i64, m.marcas[g].f.first().copied().unwrap_or(0)])) }))
}

/// O arquivo de um jogo sendo montado. São até 17 mil pontos, então ele anda aos pedaços, para a janela não parar no meio.
pub struct Montagem { j: Value, qual: Option<Qual>, k: usize, lugar: HashMap<usize, usize>, marcas: BTreeMap<String, Vec<Value>> }
impl Montagem {
    /// O que muda com o progresso: os passos e os pontos. O Elden Ring não tem.
    pub fn passos(m: &Mundo, v: &Value) -> Option<Self> { let q = qual(m)?; Some(Montagem { j: cabeca(m, v, q), qual: Some(q), k: 0, lugar: HashMap::new(), marcas: BTreeMap::new() }) }
    /// O que o overlay desenha no mapa do próprio jogo, com a imagem dos pinos. Só o Elden Ring manda os pontos por aqui.
    pub fn no_mapa(m: &Mundo) -> Self {
        if qual(m).is_some() { return Montagem { j: json!({}), qual: None, k: usize::MAX, lugar: HashMap::new(), marcas: BTreeMap::new() } }
        let lugar = (0..m.fixas).filter(|&k| m.marcas[k].p.is_some()).enumerate().map(|(n, k)| (k, n)).collect();
        Montagem { j: json!({ "linhas": linhas(m), "grupos": grupos(m), "lugares": m.lugares, "cats": cats(m) }), qual: None, k: 0, lugar, marcas: BTreeMap::new() }
    }
    /// Mais alguns pontos. Verdadeiro quando acabou.
    pub fn anda(&mut self, m: &Mundo, quantos: usize) -> bool {
        let ate = self.k.saturating_add(quantos).min(if self.qual.is_some() { m.marcas.len() } else { m.fixas });
        while self.k < ate {
            let feito = match self.qual { Some(q) => ponto_no_jogo(m, q, self.k), None => no_mapa(m, self.k, &self.lugar).map(|p| (String::new(), p)) };
            if let Some((folha, p)) = feito { self.marcas.entry(folha).or_default().push(p); }
            self.k += 1;
        }
        self.k >= if self.qual.is_some() { m.marcas.len() } else { m.fixas }
    }
    pub fn fim(mut self) -> Value {
        if self.qual.is_some() { self.j["marcas"] = json!(self.marcas); } else if self.k != usize::MAX { self.j["marcas"] = self.marcas.remove("").unwrap_or_default().into(); }
        self.j
    }
}

/// O desenho de uma categoria na imagem dos pinos: a cor dela, a figura e se o desenho é o de um item.
pub struct Pino { pub cor: String, pub figura: Figura, pub item: bool }
pub fn pinos(m: &Mundo, pasta: &Path) -> Vec<Pino> {
    m.perfil.cats.iter().enumerate().map(|(g, c)| Pino { cor: crate::tema::hexa(c.cor), figura: fig_cat(m, pasta, g), item: c.des.is_none() }).collect()
}
/// A cor dos traços: branca, ou a da categoria nos itens sem figura.
fn traco(d: &str, cor: &str, x: f32, y: f32, l: f32) -> String { format!(r#"<svg x="{}" y="{}" width="{l}" height="{l}" viewBox="-2 -2 28 28" fill="none" stroke="{cor}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="{d}"/></svg>"#, x - l / 2., y - l / 2.) }
/// A imagem: 16 colunas de 64 pontos; primeiro os pinos (64 × 96, com a ponta em 32, 88), depois os ícones das categorias (64 × 64).
pub fn folha(l: &[Pino]) -> Option<Vec<u8>> {
    let n = l.len().div_ceil(16);
    let (largo, alto) = (1024u32, n as u32 * 160);
    let mut s = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="{largo}" height="{alto}"><defs><filter id="s" x="-50%" y="-50%" width="200%" height="200%"><feGaussianBlur stdDeviation="4"/></filter></defs>"##);
    let mut fotos = vec![];
    for (k, p) in l.iter().enumerate() {
        let (x, y) = ((k % 16) as f32 * 64. + 32., (k / 16) as f32 * 96. + 88.);
        let (cy, r) = (y - 44., 30f32);
        let (c, e) = ((std::f32::consts::PI * 0.83).cos() * r, (std::f32::consts::PI * 0.83).sin() * r);
        let d = format!("M{} {}A{r} {r} 0 1 1 {} {}Q{} {} {x} {y}Q{} {} {} {}z", x + c, cy + e, x - c, cy + e, x + r * 0.45, y - 14., x - r * 0.45, y - 14., x + c, cy + e);
        s += &format!(r##"<path d="{d}" fill="#000" fill-opacity=".667" filter="url(#s)"/><path d="{d}" fill="#1a1d25" stroke="{}" stroke-width="4"/>"##, p.cor);
        let lugares = [(x, cy, if p.item { 50. } else { 44. }), (x, n as f32 * 96. + (k / 16) as f32 * 64. + 32., 54.)];
        match &p.figura { Figura::Traco(d) => for (x, y, l) in lugares { s += &traco(d, if p.item { &p.cor } else { "#fff" }, x, y, l); }, Figura::Arquivo(a) => fotos.push((a.clone(), lugares)) }
    }
    let arvore = resvg::usvg::Tree::from_str(&(s + "</svg>"), &Default::default()).ok()?;
    let mut q = resvg::tiny_skia::Pixmap::new(largo, alto)?;
    resvg::render(&arvore, Default::default(), &mut q.as_mut());
    let mut b = image::RgbaImage::from_fn(largo, alto, |x, y| { let c = q.pixel(x, y).unwrap().demultiply(); image::Rgba([c.red(), c.green(), c.blue(), c.alpha()]) });
    for (a, lugares) in fotos {
        let Ok(i) = image::open(&a) else { continue };
        for (x, y, l) in lugares { let i = i.resize(l as u32, l as u32, image::imageops::FilterType::CatmullRom).to_rgba8(); image::imageops::overlay(&mut b, &i, (x - i.width() as f32 / 2.).round() as i64, (y - i.height() as f32 / 2.).round() as i64); }
    }
    let mut r = std::io::Cursor::new(vec![]);
    b.write_to(&mut r, image::ImageFormat::Png).ok()?;
    Some(r.into_inner())
}

/// Quem grava, fora da linha da janela e na ordem em que as coisas mudaram. O que não mudou não é gravado de novo.
pub struct Carteiro(Sender<(PathBuf, Carta)>);
pub enum Carta { Passos(Value), NoMapa(Vec<Pino>, Value) }
impl Carteiro {
    pub fn novo() -> Self {
        let (manda, chega) = channel::<(PathBuf, Carta)>();
        std::thread::spawn(move || {
            let mut antes: HashMap<PathBuf, String> = HashMap::new();
            while let Ok((pasta, c)) = chega.recv() { match c {
                Carta::Passos(v) => { let s = v.to_string(); if antes.get(&pasta) != Some(&s) { nucleo::tracker::write(&pasta.join("passos.json"), s.clone()); antes.insert(pasta, s); } }
                Carta::NoMapa(p, v) => if folha(&p).is_some_and(|b| std::fs::write(pasta.join("no-mapa.png"), b).is_ok()) { nucleo::tracker::write(&pasta.join("no-mapa.json"), v.to_string()); },
            } }
        });
        Carteiro(manda)
    }
    pub fn manda(&self, pasta: &Path, c: Carta) { let _ = self.0.send((pasta.into(), c)); }
}
#[cfg(test)]
mod testes {
    use super::*;
    /// Escreve em BITTRAKER_SAI o que o overlay receberia, com os dados e os saves de verdade da pasta BITTRAKER_BASE.
    #[test]
    #[ignore = "precisa dos jogos preparados"]
    fn o_que_o_overlay_le() {
        let (Ok(base), Ok(sai)) = (std::env::var("BITTRAKER_BASE"), std::env::var("BITTRAKER_SAI")) else { return };
        let base = Path::new(&base);
        let mut app = nucleo::app::App::new(base).unwrap();
        let (manda, chega) = channel();
        let manda = std::sync::Mutex::new(manda);
        app.comeca(nucleo::app::Ponte::nova(move |m| manda.lock().is_ok_and(|p| p.send(m).is_ok())));
        let fim = std::time::Instant::now() + std::time::Duration::from_secs(12);
        while std::time::Instant::now() < fim { if let Ok(m) = chega.recv_timeout(std::time::Duration::from_millis(250)) { app.trata(m); } app.trata(nucleo::app::Msg::Tick); }
        for s in app.progresso(true) { if let nucleo::app::Saida::Progresso(id, d) = s {
            let pasta = base.join("dados").join(&id);
            let Some(mut m) = Mundo::abrir(&pasta, &id) else { println!("{id}: sem mapa"); continue };
            m.aplica(&d);
            m.usa_notas(&std::fs::read(base.join(format!("dados/{id}-notas.json"))).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null));
            let v = app.jogos.iter().find(|j| j.id == id).unwrap().view.clone();
            let t = std::time::Instant::now();
            let mut j = Montagem::passos(&m, &v).unwrap_or_else(|| Montagem::no_mapa(&m));
            let (cabeca, mut pior) = (t.elapsed(), std::time::Duration::ZERO);
            loop { let t = std::time::Instant::now(); let fim = j.anda(&m, 1200); pior = pior.max(t.elapsed()); if fim { break } }
            let j = j.fim();
            println!("{id}: cabeça {cabeca:?}, pior pedaço {pior:?}, tudo {:?}", t.elapsed());
            std::fs::write(Path::new(&sai).join(format!("{id}.png")), folha(&pinos(&m, &pasta)).unwrap()).unwrap();
            std::fs::write(Path::new(&sai).join(format!("{id}.json")), j.to_string()).unwrap();
        } }
    }
}
