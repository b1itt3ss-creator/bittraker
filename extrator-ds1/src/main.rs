//! `extrator-ds1 <pasta do jogo> <saída> dados|mapa|tudo <idioma> [nitidez 1 a 4]`: grava o que o Bittraker mostra do Dark Souls Remastered.
mod area;
mod cena;
mod itens;
mod jogo;
mod lugares;
mod msb;
mod nav;

fn main() { souls::sai(roda()) }
fn roda() -> jogo::R<()> {
    let p = souls::Pedido::ler("extrator-ds1");
    idioma::usa(p.idioma == "engus");
    souls::roda(&area::Ds1::abrir(jogo::Jogo::abrir(&p.pasta), &p.idioma)?, &p)
}
