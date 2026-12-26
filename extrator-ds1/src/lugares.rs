//! O que o jogo não diz por escrito: o nome de cada fogueira e quem é cada pessoa. O lugar delas vem da fase.
use idioma::tr;

/// O número da fogueira na fase e o nome. O jogo só dá nome à área; quando há mais de uma, vai uma referência.
pub fn fogueira(n: i32) -> Option<&'static str> {
    Some(match n {
        1001960 => tr("Profundezas, sala trancada"), 1011962 => tr("Burgo dos Mortos-vivos"), 1011964 => tr("Paróquia, acima do ferreiro Andre"), 1011961 => tr("Altar da Luz Solar"), 1021960 => tr("Santuário do Elo de Fogo"), 1101960 => tr("Mundo da Pintura"),
        1201961 => tr("Jardim da Raiz Negra, atrás da parede falsa"), 1601961 => tr("Depressão da Raiz Negra"),
        1211963 => tr("Jardim do Santuário"), 1211961 => tr("Santuário de Oolacile"), 1211962 => tr("Município de Oolacile"), 1211964 => tr("Calabouço Municipal de Oolacile"), 1211950 => tr("Voragem do Abismo, depois de Manus"),
        1301960 => tr("Catacumbas, começo"), 1301961 => tr("Catacumbas, atrás da parede falsa"), 1301962 => tr("Catacumbas, ferreiro Vamos"),
        1311961 => tr("Tumba dos Gigantes, parte alta"), 1311960 => tr("Tumba dos Gigantes, parte baixa"), 1311950 => tr("Altar do Lorde das Tumbas"),
        1321962 => tr("O Grande Algar"), 1321961 => tr("Lago das Cinzas, descida da árvore"), 1321960 => tr("Dragão de Pedra"),
        1401962 => tr("Cidade das Moléstias, parte alta"), 1401961 => tr("Cidade das Moléstias, pântano"), 1401960 => tr("Filha do Caos"),
        1411961 => tr("Ruínas do Demônio, entrada"), 1411962 => tr("Ruínas do Demônio, escadaria"), 1411963 => tr("Ruínas do Demônio, antes do Demônio-centopéia"), 1411964 => tr("Izalith Perdida, poços de lava"), 1411960 => tr("Izalith Perdida, atrás da parede falsa"), 1411950 => tr("Izalith Perdida, depois do Berço do Caos"),
        1501961 => tr("Fortaleza de Sen, topo"), 1511960 => tr("Anor Londo, chegada"), 1511961 => tr("Anor Londo, sala da lareira"), 1511950 => tr("Câmara da Princesa"), 1511962 => tr("Tumba da Lua Negra"),
        1601950 => tr("O Abismo"), 1701960 => tr("Biblioteca do Duque, começo"), 1701961 => tr("Biblioteca do Duque, cela da torre"), 1701962 => tr("Biblioteca do Duque, sacada"), 1701950 => tr("Caverna de Cristal, depois de Seath"),
        1801960 => tr("Fornalha da Primeira Chama"), 1811960 => tr("Asilo, pátio"), 1811961 => tr("Asilo, parte interna"),
        _ => return None,
    })
}
/// Quem é a pessoa, o grupo dela na página e quando ela está ali, se não for desde o começo.
pub fn pessoa(n: i32) -> Option<(&'static str, String, Option<&'static str>)> {
    let (g, nome, nota) = match n {
        6190 => ("loja", tr("Andre de Astora, ferreiro"), None),
        6200 => ("loja", tr("Vamos, ferreiro"), None),
        6210 => ("loja", tr("Ferreiro gigante"), None),
        6220 => ("loja", tr("Rickert, ferreiro mágico"), None),
        6230 => ("loja", tr("Mercador morto-vivo"), None),
        6240 => ("loja", tr("Mercadora morta-viva"), None),
        6250 => ("loja", tr("Mercador desiludido"), None),
        6260 => ("loja", tr("Domhnall de Zena"), None),
        6261 => ("loja", tr("Domhnall de Zena"), Some(tr("Depois que o Dragão Abocanhante morre."))),
        6130 => ("loja", tr("Laurentius, piromante"), Some(tr("Preso num barril até você soltar."))),
        6131 => ("loja", tr("Laurentius, piromante"), Some(tr("Depois de solto nas Profundezas."))),
        6040 => ("loja", tr("Griggs, feiticeiro"), Some(tr("Trancado: precisa da Chave de residência."))),
        6041 => ("loja", tr("Griggs, feiticeiro"), Some(tr("Depois de solto no Burgo."))),
        6030 => ("loja", tr("Logan do Grande Chapéu"), Some(tr("Preso numa jaula."))),
        6031 => ("loja", tr("Logan do Grande Chapéu"), Some(tr("Depois de solto na Fortaleza de Sen."))),
        6032 => ("loja", tr("Logan do Grande Chapéu"), Some(tr("Preso de novo, depois de ensinar tudo no Santuário."))),
        6170 => ("loja", tr("Quelana de Izalith"), Some(tr("Só aparece com a Chama Piromântica em +10 ou mais."))),
        6160 => ("loja", tr("Eingyi, piromante"), None),
        6050 => ("loja", tr("Dusk de Oolacile"), Some(tr("Presa num golem de cristal dourado."))),
        6700 => ("pessoa", tr("Dusk de Oolacile"), Some(tr("Depois de Manus."))),
        6180 => ("loja", tr("Ingward"), None),
        6181 => ("loja", tr("Ingward"), Some(tr("Depois dos Quatro Reis."))),
        6311 => ("loja", tr("Shiva do Leste"), Some(tr("Só para quem está no pacto da Floresta."))),
        6370 => ("loja", tr("Oswald de Carim, perdoador"), Some(tr("Depois das Gárgulas do Sino."))),
        6080 => ("loja", tr("Petrus de Thorolund"), None),
        6070 => ("pessoa", tr("Rhea de Thorolund"), None),
        6071 => ("pessoa", tr("Rhea de Thorolund"), Some(tr("No fundo do poço, com os companheiros dela."))),
        6072 => ("loja", tr("Rhea de Thorolund"), Some(tr("Depois de salva na Tumba dos Gigantes."))),
        6320 | 6321 => ("pessoa", tr("Patches"), None),
        6322 => ("loja", tr("Patches"), Some(tr("Depois de encontrado na Tumba dos Gigantes."))),
        6300 => ("pessoa", tr("Lautrec de Carim"), Some(tr("Trancado: precisa da Chave-mestra ou da chave dali."))),
        6301 => ("pessoa", tr("Lautrec de Carim"), Some(tr("Depois de solto na Paróquia."))),
        6001 | 6003 | 6002 | 6004 => ("pessoa", tr("Solaire de Astora"), None),
        6280 | 6283 | 6287 | 6282 | 6286 => ("pessoa", tr("Siegmeyer de Catarina"), None),
        6291 | 6292 | 6290 => ("pessoa", tr("Sieglinde de Catarina"), None),
        6330 => ("pessoa", tr("Frampt"), Some(tr("Depois dos dois sinos."))),
        6720 => ("loja", tr("Gough Olho de Falcão"), None),
        6750 => ("loja", tr("Elizabeth"), None),
        6740 => ("loja", tr("Chester"), None),
        6730 => ("pessoa", tr("Ciaran"), Some(tr("Depois de Artorias."))),
        6380 => ("lider", tr("Alvina: Caçador da Floresta"), None),
        1510600 => ("lider", tr("Gwynevere: Guarda da Princesa"), None),
        1400700 => ("lider", tr("Filha do Caos: Servo do Caos"), None),
        1320800 => ("lider", tr("Dragão de Pedra: Caminho do Dragão"), None),
        6340 => ("lider", tr("Kaathe: Aparição Negra"), Some(tr("Só se a Urna do Lorde ainda não foi entregue ao Frampt."))),
        _ => return None,
    };
    Some((g, nome.to_string(), nota))
}
