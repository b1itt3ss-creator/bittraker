//! O que muda de jogo para jogo no mapa. Os dados ficam em `perfis/<jogo>.json`; as frases que dependem do ponto, em `frases.rs`.
use gpui::Rgba;
use idioma::tr;
use serde::Deserialize;
use std::collections::HashMap;

/// Uma folha do mapa: um mapa inteiro, uma região ou um setor.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Camada {
    pub id: String, pub n: String, /** Azulejos do nível mais fino comum: x e y do primeiro e do último. */ pub b: [f32; 4], /** A que parte da história ela pertence, e a ordem dentro dela. */ pub ato: String, pub o: Option<f32>, pub nivel: String, pub tex: String,
    /** Canto da folha no mundo do jogo, tamanho em pontos e metros por ponto, como o extrator os deu. */ pub x: f32, pub z: f32, pub w: f32, pub h: f32, pub passo: f32, /** Pontos do mapa por metro. */ #[serde(skip)] pub escala: f32, /** Pasta dos azulejos dela. */ #[serde(skip)] pub pasta: String, pub andares: serde_json::Value, pub chao: Option<Chao>,
}
/// O chão de cada andar, em quadrados de `l` metros: índice, andar e altura.
#[derive(Deserialize)]
pub struct Chao { pub l: f32, pub w: i64, pub v: Vec<i64> }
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
struct Cru {
    escala: f32, viagem: String, nome_viagem: String, falta_viagem: String, itens_de: usize, primeira: Option<String>, #[serde(default)] adapta: bool, #[serde(default)] inteiro: bool, andar_padrao: Option<i32>, papel: Option<String>, #[serde(default)] missoes: bool, #[serde(default)] nome_missoes: String, #[serde(default)] peso: Vec<[f32; 2]>,
    #[serde(rename = "TXT")] txt: HashMap<String, String>, #[serde(rename = "CAM", default)] cam: Vec<Camada>, #[serde(rename = "GRUPOS")] grupos: Vec<Grupo>, #[serde(rename = "LOCAIS", default)] locais: HashMap<String, Vec<i64>>,
    #[serde(rename = "COMO", default)] como: HashMap<String, [String; 2]>, #[serde(rename = "SOBRE", default)] sobre: HashMap<String, [String; 2]>, #[serde(rename = "SIMBOLO", default)] simbolo: HashMap<String, String>, #[serde(rename = "PESSOAS", default)] pessoas: Vec<String>,
}

pub struct Perfil {
    pub jogo: String, pub viagem: String, pub nome_viagem: String, pub falta_viagem: String, txt: HashMap<String, String>, pub cam: Vec<Camada>, pub grupos: Vec<Grupo>, pub cats: Vec<Cat>, /** Onde começam as categorias de itens. */ pub de_item: usize, /** A que abre primeiro na lista de itens. */ pub primeira: usize, num: HashMap<String, usize>, locais: HashMap<i64, usize>,
    /** As folhas e as categorias vêm do `mundo.json`: todos menos o Elden Ring. */ pub adapta: bool, /** Cada andar tem o desenho inteiro. Sem isto, o andar vai por cima do térreo. */ pub inteiro: bool, pub andar_padrao: Option<i32>, pub papel: Option<Rgba>, pub missoes: bool, pub nome_missoes: String, /** Espaço em MB e minutos de cada qualidade do mapa. */ pub peso: Vec<[f32; 2]>,
    /** Como se consegue: sem e com o nome de quem ou do quê. */ pub como: HashMap<String, [String; 2]>, /** O que dizer de um ponto por fazer e de um feito. */ pub sobre: HashMap<String, [String; 2]>, /** Desenho dos itens sem figura. */ pub simbolo: HashMap<String, String>, /** Pontos que são gente: o sinal deles não conta como feito. */ pub pessoas: Vec<String>,
}

pub fn cor(t: &str) -> Rgba { Rgba::try_from(t).unwrap_or(gpui::rgb(0x8ab4ff)) }
/// Os pontos da própria pessoa.
pub const MEU: &str = "meu";
const MASTRO: &str = "M6 21V4h12l-3 4 3 4H6";

impl Perfil {
    pub fn de(jogo: &str) -> Option<Self> {
        let c: Cru = serde_json::from_str(match jogo { "eldenring" => include_str!("../perfis/eldenring.json"), "baldursgate3" => include_str!("../perfis/baldursgate3.json"), "abioticfactor" => include_str!("../perfis/abioticfactor.json"), "cyberpunk2077" => include_str!("../perfis/cyberpunk2077.json"), "darksouls3" => include_str!("../perfis/darksouls3.json"), "darksouls2" => include_str!("../perfis/darksouls2.json"), "darksouls1" => include_str!("../perfis/darksouls1.json"), _ => return None }).expect("perfil do jogo");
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
        let mut cam = c.cam;
        for x in &mut cam { x.escala = c.escala; x.pasta = x.id.clone(); }
        Some(Perfil { jogo: jogo.into(), viagem: c.viagem, nome_viagem: c.nome_viagem, falta_viagem: c.falta_viagem, txt: c.txt, cam, primeira: c.primeira.and_then(|p| num.get(&p).copied()).unwrap_or(de_item), grupos, cats, de_item, num, locais, adapta: c.adapta, inteiro: c.inteiro, andar_padrao: c.andar_padrao, papel: c.papel.as_deref().map(cor), missoes: c.missoes, nome_missoes: c.nome_missoes, peso: c.peso, como: c.como, sobre: c.sobre, simbolo: c.simbolo, pessoas: c.pessoas })
    }
    pub fn cat(&self, id: &str) -> Option<usize> { self.num.get(id).copied() }
    pub fn local(&self, icone: i64) -> usize { self.locais.get(&icone).copied().or(self.cat("loc_marco")).unwrap_or(0) }
    pub fn txt(&self, k: &str) -> &str { self.txt.get(k).map_or("", |t| tr(t)) }
    /// Uma frase deste jogo, ou a de costume.
    pub fn txt_ou<'a>(&'a self, k: &str, padrao: &'a str) -> &'a str { let t = self.txt(k); if t.is_empty() { tr(padrao) } else { t } }
    /// A categoria é de itens.
    pub fn de_caixa(&self, k: usize) -> bool { k >= self.de_item && self.cats[k].id != MEU }
    /// Categorias que não têm como estar feitas: só o total delas interessa.
    pub fn so_conta(&self, k: usize) -> bool { let c = self.cats[k].id.as_str(); if self.adapta { ["npc", "loja", MEU].contains(&c) } else { !self.mede(k) } }
    /// A categoria tem pontos que o save marca.
    pub fn mede(&self, k: usize) -> bool { let c = self.cats[k].id.as_str(); if self.adapta { !["npc", "loja", MEU].contains(&c) } else { !["npc", "loja", MEU, "estaca", "salto", "portal", "elevador", "mausoleu", "telescopio", "monumento"].contains(&c) } }
}
