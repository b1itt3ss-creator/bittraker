//! `extrator-ds2 <pasta Game> <saída> dados|mapa|tudo <idioma> [nitidez 1 a 4]`: grava o que o Bittraker mostra do Dark Souls II.
mod area;
mod cena;
mod itens;
mod jogo;
mod msb;
mod nav;

fn main() { souls::sai(roda()) }
fn roda() -> jogo::R<()> {
    let p = souls::Pedido::ler("extrator-ds2");
    idioma::usa(p.idioma == "engus");
    souls::roda(&area::Ds2::abrir(jogo::Jogo::abrir(&p.pasta)?, &p.idioma)?, &p)
}
