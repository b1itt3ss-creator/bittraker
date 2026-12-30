//! Os textos do Bittraker. O código é escrito em português; `en.json` tem o inglês de cada texto.
//! Na página, o que se traduz fica entre ⟦ e ⟧. Texto sem tradução aparece em português.
use std::collections::HashMap;
use std::fmt::Display;
use std::sync::{OnceLock, atomic::{AtomicBool, Ordering::Relaxed}};

static INGLES: AtomicBool = AtomicBool::new(false);
pub fn usa(ingles: bool) { INGLES.store(ingles, Relaxed) }
pub fn ingles() -> bool { INGLES.load(Relaxed) }
fn dicionario() -> &'static HashMap<String, String> {
    static D: OnceLock<HashMap<String, String>> = OnceLock::new();
    D.get_or_init(|| serde_json::from_str(include_str!("../en.json")).expect("idioma/en.json"))
}
/// O texto no idioma em uso.
pub fn tr(pt: &str) -> &str { if ingles() { dicionario().get(pt).map_or(pt, |t| t.as_str()) } else { pt } }
/// `tr` com valores no lugar de cada `{}`, na ordem. O inglês pode trocar a ordem com `{1}`, `{2}`…
pub fn preenche(pt: &str, valores: &[&dyn Display]) -> String {
    let (mut r, mut resto, mut n) = (String::new(), tr(pt), 0);
    while let Some((a, b)) = resto.split_once('{') {
        let Some((k, b)) = b.split_once('}') else { break };
        r += a;
        let i = k.parse::<usize>().map_or_else(|_| { n += 1; n - 1 }, |k| k - 1);
        if let Some(v) = valores.get(i) { r += &v.to_string(); }
        resto = b;
    }
    r + resto
}
#[macro_export]
macro_rules! tf { ($t:expr $(, $v:expr)* $(,)?) => { $crate::preenche($t, &[$(&$v),*]) } }
/// O apóstrofo do inglês (game's) fecharia o texto no meio do código da página: vira ’. Dentro de ${…} é código e fica como está.
fn curvo(t: &str) -> String {
    let (mut r, mut fundo, mut antes) = (String::with_capacity(t.len()), 0u32, ' ');
    for c in t.chars() {
        match c { '{' if fundo > 0 || antes == '$' => fundo += 1, '}' if fundo > 0 => fundo -= 1, _ => {} }
        r.push(if c == '\'' && fundo == 0 { '’' } else { c });
        antes = c;
    }
    r
}
/// Um arquivo da página, com cada ⟦texto⟧ no idioma em uso.
pub fn pagina(t: &str) -> String {
    let (mut r, mut resto) = (String::with_capacity(t.len()), t);
    while let Some((a, b)) = resto.split_once('⟦') {
        let Some((k, b)) = b.split_once('⟧') else { break };
        r += a; r += &curvo(tr(k));
        resto = b;
    }
    r + resto
}

#[cfg(test)]
mod testes {
    use super::*;
    /// Um teste só: o idioma vale para o programa inteiro.
    #[test]
    fn textos() {
        assert_eq!(tr("Mapa"), "Mapa");
        assert_eq!(tf!("Passo {} de {}", 1, 9), "Passo 1 de 9");
        usa(true);
        assert_eq!(tr("Mapa"), "Map");
        assert_eq!(tf!("Passo {} de {}", 1, 9), "Step 1 of 9");
        assert_eq!(pagina("<b>⟦Mapa⟧</b> ⟦não existe⟧"), "<b>Map</b> não existe");
        assert_eq!(curvo("the game's ${a?'in '+b:''} it's"), "the game’s ${a?'in '+b:''} it’s");
        // Tudo que está marcado na página e nos programas tem tradução, com os mesmos valores.
        let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut faltam = vec![];
        for d in ["launcher/src", "janela/src", "nucleo/src", "nucleo/src/leitores", "nucleo/src/sistema", "nucleo/src/abrir", "overlay/src", "extrator-bg3/src", "extrator-abf/src", "extrator-cp/src", "extrator-cp/src", "extrator-ds3/src", "extrator-ds2/src", "extrator-ds1/src"] {
            for f in std::fs::read_dir(raiz.join(d)).unwrap().flatten().filter(|f| f.path().is_file()) {
                let t = std::fs::read_to_string(f.path()).unwrap();
                let rs = f.path().extension().is_some_and(|e| e == "rs");
                let marcas: Vec<&str> = if rs { ["tr(\"", "tf!(\""].iter().flat_map(|m| t.split(m).skip(1).filter_map(|x| x.split_once('"').map(|x| x.0))).collect() } else { t.split('⟦').skip(1).filter_map(|x| x.split_once('⟧').map(|x| x.0)).collect() };
                for m in marcas { match dicionario().get(m) { None => faltam.push(format!("{}: {m}", f.path().display())), Some(e) if rs && e.matches('{').count() != m.matches('{').count() => faltam.push(format!("valores: {m}")), _ => {} } }
            }
        }
        let catalogo: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(raiz.join("jogos/catalogo.json")).unwrap()).unwrap();
        for j in &catalogo {
            for t in j["traz"].as_array().unwrap().iter().chain([&j["resumo"]]).filter_map(|t| t.as_str()) { if !dicionario().contains_key(t) { faltam.push(format!("catalogo.json: {t}")); } }
        }
        assert!(faltam.is_empty(), "sem tradução:\n{}", faltam.join("\n"));
    }
}
