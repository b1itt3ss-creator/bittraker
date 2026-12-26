//! O que os extratores de Dark Souls têm em comum. Cada jogo lê os arquivos dele e entrega aqui as fases prontas, por uma `Fonte`; daqui saem o
//! mundo.json, os ícones e os azulejos do mapa.
pub mod cena;
mod dados;
pub mod desenho;
pub mod flver;
mod mapa;
pub mod nav;
pub mod pacote;
mod planta;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Mutex, atomic::{AtomicUsize, Ordering::Relaxed}};

pub use dados::figura;
pub use image::RgbaImage as Imagem;
pub fn recorta(i: &Imagem, x: u32, y: u32, w: u32, h: u32) -> Imagem { image::imageops::crop_imm(i, x, y, w, h).to_image() }
pub type R<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

pub struct Area { pub id: String, pub nome: String, /** A parte do jogo a que ela pertence. */ pub ato: String }
/// O que há numa fase. As posições já vêm no mapa: x para leste, y para o sul e a altura.
#[derive(Default)]
pub struct Fase { pub faces: Vec<nav::Face>, /** O que mostra por onde se passa: inimigos, objetos que fazem algo e tesouros. */ pub vivos: Vec<[f32; 3]>, pub tesouros: Vec<Tesouro>, pub lugares: Vec<Lugar> }
pub struct Tesouro { pub pos: [f32; 3], pub onde: Onde, pub ganhos: Vec<Ganho> }
#[derive(Clone, Copy)]
pub enum Onde { Chao, Bau, Inimigo }
impl Onde { pub fn bau(sim: bool) -> Self { if sim { Onde::Bau } else { Onde::Chao } } }
pub struct Ganho { pub item: String, pub qtd: u32, /** A marca que o jogo liga ao pegar. O item que ele repõe não tem: fica o número do lote, só para marcar à mão. */ pub marca: i32 }
/// Um ponto que não é item: fogueira, chefe, passagem.
pub struct Lugar { pub grupo: &'static str, pub pos: [f32; 3], pub marca: Option<i32>, pub nome: String, pub nota: Option<String> }
/// O que se lê da posição no jogo.
pub fn mundo(p: [f32; 3]) -> [f32; 3] { [p[0], -p[2], p[1]] }

pub trait Fonte: Sync {
    fn areas(&self) -> &[Area];
    fn fase(&self, i: usize) -> R<Fase>;
    fn cena(&self, i: usize) -> R<cena::Cena>;
    /// `n` nome, `g` grupo, `i` número do ícone, `r` e `d` as descrições curta e longa.
    fn item(&self, c: &str) -> Value;
    fn icone(&self, n: u64) -> R<image::RgbaImage>;
}

/// `<pasta do jogo> <saída> dados|mapa|tudo <idioma> [nitidez 1 a 4]`: `dados` grava mundo.json e os ícones; `mapa`, os azulejos e a lista de andares.
pub struct Pedido { pub pasta: std::path::PathBuf, pub saida: std::path::PathBuf, pub parte: String, pub idioma: String, pub nitidez: usize }
impl Pedido {
    pub fn ler(nome: &str) -> Pedido {
        let a: Vec<String> = std::env::args().collect();
        if a.len() < 5 { eprintln!("uso: {nome} <pasta do jogo> <saída> dados|mapa|tudo <idioma> [nitidez 1 a 4]"); std::process::exit(2); }
        Pedido { pasta: a[1].clone().into(), saida: a[2].clone().into(), parte: a[3].clone(), idioma: a[4].clone(), nitidez: a.get(5).and_then(|n| n.parse().ok()).unwrap_or(1).clamp(1, 4) }
    }
    pub fn do_mapa(&self) -> bool { ["dados", "mapa", "tudo"].contains(&self.parte.as_str()) }
}
/// Diz o erro e sai.
pub fn sai(r: R<()>) { if let Err(e) = r { eprintln!("{e}"); std::process::exit(1); } }

pub fn roda(j: &impl Fonte, p: &Pedido) -> R<()> {
    let t = std::time::Instant::now();
    let (saida, parte, nitidez): (&Path, &str, usize) = (&p.saida, &p.parte, p.nitidez);
    std::fs::create_dir_all(saida)?;
    let areas = j.areas();
    let (n, feitas) = (AtomicUsize::new(0), Mutex::new(vec![]));
    // O tracker lê daqui o andamento: quanto já foi, de 0 a 1, e a área em que está.
    let foi = Mutex::new((0f64, -1i32));
    let anda = |i: usize, quanto: f64| { let mut f = foi.lock().unwrap(); f.0 += quanto / areas.len() as f64; let mil = (f.0 * 1000.) as i32; if mil != f.1 { f.1 = mil; println!("@ {:.3} {}", f.0.min(1.), areas[i].nome); } };
    let uma = |i: usize| -> R<_> {
        anda(i, 0.);
        let p = planta::Planta::ler(j, i)?;
        anda(i, 0.2);
        let d = (parte != "mapa").then(|| dados::area(j, i, &p));
        let m = if parte != "dados" { Some(mapa::gravar(j, i, p, saida, nitidez, &|q| anda(i, 0.8 * q))?) } else { None };
        println!("{:.0?} {}", t.elapsed(), areas[i].id);
        Ok((d, m))
    };
    // Poucas de cada vez: cada área já usa todos os núcleos em quase tudo, e a memória de uma chega a 1 GB.
    std::thread::scope(|s| { for _ in 0..3 { s.spawn(|| loop { let i = n.fetch_add(1, Relaxed); if i >= areas.len() { break; } let r = uma(i); feitas.lock().unwrap().push((i, r)); }); } });
    let mut l = feitas.into_inner().unwrap();
    l.sort_by_key(|x| x.0);
    let (mut camadas, mut marcas, mut usados, mut andares) = (vec![], vec![], BTreeSet::new(), vec![]);
    for (i, r) in l {
        let (d, m) = r.map_err(|e| format!("{}: {e}", areas[i].id))?;
        if let Some((c, l, u)) = d { camadas.push(c); usados.extend(u); marcas.extend(l); }
        andares.extend(m);
    }
    if parte != "dados" { std::fs::write(saida.join("mapa/nitidez.txt"), nitidez.to_string())?; std::fs::write(saida.join("andares.json"), json!(andares).to_string())?; }
    if parte != "mapa" {
        let itens = dados::itens(j, &usados);
        println!("{:.0?} {} pontos, {} itens, sem ícone {}", t.elapsed(), marcas.len(), itens.len(), dados::icones(j, &itens, saida)?);
        std::fs::write(saida.join("mundo.json"), json!({ "camadas": camadas, "marcas": marcas, "itens": itens, "lojas": [], "missoes": [], "lugares": Map::new() }).to_string())?;
    }
    println!("{:.0?} pronto", t.elapsed());
    Ok(())
}
