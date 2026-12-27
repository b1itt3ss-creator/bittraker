//! Formatos da REDengine 4 (Cyberpunk 2077), só para leitura.
pub mod cr2w;
pub mod diario;
pub mod loja;
pub mod malha;
pub mod pacote;
pub mod save;
pub mod setor;
pub mod textura;
pub mod tweak;
pub use cr2w::{Recurso, V};
pub use loja::Loja;

/// FNV-1a de 64 bits: o nome que o jogo dá a arquivos, textos e referências.
pub fn fnv(s: &str) -> u64 { s.bytes().fold(0xcbf29ce484222325, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3)) }
/// FNV-1a de 32 bits: nomes de fatos no save.
pub fn fnv32(s: &str) -> u32 { s.bytes().fold(0x811c9dc5, |h, b| (h ^ b as u32).wrapping_mul(0x01000193)) }
pub fn u16le(b: &[u8], p: usize) -> u16 { b.get(p..p + 2).map_or(0, |x| u16::from_le_bytes(x.try_into().unwrap())) }
pub fn u32le(b: &[u8], p: usize) -> u32 { b.get(p..p + 4).map_or(0, |x| u32::from_le_bytes(x.try_into().unwrap())) }
pub fn u64le(b: &[u8], p: usize) -> u64 { b.get(p..p + 8).map_or(0, |x| u64::from_le_bytes(x.try_into().unwrap())) }
pub fn f32le(b: &[u8], p: usize) -> f32 { f32::from_bits(u32le(b, p)) }
