//! As frases que explicam um ponto do mapa.
use crate::mundo::Marca;
use idioma::{tf, tr};

/// Como se consegue o que está no ponto.
pub fn como(m: &Marca) -> String {
    let q = m.q.as_str();
    match m.como.as_str() {
        "bau" => tr("Dentro de um baú").into(),
        "chao" => tr("No chão ou num corpo").into(),
        "inimigo" if q.is_empty() => tr("Derrubado por um inimigo").into(),
        "inimigo" => tf!("Derrubado por {}", q),
        "chefe" => tf!("Recompensa por vencer {}", q),
        "conversa" if q.is_empty() => tr("Dado por um personagem").into(),
        "conversa" => tf!("Com {}", q),
        "escaravelho" => tr("Derrubado por um escaravelho").into(),
        "evento" if q.is_empty() => tr("Aparece num evento desta área").into(),
        "evento" => tf!("Ligado a {}", q),
        _ => String::new(),
    }
}
pub fn ponto(m: &Marca, feito: bool) -> String {
    if !m.como.is_empty() { return format!("{}.", como(m)); }
    let x = m.x.unwrap_or(0.);
    let t = match (m.t.as_str(), feito) {
        ("estaca", _) => "Se você cair por perto, dá para voltar daqui em vez da última graça.",
        ("salto", _) => return format!("{}{}", tr("Montado no Torrente, pule aqui para subir de uma vez."), if x != 0. { format!(" {}", tr("Este começa selado.")) } else { String::new() }),
        ("portal", _) if !m.para.is_empty() => return tf!("Destino: {}.", m.para),
        ("portal", _) => "Leva para outro lugar do mapa.",
        ("elevador", _) => "Liga dois andares deste lugar.",
        ("parede", true) => "Você já abriu esta passagem.",
        ("parede", _) => "Esta parede não existe: bata nela para abrir a passagem.",
        ("selo", true) => "Já aberta.",
        ("selo", _) => return if x > 1. { tf!("Pede {} Chaves de Espada de Pedra para abrir.", x) } else { tr("Pede 1 Chave de Espada de Pedra para abrir.").into() },
        ("guia", true) => "Você já seguiu esta estátua.",
        ("guia", _) => "Toque nela e um espírito mostra o caminho.",
        ("mausoleu", _) => "Dentro dele dá para duplicar uma Lembrança. Antes é preciso fazê-lo parar.",
        ("telescopio", _) => "Mostra a região vista de cima.",
        ("invasor", true) => "Já vencido.",
        ("invasor", _) => "Ataca você nesta área. Alguns só aparecem conforme a missão.",
        ("gesto", true) => "Você já tem este gesto.",
        ("gesto", _) => "Um gesto para pegar aqui.",
        ("graca", true) => "Graça encontrada.",
        ("graca", _) => "Graça ainda não encontrada.",
        ("chefe", true) => "Vencido neste ciclo.",
        ("chefe", _) => "Ainda não vencido neste ciclo.",
        ("local", true) => "Lugar descoberto.",
        ("local", _) => "Lugar ainda não descoberto.",
        ("efigie", true) => "Efígie ativada.",
        ("efigie", _) => "Efígie ainda não ativada.",
        _ => return String::new(),
    };
    tr(t).into()
}
/// 12345 vira 12.345, ou 12,345 em inglês.
pub fn mil(n: usize) -> String {
    let t = n.to_string();
    let mut r = String::new();
    for (i, c) in t.chars().enumerate() { if i > 0 && (t.len() - i) % 3 == 0 { r.push(if idioma::ingles() { ',' } else { '.' }); } r.push(c); }
    r
}
pub fn preco(p: i64, moeda: i64) -> String {
    let m = match moeda { 1 => "Corações de Dragão", 2 => "Pó Estelar", 3 => "Lembrança ou fragmento", _ => "runas" };
    if p > 0 { format!("{} {}", mil(p as usize), tr(m)) } else if moeda != 0 { tr(m).into() } else { tr("De graça").into() }
}
/// Um dia a partir do instante em milissegundos: "28 de dez. de 2026" ou "Dec 28, 2026".
pub fn dia(ms: i64) -> String {
    static FUSO: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    let z = (ms / 1000 + FUSO.get_or_init(nucleo::sistema::fuso) * 60).div_euclid(86400) + 719468;
    let era = z.div_euclid(146097);
    let d = z.rem_euclid(146097);
    let ano = (d - d / 1460 + d / 36524 - d / 146096) / 365;
    let dd = d - (365 * ano + ano / 4 - ano / 100);
    let mp = (5 * dd + 2) / 153;
    let (dia, mes) = (dd - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let ano = ano + era * 400 + (mes <= 2) as i64;
    let k = mes as usize - 1;
    if idioma::ingles() { format!("{} {dia}, {ano}", ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][k]) } else { format!("{dia} de {}. de {ano}", ["jan", "fev", "mar", "abr", "mai", "jun", "jul", "ago", "set", "out", "nov", "dez"][k]) }
}
pub fn agora() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64) }
pub fn quando(ms: i64) -> String { match (agora() - ms) / 1000 { s if s < 60 => tr("agora há pouco").into(), s if s < 3600 => tf!("há {} min", s / 60), s if s < 86400 => tf!("há {} h", s / 3600), _ => format!("{}{}", tr("em "), dia(ms)) } }
#[cfg(test)]
mod testes { #[test] fn dias() { let f = nucleo::sistema::fuso() * 60_000; assert_eq!(super::dia(1798499561073 - f), "28 de dez. de 2026"); assert_eq!(super::dia(951782400000 - f), "29 de fev. de 2000"); } }
