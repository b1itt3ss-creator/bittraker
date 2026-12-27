//! Os textos do próprio jogo, no idioma pedido.
use red::{Loja, V};
use std::collections::HashMap;

pub struct Textos { por_numero: HashMap<u64, String>, por_nome: HashMap<String, u64> }
impl Textos {
    pub fn ler(l: &Loja, idioma: &str) -> Result<Textos, String> {
        let lingua = if idioma == "en" { "en-us" } else { "pt-br" };
        let mut t = Textos { por_numero: HashMap::new(), por_nome: HashMap::new() };
        for p in ["base", "ep1"] {
            let Ok(r) = l.recurso(&format!("{p}\\localization\\{lingua}\\onscreens\\onscreens_final.json")) else { if p == "base" { return Err("não achei os textos do jogo".into()) } else { continue } };
            for o in (0..r.quantos()).map(|i| r.obj(i)).filter(|o| o.classe() == "localizationPersistenceOnScreenEntries") {
                for e in o.g("entries").l() {
                    let (n, f, m) = (e.g("primaryKey").u(), e.g("femaleVariant").s(), e.g("maleVariant").s());
                    let s = e.g("secondaryKey").s();
                    if !s.is_empty() { t.por_nome.insert(s.into(), n); }
                    t.por_numero.insert(n, limpa(if f.is_empty() { m } else { f }));
                }
            }
        }
        Ok(t)
    }
    /// `LocKey#N`, um número ou o nome da chave.
    pub fn de(&self, v: &V) -> &str {
        let n = match v { V::Int(n) => *n, V::Texto(t) => match t.strip_prefix("LocKey#") { Some(n) => n.parse().unwrap_or(0), None => match self.por_nome.get(&**t) { Some(n) => *n, None => return "" } }, _ => return "" };
        self.por_numero.get(&n).map_or("", |s| s)
    }
    pub fn tudo(self) -> HashMap<u64, String> { self.por_numero }
}
/// Tira as marcas de formatação do jogo.
fn limpa(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut dentro = false;
    for c in s.chars() { match c { '<' => dentro = true, '>' if dentro => dentro = false, _ if !dentro => o.push(c), _ => {} } }
    o.replace("\\n", "\n").replace("[LF]", "\n").trim().to_string()
}
