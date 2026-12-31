<p align="center">
  <img src="docs/img/capa.jpg" alt="Bittraker: o que falta para a platina, marcado no mapa do próprio jogo" width="100%">
</p>

<p align="center">
  <a href="https://github.com/madebybit/bittraker/releases/latest"><img alt="Versão" src="https://img.shields.io/github/v/release/madebybit/bittraker?style=for-the-badge&label=vers%C3%A3o&color=e0a03c&labelColor=0b0b0e"></a>
  <img alt="Windows 10 e 11" src="https://img.shields.io/badge/Windows-10%20e%2011-e0a03c?style=for-the-badge&labelColor=0b0b0e">
  <img alt="Feito em Rust" src="https://img.shields.io/badge/feito%20em-Rust-e0a03c?style=for-the-badge&labelColor=0b0b0e">
  <a href="LICENSE"><img alt="Licença GPL-3.0" src="https://img.shields.io/badge/licen%C3%A7a-GPL--3.0-e0a03c?style=for-the-badge&labelColor=0b0b0e"></a>
</p>

<h3 align="center">
  <a href="https://github.com/madebybit/bittraker/releases/latest/download/Bittraker.zip">Baixar o Bittraker</a>
</h3>

<p align="center"><a href="README.md">English</a> · <b>Português</b></p>

> [!WARNING]
> **O Bittraker está em beta e incompleto.** Ainda faltam muitas funções, e o que já existe pode ter erros ou mudar de uma versão para outra. Achou um problema? Abra uma [issue](https://github.com/madebybit/bittraker/issues).

Funciona com **Elden Ring**, **Dark Souls Remastered**, **Dark Souls II**, **Dark Souls III**, **Baldur's Gate 3**, **Cyberpunk 2077** e **Abiotic Factor**.

O Bittraker lê o seu save, descobre quais conquistas da Steam faltam e mostra o caminho até elas. Quando você aperta **Jogar** nele, o que falta aparece **dentro do jogo**: no mapa, no minimapa e num aviso com o próximo passo.

- **Lê o save sozinho.** Item pego, chefe vencido e missão feita se marcam sem você fazer nada.
- **Usa o mapa do próprio jogo.** Nada de segunda tela: os pinos ficam em cima do mapa que você já abre. Onde o jogo não tem um, como no Dark Souls, o Bittraker desenha.
- **Não mexe no jogo.** Nada é gravado na pasta dele nem no save. Aberto pela Steam, é o jogo original.
- **Instala só o que você joga.** Cada jogo é um módulo de cerca de 1 MB.
- **Se atualiza sozinho.** O programa e os jogos instalados acompanham a última versão daqui.
- **Fala português e inglês.** Segue o idioma do seu Windows, e dá para trocar quando quiser.

## É seguro?

**Dá ban?** O Bittraker foi feito para manter você longe disso, mas é um projeto independente e ninguém pode prometer isso em nome de um estúdio.

- **Elden Ring** abre offline, sem o Easy Anti-Cheat. Se o anti-cheat aparecer, o Bittraker fecha o jogo.
- **Dark Souls I, II e III** abrem com a rede do jogo fechada.
- **Baldur's Gate 3, Cyberpunk 2077 e Abiotic Factor** abrem normalmente. A instalação deles não traz anti-cheat.
- **Para jogar online**, feche o jogo e abra pela Steam. Nada é gravado na pasta dele, então é o jogo original. Se houver um mod esquecido ali, o Bittraker avisa.

**É vírus?** Não, e você não precisa acreditar só na minha palavra: o código está todo aqui, e dá para [compilar você mesmo](docs/DESENVOLVIMENTO.md). O Windows pode avisar que o editor é desconhecido porque o programa não tem assinatura digital. Alguns antivírus também desconfiam, porque o overlay é uma DLL carregada no jogo aberto. Baixe só por esta página.

**E o meu save?** Ele só é lido, nunca alterado.

## Um mapa para Dark Souls I, II e III

![Os mapas que o Bittraker desenha: Santuário do Elo de Fogo no Dark Souls Remastered, Majula no Dark Souls II e o Cemitério das Cinzas no Dark Souls III](docs/img/souls.jpg)

Nenhum dos três tem mapa. O Bittraker monta um a partir das próprias fases do jogo, no seu PC: cada área vista de cima, separada por andar, com o chão, as paredes e as escadas de verdade.

| | Dark Souls Remastered | Dark Souls II: Scholar of the First Sin | Dark Souls III |
|---|---|---|---|
| Áreas | 17 | 26 | 20 |
| Pontos | 572 | 1.080 | 929 |
| No mapa | fogueiras, chefes, itens, lojas e personagens | fogueiras, chefes e itens | fogueiras e itens |

- **Dentro do jogo.** O `M` abre o mapa com o jogo rodando. O marcador azul é você, e o facho mostra para onde a câmera olha.
- **Um passo para cada conquista.** De que fogueira sair, por onde passar e onde fica a entrada. Uma marca verde fica no lugar, com a distância.
- **O que já foi se marca sozinho.** Fogueiras acesas, itens pegos e chefes vencidos saem da lista na hora, sem esperar o save.
- **Sempre offline.** O Bittraker fecha a rede do jogo antes de ele começar.
- **Janela sem bordas** nas opções de vídeo do Dark Souls II e do III, que os jogos não têm.

![A Floresta dos Gigantes Caídos no mapa dentro do jogo, com o menu de categorias](docs/img/souls-mapa.jpg)

O mapa é opcional. Clique em **Compilar mapa** e escolha a qualidade: no Dark Souls III, de 1x (30 MB, cerca de um minuto) a 4x (310 MB, cerca de 4 minutos). É só uma vez.

## Dentro do jogo

### Elden Ring

![O mapa do Elden Ring com os pinos do Bittraker, o painel de categorias e a ficha de um item](docs/img/er-no-jogo.jpg)

Abra o mapa e os pinos já estão lá, nas três camadas: superfície, subterrâneo e Terra das Sombras. Ponha a mira num deles para ver o que é, como pegar, a que distância está e qual a graça mais perto. O painel da esquerda liga e desliga cada categoria.

Fora do mapa, um ponto verde na bússola do jogo aponta para a etapa atual do passo, com a distância. O painel do canto diz com quem falar ou aonde ir agora, avisa o que precisa vir antes e se a missão ainda dá para fazer neste ciclo.

### Baldur's Gate 3

![O mapa do Baldur's Gate 3 com o menu de categorias do Bittraker](docs/img/bg3-no-jogo.jpg)

Os pontos aparecem no mapa grande e no minimapa. Se o próximo passo estiver fora da vista, uma seta na borda aponta para ele.

### Abiotic Factor

O jogo não tem mapa, então o Bittraker desenha um a partir das próprias fases, visto de cima e separado por andar. `M` abre e fecha. Fora dele, uma marca verde aparece no lugar do passo, com a distância; se o passo está em outro setor, ela leva ao portal certo.

### Cyberpunk 2077

O mapa é a própria Night City, fotografada de cima a partir do modelo 3D que o jogo usa no mapa dele. Dentro do jogo, os pontos e o menu de categorias aparecem no mapa do próprio jogo (`M`). Fora dele, uma marca verde aparece no lugar do passo, com a distância.

## Jogos com suporte

| | Elden Ring | Baldur's Gate 3 | Cyberpunk 2077 | Abiotic Factor | Dark Souls III | Dark Souls II | Dark Souls Remastered |
|---|---|---|---|---|---|---|---|
| Conquistas | 42 | 54 | 57 | 53 | 43 | 38 | 41 |
| Pontos no mapa | 6.194 | 7.753, em 124 regiões | quase 19 mil, em Night City e Dogtown | 16.878, em 35 setores e mundos | 929, em 20 áreas | 1.080, em 26 áreas | 572, em 17 áreas |
| Rota | 68 passos, do Castelo Morne aos três finais | 97 passos, do prólogo ao ato 3 | 124 passos, do assalto a todos os finais, com Phantom Liberty | 115 passos, da chegada ao fim da história e às coleções | 42 passos, do primeiro chefe aos três finais e às coleções | 37 passos, da primeira morte às coleções | 40 passos, da primeira fogueira aos dois finais e às coleções |
| Também tem | itens, coleções, ficha de cada ponto | itens, missões, lojas, chefes, companheiros | armas icônicas, veículos, roupas, cacos, diário | itens, receitas, compêndio, e-mails, peixes, trocas | itens, fogueiras, ficha de cada ponto | itens, fogueiras, chefes | itens, fogueiras, chefes, lojas e personagens |
| Overlay | DirectX 12 | DirectX 11 | DirectX 12 | DirectX 12 | DirectX 11 | DirectX 11 | DirectX 11 |
| Progresso | na hora, com o jogo aberto pelo Bittraker | na hora, com o jogo aberto pelo Bittraker | na hora, com o jogo aberto pelo Bittraker | na hora, com o jogo aberto pelo Bittraker | na hora, com o jogo aberto pelo Bittraker | na hora, com o jogo aberto pelo Bittraker | na hora, com o jogo aberto pelo Bittraker |
| Como abre | offline, sem o Easy Anti-Cheat | direto, sem o launcher da Larian | direto, sem o launcher da CD Projekt | direto | offline: o Bittraker fecha a rede do jogo | offline: o Bittraker fecha a rede do jogo | offline: o Bittraker fecha a rede do jogo |

A linha "Progresso" vale para fogueiras, chefes, itens e baús. O save continua valendo para o que não é lido na hora, como os passos do diário no Baldur's Gate 3 e os botões, elevadores e conquistas no Abiotic Factor.

## A biblioteca

<img src="docs/img/biblioteca.jpg" alt="A biblioteca: Elden Ring instalado, em cores, e Baldur's Gate 3 em cinza, com o botão Instalar" width="760">

Em cores, o que está instalado no Bittraker; em cinza, o que ainda não está. **Instalar** baixa o módulo e monta o mapa e os ícones a partir do jogo que está no seu PC, em um ou dois minutos. **Remover** libera o espaço e guarda suas marcações, para o caso de você voltar.

## Atualizações

Ao abrir, e a cada 6 horas com a janela aberta, o Bittraker procura a versão nova aqui no GitHub e baixa em segundo plano. Quando ela está pronta, aparece o botão **Atualizar** no alto da janela. Se você não clicar, ela entra na próxima vez que o programa abrir. Nada é trocado enquanto você joga.

Cada jogo tem a própria versão, que aparece ao lado do nome na biblioteca. Quando a correção é só num jogo, o Bittraker baixa só ele, sozinho e sem reabrir.

Suas marcações, anotações e cores ficam como estão. Se a troca falhar, a versão anterior volta ao lugar.

## Na janela

| | |
|---|---|
| ![Mapa interativo do Elden Ring](docs/img/er-mapa.jpg) | ![Mapa de Rivington no Baldur's Gate 3](docs/img/bg3-mapa.jpg) |
| **Mapa** com filtros, busca, regiões e pontos seus, com anotação | **Andares e regiões** separados, como no jogo |
| ![Lista de itens](docs/img/er-itens.jpg) | ![Painel de personalizar cores](docs/img/cores.jpg) |
| **Itens** por categoria: o que você tem e o que falta | **Cores** do seu jeito: paletas prontas, vidro, textos e as suas |

São quatro layouts, em claro ou escuro:

<p align="center"><img src="docs/img/layouts.svg" alt="Os layouts Palco, Moldura, Lateral e Mural, e o modo claro, um depois do outro" width="860"></p>

## Como instalar

1. Baixe o [`Bittraker.zip`](https://github.com/madebybit/bittraker/releases/latest/download/Bittraker.zip) e extraia numa pasta sua. Evite `Arquivos de Programas`: ele guarda os dados ao lado do programa.
2. Abra o `Bittraker.exe`. A biblioteca aparece na primeira vez.
3. Clique em **Instalar** nos jogos que você tem na Steam.
4. Aperte **Jogar**. O overlay só existe quando o jogo é aberto por aqui. A seta ao lado do botão liga e desliga o mapa interativo, os passos e, no Dark Souls II e no III, a janela sem bordas.

Você precisa de Windows 10 ou 11 de 64 bits e da Steam com o jogo instalado.

Num Windows em português, o Bittraker abre em português; em qualquer outro, em inglês. Para trocar, aperte `Ctrl+T` e escolha o idioma no fim do painel.

> [!NOTE]
> O programa não tem assinatura digital, então o Windows pode avisar que o editor é desconhecido. O overlay é uma DLL carregada no jogo, e alguns antivírus desconfiam disso. O código está todo aqui para conferir ou [compilar você mesmo](docs/DESENVOLVIMENTO.md).

## Atalhos

| No Bittraker | |
|---|---|
| `Ctrl+B` | Biblioteca |
| `Ctrl+K` | Buscar passo, conquista, item ou visual |
| `Ctrl+T` | Mudar o visual e o idioma |
| `Ctrl+R` | Reportar um problema |

| No Elden Ring | Teclado | Controle |
|---|---|---|
| Achar o próximo passo no mapa; de novo, as outras etapas dele (com quem falar, aonde ir) | `F7`, depois abra o mapa | `R3` + `↓` |
| Passo anterior e próximo | `F9` e `F10` | `R3` + `←` e `→` |
| Tamanho do overlay: linha curta, painel, só o ponto na bússola, nada | `F8` | `R3` + `↑` |
| No mapa, ir de um ponto dentro de uma masmorra até a entrada dela | clique no pino | `A` no pino |
| Voltar da entrada para o ponto | `F8` | `R3` + `↑` |
| Categorias, com o mapa aberto | `Tab` | `L3` |
| Marcar como feito o ponto sob a mira | `V` | primeira linha do painel |

| No Baldur's Gate 3 | |
|---|---|
| `End` | O que marcar: tudo, só o passo, nada |
| `Delete` e `Shift+Delete` | Próximo passo e anterior |
| `Insert` | Tamanho do overlay; no mapa grande, recolhe o menu |

| No Cyberpunk 2077 | |
|---|---|
| `M` | Abre o mapa do jogo, com os pontos e o menu de categorias |
| `Delete` e `Shift+Delete` | Próximo passo e passo anterior |
| `Insert` | Tamanho do overlay; no mapa, recolhe o menu |

| No Abiotic Factor | |
|---|---|
| `M` | Abre e fecha o mapa |
| `Delete` e `Shift+Delete` | Próximo passo e anterior |
| `Insert` | Tamanho do overlay; no mapa, recolhe o menu |

## Perguntas

<details>
<summary><b>Ele desbloqueia conquistas por mim?</b></summary>

Não. Ele mostra o que falta e onde está. Quem libera a conquista é o jogo, quando você cumpre o que ela pede.
</details>

<details>
<summary><b>Funciona com controle?</b></summary>

No Elden Ring, sim. No Baldur's Gate 3, no Cyberpunk 2077 e no Abiotic Factor os atalhos do overlay são só no teclado e no mouse.
</details>

<details>
<summary><b>Meus dados vão para algum lugar?</b></summary>

Não. O programa usa a internet para procurar e baixar versões e módulos aqui no GitHub, e para mostrar os ícones das conquistas e as capas que vêm da Steam.
</details>

<details>
<summary><b>Dá para pedir outro jogo?</b></summary>

Dá: abra uma [issue](https://github.com/madebybit/bittraker/issues). Cada jogo exige um leitor de save e um de mapa, por isso só entra na biblioteca o que tem suporte de verdade. O [guia de desenvolvimento](docs/DESENVOLVIMENTO.md#adicionar-um-jogo) mostra o caminho para quem quiser fazer.
</details>

## Por dentro

| Pasta | O que é |
|---|---|
| [`janela`](janela) | A janela, desenhada pela placa de vídeo |
| [`nucleo`](nucleo) | O programa por trás dela: leitores de save, biblioteca, atualizador |
| [`overlay`](overlay) | A DLL desenhada dentro do jogo |
| [`extrator`](extrator), [`extrator-bg3`](extrator-bg3) e [`extrator-abf`](extrator-abf) | Leem o jogo instalado e montam mapa, itens e ícones |
| [`larian`](larian) e [`unreal`](unreal) | Leem os formatos do Baldur's Gate 3 e da Unreal Engine 5 |
| [`jogos`](jogos) | Rota, coleções e dicas de cada jogo |
| [`idioma`](idioma) | Os textos em inglês |

Compilar, formatos e como adicionar um jogo: [docs/DESENVOLVIMENTO.md](docs/DESENVOLVIMENTO.md).

## Licença e créditos

Código sob [GPL-3.0](LICENSE). O overlay usa o [hudhook](https://github.com/veeenu/hudhook), e o leitor do Elden Ring usa o `fromsoft-formats`; a lista completa está em [LICENCAS-DE-TERCEIROS.txt](LICENCAS-DE-TERCEIROS.txt).

Projeto de fã, sem vínculo com FromSoftware, Bandai Namco, Larian Studios, Wizards of the Coast, Deep Field Games, Playstack ou Valve. Nomes, artes e mapas que aparecem nas imagens são dos seus donos. Os arquivos para baixar não trazem nada extraído dos jogos: o mapa e os ícones são montados no seu PC, a partir da sua cópia.
