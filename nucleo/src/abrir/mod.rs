//! Abre o jogo e acompanha enquanto ele roda.
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;
#[cfg(not(windows))]
pub mod cerca;
#[cfg(not(windows))]
mod linux;
#[cfg(not(windows))]
pub use linux::*;

pub struct Pedido {
    pub id: String, pub appid: u32, pub exe: PathBuf, pub bloqueia: Vec<String>, pub overlay: Option<PathBuf>, /** "dx11" ou "dx12". */ pub api: String,
    /** O que dizer com o jogo aberto e quando o overlay aparecer. */ pub aberto: String, pub dica: String,
    pub dados_overlay: PathBuf, pub root: PathBuf, /** Sem anti-cheat para desligar: o jogo só roda depois de a rede dele ser fechada. */ pub offline: bool,
}
#[derive(Clone, Serialize)]
pub struct Status { pub jogo: String, pub estado: &'static str, pub texto: String }

/// Programas, DLLs e configurações na pasta do jogo que não vieram com ele.
pub fn estranhos(dir: &Path, originais: &[serde_json::Value]) -> Vec<String> {
    let mut v: Vec<_> = fs::read_dir(dir).into_iter().flatten().flatten().map(|f| f.file_name().to_string_lossy().into_owned())
        .filter(|n| [".dll", ".exe", ".asi", ".ini", ".toml", ".txt", ".json"].iter().any(|e| n.to_lowercase().ends_with(e)))
        .filter(|n| !originais.iter().any(|o| o.as_str().is_some_and(|o| o.eq_ignore_ascii_case(n)))).collect();
    v.sort();
    v
}
