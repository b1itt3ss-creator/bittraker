/// Cada luta de chefe (o número da marca no mapa) e o contador de vitórias dela, das colunas 5 e 7 de `bossbattleparam`.
const CHEFES: [(u32, usize); 40] = [
    (211000081, 10), (114000081, 11), (119000086, 12), (123000081, 13), (123000086, 14), (117000081, 15), (117000091, 16), (132000081, 17),
    (221000086, 18), (131000081, 19), (131000086, 20), (118000081, 21), (116000081, 22), (116000086, 23), (119000081, 24), (134000081, 25),
    (125000081, 26), (133000081, 27), (110000086, 28), (115000081, 30), (110000081, 31), (210000081, 32), (221000096, 33), (221000091, 34),
    (224000081, 35), (127000081, 37), (224000086, 38), (403000081, 39), (221000081, 40), (114000096, 41), (116000091, 42), (535000081, 50),
    (536000081, 51), (537000081, 52), (535000096, 53), (535000091, 61), (536000086, 62), (536000091, 63), (537000086, 65), (537000091, 66),
];
/// Quantos contadores o jogo guarda, em palavras de 4 bytes.
const CONTADORES: usize = 256;
/// Os chefes vencidos ao menos uma vez. `b`: os contadores, como estão no save e na memória.
fn vencidos(b: &[u8]) -> Vec<u32> { CHEFES.iter().filter(|c| b.get(c.1 * 4..c.1 * 4 + 4).is_some_and(|n| i32::from_le_bytes(n.try_into().unwrap()) > 0)).map(|c| c.0).collect() }
