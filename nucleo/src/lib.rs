//! Tudo do Bittraker que não é janela. O que só existe num sistema fica em `sistema/` e `abrir/`.
pub mod abrir;
pub mod app;
pub mod atualizador;
#[cfg(windows)]
pub mod bordas;
/// A janela sem bordas do Dark Souls II é trabalho do Proton: aqui não há o que fazer.
#[cfg(not(windows))]
pub mod bordas { pub fn liga(_: bool) {} pub fn acompanha(_: std::path::PathBuf) {} }
pub mod leitores;
pub mod modulos;
pub mod mundo;
pub mod sistema;
pub mod steam;
pub mod tracker;
