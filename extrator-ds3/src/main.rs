//! `extrator-ds3 <pasta Game> <saída> dados|mapa|tudo <idioma> [nitidez 1 a 4]`: grava o que o Bittraker mostra do Dark Souls III.
mod area;
mod bruto;
mod cena;
mod itens;
mod jogo;
mod msb;
mod nav;

fn main() { souls::sai(roda()) }
fn roda() -> jogo::R<()> {
    let p = souls::Pedido::ler("extrator-ds3");
    idioma::usa(p.idioma == "engus");
    let j = jogo::Jogo::abrir(&p.pasta)?;
    if !p.do_mapa() { return bruto::roda(&j, &p.saida, &p.parte, &p.idioma); }
    souls::roda(&area::Ds3::abrir(j, &p.idioma)?, &p)
}
