//! O que muda de um sistema para outro. O resto do núcleo só fala com o sistema por aqui; cada arquivo oferece as mesmas funções.
#[cfg(windows)]
#[path = "windows.rs"]
mod aqui;
#[cfg(not(windows))]
#[path = "linux.rs"]
mod aqui;
pub use aqui::*;

/// As pastas do usuário em que os jogos guardam os saves.
#[derive(Clone, Copy)]
pub enum Pasta { /** AppData\Local */ Local, /** AppData\Roaming */ Roaming, Documentos, /** Saved Games */ Salvos }
