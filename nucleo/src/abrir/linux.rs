//! Abrir pelo Bittraker ainda não funciona no Linux: falta pôr o overlay dentro do Proton e garantir o modo offline.
//! Enquanto isso, nada abre por aqui, para ninguém entrar online achando que está protegido.
use super::{Pedido, Status};
use idioma::tr;
pub fn shell(alvo: &str) { let _ = std::process::Command::new("xdg-open").arg(alvo).spawn(); }
pub fn ja_aberto(_: &Pedido) -> Option<u32> { None }
pub fn retomar(_: Pedido, _: u32, _: impl Fn(Status)) {}
pub fn jogar(p: Pedido, diz: impl Fn(Status)) { diz(Status { jogo: p.id, estado: "erro", texto: tr("Abrir o jogo por aqui ainda não funciona no Linux.").into() }) }
