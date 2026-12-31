//! Leitores de save. Jogo novo com leitura automática: um arquivo aqui e uma linha em `leitor`.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
pub mod abioticfactor;
pub mod baldursgate3;
pub mod cyberpunk2077;
pub mod darksouls1;
pub mod darksouls2;
pub mod darksouls3;
pub mod eldenring;
pub use eldenring::Flags;

thread_local! {
    /// Um arquivo do save não abriu, provavelmente porque o jogo está gravando: quem pediu a leitura tenta de novo.
    pub static PELA_METADE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// De que jogo vieram as flags e os itens lidos.
#[derive(Default, Clone, Copy, PartialEq)]
pub enum Jogo { #[default] EldenRing, DarkSouls3, DarkSouls2, DarkSouls1 }
impl Jogo {
    pub fn de(id: &str) -> Self { match id { "darksouls3" => Self::DarkSouls3, "darksouls2" => Self::DarkSouls2, "darksouls1" => Self::DarkSouls1, _ => Self::EldenRing } }
    /// O overlay conta também o progresso, sem esperar o save?
    pub fn ao_vivo(self) -> bool { self.bloco() != 0 }
    /// Quantos bytes tem cada bloco de marcas que o overlay manda. No II cada marca é um número.
    pub fn bloco(self) -> usize { match self { Self::EldenRing => 125, Self::DarkSouls3 => 128, Self::DarkSouls1 => 64, Self::DarkSouls2 => 4 } }
}

/// Diz se o save confirma um sinal como `q:<missão>`. `nivel` é onde o objeto mora, nos jogos que guardam cada nível à parte.
pub trait Responde: Send + Sync { fn tem(&self, chave: &str, nivel: &str) -> bool; }

/// Um personagem (ou perfil) do save, já no formato que o tracker entende.
#[derive(Default, Clone)]
pub struct Personagem {
    pub chave: String, pub nome: String, pub nivel: u32, pub segundos: u32,
    /// Ciclo de NG+. Mudou o ciclo, os passos de quest recomeçam.
    pub ciclo: u32,
    /// Chave em `lugares` do jogo.json, da mais específica para a mais geral.
    pub lugar: Vec<String>,
    /// Quando este foi salvo, se o save disser. O mais recente abre primeiro.
    pub recente: u64,
    /// `[mapa, posição]`, no formato que a página do mapa entende para este jogo.
    pub onde: Option<serde_json::Value>,
    /// Itens no inventário, no formato tipo+id usado no jogo.json (ex.: "w2140000").
    pub itens: Vec<String>,
    pub flags: Flags,
    /// Quantidades citadas em `precisa` no jogo.json.
    pub mochila: BTreeMap<&'static str, u32>,
    /// Contadores que o próprio jogo mantém, por tipo de coleção.
    pub contadores: BTreeMap<&'static str, u32>,
    /// Jogos sem flags numeradas: responde a sinais com nome (ver `chaves` no mundo.json).
    pub sinais: Option<Arc<dyn Responde>>,
    /// Conquistas cumpridas nesta campanha, quando o save sabe. A Steam pode não ter registrado.
    pub campanha: Option<Vec<String>>,
    /// Conquistas com contagem: feito e meta.
    pub metas: BTreeMap<String, [u32; 2]>,
    /// Conquistas que esta campanha já não pode mais dar.
    pub perdidas: Vec<String>,
}
#[derive(Clone, Copy)]
pub struct Leitor { pub achar: fn() -> Result<PathBuf, String>, pub ler: fn(&Path) -> Result<Vec<Personagem>, String>, pub conta: fn(&Path) -> Option<u32>, /** Arquivo que muda quando o jogo salva. */ pub recente: fn(&Path) -> Option<PathBuf> }
/// Nos jogos de sinais, o que o overlay leu da memória, junto do save da mesma campanha. O jogo aberto manda no que ele diz; o resto é do save.
pub fn vivo(nome: &str) -> Option<fn(&[u8]) -> Option<Personagem>> { match nome { "cyberpunk2077" => Some(cyberpunk2077::vivo), "abioticfactor" => Some(abioticfactor::vivo), "baldursgate3" => Some(baldursgate3::vivo), _ => None } }

pub fn leitor(nome: &str) -> Option<Leitor> {
    match nome { "eldenring" => Some(Leitor { achar: eldenring::achar, ler: eldenring::ler, conta: eldenring::conta, recente: |f| Some(f.into()) }),
        "darksouls3" => Some(Leitor { achar: darksouls3::achar, ler: darksouls3::ler, conta: darksouls3::conta, recente: |f| Some(f.into()) }),
        "darksouls1" => Some(Leitor { achar: darksouls1::achar, ler: darksouls1::ler, conta: darksouls1::conta, recente: |f| Some(f.into()) }),
        "darksouls2" => Some(Leitor { achar: darksouls2::achar, ler: darksouls2::ler, conta: darksouls3::conta, recente: |f| Some(f.into()) }),
        "baldursgate3" => Some(Leitor { achar: baldursgate3::achar, ler: baldursgate3::ler, conta: |_| None, recente: baldursgate3::recente }),
        "abioticfactor" => Some(Leitor { achar: abioticfactor::achar, ler: abioticfactor::ler, conta: abioticfactor::conta, recente: abioticfactor::recente }),
        "cyberpunk2077" => Some(Leitor { achar: cyberpunk2077::achar, ler: cyberpunk2077::ler, conta: |_| None, recente: cyberpunk2077::recente }), _ => None }
}
