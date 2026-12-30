//! O que muda de jogo para jogo no mapa. Os dados ficam em `perfis/<jogo>.json`; as frases que dependem do ponto, em `frases.rs`.
use gpui::Rgba;
use idioma::tr;
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize)]
pub struct Camada { pub id: String, pub n: String, /** Azulejos do nível mais grosso ao mais fino: x e y do primeiro e do último. */ pub b: [f32; 4] }
/// O desenho de uma categoria: um ícone do jogo ou um traço próprio. Sem nenhum, o ícone do primeiro item dela.
#[derive(Deserialize, Clone)]
#[serde(untagged)]
pub enum Desenho { Icone(u32), Traco(String) }
#[derive(Deserialize, Clone)]
pub struct Cat { pub id: String, pub n: String, pub um: String, pub off: bool, #[serde(default)] pub des: Option<Desenho>, #[serde(skip)] pub cor: Rgba }
#[derive(Deserialize)]
pub struct Grupo { pub n: String, cor: String, cats: Vec<Cat>, #[serde(skip)] pub tinta: Rgba, #[serde(skip)] pub tem: std::ops::Range<usize> }
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Cru { escala: f32, viagem: String, nome_viagem: String, falta_viagem: String, itens_de: usize, #[serde(rename = "TXT")] txt: HashMap<String, String>, #[serde(rename = "CAM")] cam: Vec<Camada>, #[serde(rename = "GRUPOS")] grupos: Vec<Grupo>, #[serde(rename = "LOCAIS")] locais: HashMap<String, Vec<i64>> }

pub struct Perfil { /** Pontos do mapa por metro. */ pub escala: f32, pub viagem: String, pub nome_viagem: String, pub falta_viagem: String, txt: HashMap<String, String>, pub cam: Vec<Camada>, pub grupos: Vec<Grupo>, pub cats: Vec<Cat>, /** Onde começam as categorias de itens. */ pub de_item: usize, num: HashMap<String, usize>, locais: HashMap<i64, usize> }

pub fn cor(t: &str) -> Rgba { Rgba::try_from(t).unwrap_or(gpui::rgb(0x8ab4ff)) }
/// Os pontos da própria pessoa.
pub const MEU: &str = "meu";
const MASTRO: &str = "M6 21V4h12l-3 4 3 4H6";

impl Perfil {
    pub fn de(jogo: &str) -> Option<Self> {
        let c: Cru = serde_json::from_str(match jogo { "eldenring" => include_str!("../perfis/eldenring.json"), _ => return None }).expect("perfil do jogo");
        let mut grupos = c.grupos;
        grupos.push(Grupo { n: "Seus".into(), cor: "#4aa3ff".into(), cats: vec![Cat { id: MEU.into(), n: "Meus pontos".into(), um: "Ponto seu".into(), off: false, des: Some(Desenho::Traco(MASTRO.into())), cor: Rgba::default() }], tinta: Rgba::default(), tem: 0..0 });
        let (mut cats, mut de_item): (Vec<Cat>, _) = (vec![], 0);
        for (k, g) in grupos.iter_mut().enumerate() {
            if k == c.itens_de { de_item = cats.len(); }
            g.tinta = cor(&g.cor);
            g.tem = cats.len()..cats.len() + g.cats.len();
            cats.extend(g.cats.drain(..).map(|c| Cat { cor: g.tinta, ..c }));
        }
        let num: HashMap<_, _> = cats.iter().enumerate().map(|(k, c)| (c.id.clone(), k)).collect();
        let locais = c.locais.iter().flat_map(|(g, l)| { let k = num[g]; l.iter().map(move |i| (*i, k)) }).collect();
        Some(Perfil { escala: c.escala, viagem: c.viagem, nome_viagem: c.nome_viagem, falta_viagem: c.falta_viagem, txt: c.txt, cam: c.cam, grupos, cats, de_item, num, locais })
    }
    pub fn cat(&self, id: &str) -> Option<usize> { self.num.get(id).copied() }
    pub fn local(&self, icone: i64) -> usize { self.locais.get(&icone).copied().or(self.cat("loc_marco")).unwrap_or(0) }
    pub fn txt(&self, k: &str) -> &str { self.txt.get(k).map_or("", |t| tr(t)) }
    /// Categorias que não têm como estar feitas: só o total delas interessa.
    pub fn so_conta(&self, k: usize) -> bool { ["npc", "loja", MEU, "estaca", "salto", "portal", "elevador", "mausoleu", "telescopio", "monumento"].contains(&self.cats[k].id.as_str()) }
}
