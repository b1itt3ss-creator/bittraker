# Desenvolvimento

Como o Bittraker funciona por dentro. Para usar, veja o [README](../README.pt-BR.md).

## Compilar
Precisa do [Rust](https://rustup.rs) (1.90 ou mais novo) com as ferramentas de C++ do Visual Studio.

```powershell
git clone https://github.com/madebybit/bittraker
cd bittraker
powershell -ExecutionPolicy Bypass -File monta.ps1
```

- `monta.ps1` compila e monta `app\` (o que se usa: `app\Bittraker.exe`) e `pacote\` (o que vai para o GitHub: `Bittraker.zip`, sem nenhum jogo, e `jogos\`, com um zip por jogo e o índice das versões).
- `janela\` é a janela, desenhada pela placa de vídeo com o [GPUI](https://www.gpui.rs). `nucleo\` é o resto do programa: leitores de save, biblioteca, atualizador e a abertura dos jogos. O que depende do sistema fica em `sistema\` e `abrir\`, com uma parte para Windows e outra para Linux. `overlay\` é a DLL desenhada no jogo (DirectX 11 ou 12), `jogos\` são os dados de cada jogo.
- `vendor\hudhook\` é a biblioteca do overlay (MIT, 0.9.3) com uma mudança (em `dx11.rs` e `dx12.rs`): a janela de teste que ela cria para achar endereços usa o adaptador por software. Na placa de verdade, ela desligava o Smooth Motion da NVIDIA.
- `extrator\` lê o jogo instalado e gera o mapa, os itens e os ícones em `app\dados\<jogo>\`. Roda sozinho no primeiro uso e quando o jogo atualiza. É um programa separado com licença GPL-3.0, por causa da biblioteca `fromsoft-formats`.
- `app\dados\` tem imagens do jogo: é para uso próprio, não distribuir.

## Visual
Botão na faixa do canto direito ou **Ctrl+T**. A escolha fica em `app\estado.json` (`visual`).

- **Modo:** Escuro, Claro ou Automático (segue o Windows). Vale também no overlay e no painel do mapa no jogo.
- **Layout:** Palco (arte em tela cheia e estantes), Moldura (arte num quadro, a cor dela ao fundo), Mural (tudo à vista, sem rolar para o lado), Lateral (arte fixa de um lado, estantes do outro).
- **Ctrl+K** busca passos, conquistas, itens, modos e layouts.
- **Personalizar cores** (no mesmo painel): cores, vidro e textos de cada modo, paletas prontas e suas; vale também no overlay, se você quiser. Código em `janela\src\visual.rs`.
- Código: `janela\src\tema.rs` (cores), `inicio.rs` (layouts) e `visual.rs` (painel). No jogo, `overlay\src\tema.rs`.
- Fotografar o overlay sem abrir o jogo: `FOTO_DADOS=app/dados FOTO_SAIDA=<pasta> cargo test --release -p overlay foto` (opcionais: `FOTO_MODO`, `FOTO_FUNDO`).

## Idiomas
Português e inglês. No automático, segue o Windows: português se ele estiver em português, inglês em qualquer outro caso (`em_ingles`, em `nucleo\src\app.rs`). A escolha manual fica em `estado.json` (`idioma`: `auto`, `pt` ou `en`).

- **O código é escrito em português.** `idioma\en.json` tem o inglês de cada texto: a chave é o próprio texto em português.
- No código, `tr("…")` e, com valores, `tf!("… {}", x)`.
- `cargo test -p idioma` acusa texto marcado sem tradução.
- **Rota, dicas e coleções:** `jogos\<id>\en.json`, também com o português como chave. Mudou o `jogo.json`, mude os dois.
- **Nomes de itens, lugares e missões** vêm do jogo instalado, no idioma escolhido. Trocar o idioma refaz os dados do mapa.
- Para achar o nome oficial de alguma coisa nos dois idiomas: `extrator.exe <pasta Game> <saída> textos porbr` (ou `engus`) e `extrator-bg3.exe <pasta do jogo> <saída> textos BrazilianPortuguese` (ou `English`).

## Mapa e itens (Elden Ring)
- Três camadas com o mapa do próprio jogo, filtros, busca, região e ficha de cada ponto. Fechado o jogo, o progresso vem do save; aberto pelo Bittraker, vem da memória, com a sua posição.
- **No jogo, o mapa interativo é o próprio mapa do jogo (M).** Os pinos ficam em cima dele, nas três camadas, e acompanham o zoom. A mira num pino mostra a ficha: o que é, como conseguir, distância e graça mais perto.
- **Tab** (L3 no controle) abre o painel de categorias e segura o mapa parado; Tab, Esc ou B voltam. Clique, Enter ou A liga e desliga; botão direito, seta para a direita ou X deixa só aquela categoria, e de novo devolve as de antes. **V** marca como feito o ponto sob a mira (no controle, pela primeira linha do painel).
- Além dos itens: graças, estacas de Marika, portais com destino, saltos, elevadores, chefes (principais, de campo, de masmorra), invasores, escaravelhos, paredes falsas, selos, estátuas-guia, monumentos e lugares. O que o jogo não registra (estaca, elevador, portal...) se marca à mão, na ficha do ponto.
- Botão direito no mapa cria um ponto seu, com nome e anotação (`app\dados\<jogo>-notas.json`).
- **Controle, segurando R3:** ↓ abre o mapa na graça do passo (de novo: vai ao objetivo), ← e → trocam de passo, ↑ troca o tamanho do overlay. Funciona com o mapa aberto ou fechado.
- **Teclado:** F7 marca a graça do passo (abra o mapa com a tecla do jogo), F8 tamanho, F9 passo anterior, F10 próximo.
- No NG+, "pego" vale para o ciclo atual. "Tenho" vem da mochila e do baú.
- **Com o jogo aberto pelo Bittraker, item pego marca na hora:** o inventário vem da memória. Só entra no histórico de vez quando o jogo salva; se ele fechar sem salvar, a marca some.

## Baldur's Gate 3
- `larian\` lê os formatos do jogo (pak, lsf, save, banco do Osiris). `extrator-bg3\` gera `app\dados\baldursgate3\`: 124 regiões com andares, itens, missões, lojas e ícones. O leitor do save é `nucleo\src\leitores\baldursgate3.rs`; os saves só são lidos.
- `extrator-bg3\rota.mjs` gera o `jogos\baldursgate3\jogo.json` (rota, coleções, dicas e o lugar de cada passo). Mudou a rota: rodar com `node`, não editar o JSON.
- **Progresso na hora, com o jogo aberto pelo Bittraker:** `overlay\src\osiris.rs` lê a história e `overlay\src\entidades.rs`, os itens, os baús e a câmera, tudo da memória e sem endereço fixo. O que não bate com o formato não é publicado, e vale o save. Os passos do diário e a posição no mapa do programa são do último save. Ler um livro no lugar não conta como pegar.
- **Item marcado:** clicar num pino do mapa grande põe um ponto verde nele, também no minimapa e no mundo. O imgui só aceita uma lista de desenho de cada tipo por vez: pedir outra com a primeira aberta fecha o jogo. `protege`, em `lib.rs`, segura a falha e desliga só aquela parte.
- **No jogo (DirectX 11):** o passo e os pontos aparecem no minimapa e no mapa grande do próprio jogo; o passo fora da vista vira uma seta na borda. No mapa grande, o menu à esquerda liga e desliga cada categoria (botão direito: só esta; Insert recolhe) e o mouse num pino mostra o que há ali. End escolhe o que marcar (tudo, só o passo, nada), Delete próximo passo, Shift+Delete passo anterior, Insert tamanho. As teclas F não servem: F8 é o carregamento rápido do BG3. Mudam em `abrir.teclas`.
- Testar o overlay sem abrir o jogo: `FOTO_JOGO=baldursgate3` no teste por foto, ou `cargo run --release -p overlay --example janela_dx11 -- <overlay.dll> <dados\overlay-baldursgate3.json> <saida.png>`.

## Abiotic Factor
- `unreal\` lê os formatos da Unreal Engine 5.4 (contêineres, pacotes, texturas, malhas, saves). O jogo vem sem os nomes dos campos; `unreal\src\exe.rs` tira do programa do jogo a descrição deles, então uma atualização comum não quebra a leitura.
- `extrator-abf\` gera `app\dados\abioticfactor\`: o mapa, desenhado de cima a partir das malhas das fases e cortado em andares, mais itens, receitas, diário, e-mails, trocas e pesca. O leitor do save é `nucleo\src\leitores\abioticfactor.rs`; os saves só são lidos. O jogo troca maiúsculas e minúsculas nos nomes que grava: comparar sempre sem diferenciar.
- `extrator-abf\rota.cjs` gera o `jogo.json` e o `en.json` da rota. Mudou a rota: rodar com `node`, não editar o JSON. Ele precisa dos dados nos dois idiomas: `extrator-abf.exe <jogo> <pasta> dados pt-BR` e `dados en`.
- **No jogo (DirectX 12):** `overlay\src\abiotic.rs`. Ele lê a câmera e a posição da memória, sem endereço fixo; o que achou fica em `dados\abioticfactor-overlay.log`. M abre o mapa (menos no chat e com o cursor do jogo na tela), Delete próximo passo, Shift+Delete anterior, Insert tamanho.
- **Progresso na hora:** `overlay\src\abiotic_feito.rs` acha os campos pelo nome que a Unreal guarda. Botões, gatilhos e conquistas continuam vindo do save.
- Testar o overlay sem abrir o jogo: `FOTO_JOGO=abioticfactor` no teste por foto, com `FOTO_EU=leste,sul,altura,giro` para escolher a posição.

## Barra de título
- A janela não tem a barra do Windows (`with_decorations(false)`): os três botões ficam em `#janela`, no `ui.html`, e entram no diálogo aberto, que cobre o resto. Arrastar, clicar duas vezes e o menu do Windows vêm do `app-region: drag` do CSS; as bordas de cima são os três `<i>` de `#topo`.

## O que é marcado como feito
- No Elden Ring o overlay lê as marcas na memória do jogo, e as feitas à mão em `overlay-eldenring.json`. Nos outros, a página do programa monta `passos.json` (`entrega`, em `mundo.js`) e o overlay o relê quatro vezes por segundo.
- No Cyberpunk o overlay lê o progresso da memória uma vez por segundo (`overlay\src\feito.rs`) e o passa ao programa pela memória `Local\BittrakerSinais`; `vivo`, no leitor do save, junta os dois. Só o que vem do save é guardado: o que se fez e não se salvou some ao carregar um save antigo. Parte que não bate com o formato fica como no save.
- Recipiente pego, no Cyberpunk, é o que tem os dois bytes depois do id em zero (um bit por lugar de item). A contagem de itens não serve: fica em zero só por chegar perto. Item solto pego tem 0x11.
- Quem monta o que vai para o overlay é `janela\src\no_jogo.rs`, em pedaços, para a janela não travar. A entrega vale para o jogo aberto mesmo com outro na tela.
- **Mapa aberto nos Dark Souls:** teclado, mouse e controle não chegam ao jogo (`controle.rs`, `darksouls3.rs` e `vendor\hudhook\src\typing.rs`). No III isso ainda não foi testado dentro do jogo.
- Só para teste, desligados por padrão e fora do programa publicado: `nucleo/sem-save` ignora o que vem do save, e `overlay/controle-falso` lê o controle de um arquivo.
- Teste: `BITTRAKER_BASE=<cópia de app> BITTRAKER_SAI=<pasta> cargo test --release -p janela o_que_o_overlay_le -- --ignored --nocapture` escreve o que o overlay de cada jogo receberia. Usa os dados e os saves de verdade, só lendo. A cópia precisa de `estado.json`, `jogos\` e `dados\<jogo>\`.

## Cyberpunk 2077
- `red\` lê os formatos da REDengine 4: arquivos `.archive`, recursos CR2W e pacotes, malhas, texturas, setores do mundo, diário, TweakDB e saves. Os arquivos são achados pelo caminho (FNV-1a de 64 bits); o jogo não traz a lista de nomes.
- `extrator-cp\` gera `app\dados\cyberpunk2077\`. O jogo não tem imagem do mapa: guarda um modelo 3D da cidade, e o extrator o desenha de cima (`desenho.rs`). O resto sai de `dados.rs`; a ordem dos objetivos segue as ligações dos roteiros (`ordem.rs`); de onde vem cada arma icônica está escrito em `iconicas.rs`, porque os arquivos não dizem. As folhas de ícones são guardadas de baixo para cima.
- `extrator-cp\rota.mjs` gera `jogo.json`, `en.json` e `nucleo\src\leitores\cyberpunk2077.txt` (o que conta para cada conquista de quantidade). Mudou a rota: rodar com `node`, não editar os arquivos. Ele precisa dos dados nos dois idiomas: `extrator-cp.exe <jogo> <pasta> dados pt` e `dados en`.
- O leitor do save é `nucleo\src\leitores\cyberpunk2077.rs`; os saves só são lidos. O save não registra os terminais do Relic já usados: esses se marcam à mão.
- **No jogo (DirectX 12):** `overlay\src\cyberpunk.rs`. Do motor ele chega ao sistema da câmera pelo nome do tipo e lê posição, direção e abertura; o que achou fica em `dados\cyberpunk2077-overlay.log`. Não há outro mapa dentro do jogo nem tecla para ele: o primeiro nome de `teclas` fica vazio.
- O mapa do próprio jogo (M) recebe os pontos e o menu de categorias por cima. A câmera dele é um componente apontado em +0x5e0 do sistema da câmera, nulo com o mapa fechado: posição +0xE0, direção +0xF0, abertura vertical +0x128.
- O painel e a marca só aparecem jogando: precisa de save carregado (+0xd1 do jogador) e do relógio do jogo andando (`gameTimeSystem` +0x78). No menu principal, no carregamento e na pausa nada é desenhado.
- Com o mouse sobre o menu de categorias, só o mouse é retido (`InputRawMouse`, em `vendor\hudhook`): o teclado passa, senão o Esc não fecha o mapa do jogo.
- **Pesquisa nas categorias:** `overlay\src\busca.rs` é uma peça só, usada pelo menu de seis jogos (`categorias.rs`) e pelo painel do Elden Ring (`pinos.rs`); `catsDaBusca`, em `mundo.js`, segue a mesma regra no programa. Com o campo em uso, `vendor\hudhook\src\typing.rs` retém as teclas na entrada das mensagens da janela (`WM_KEY*`, `WM_CHAR` e `WM_INPUT`): a tecla apertada no campo é dele até ser solta, e a que o jogo viu descer sempre sobe para o jogo. Nos Dark Souls, que leem o teclado pelo DirectInput, o desvio que já segurava o mouse apaga também essas teclas do estado lido. Se o menu deixa de ser desenhado, o teclado volta ao jogo.
- Pesquisa por foto: `FOTO_BUSCA=texto`.
- **Item marcado pelo mapa:** `overlay\src\alvo.rs`. Um clique curto num ponto marca o item no mundo com o ícone dele, um por personagem (`dados\cyberpunk2077-alvo.json`), até ser pego. O clique não é tirado do jogo: no mapa dele, só arrastar ou segurar o botão esquerdo faz algo.
- Testar o overlay sem abrir o jogo: `FOTO_JOGO=cyberpunk2077` no teste por foto, com `FOTO_EU=leste,sul,altura,giro` e, para o mapa do jogo, `FOTO_MAPA=leste,sul,altura,giro,sobe,abre`.

## Dark Souls III
- `extrator-ds3\` lê a pasta `Game` e gera `app\dados\darksouls3\`: cada área desenhada de cima e cortada em andares pela malha de navegação, mais os tesouros, as fogueiras e os ícones. As chaves públicas dos pacotes ficam em `extrator-ds3\chaves\`.
- As áreas, na ordem da página, estão em `src\area.rs`. O andar 0 é o que tem mais pontos.
- Cada tesouro leva a marca que o jogo liga ao pegar, e cada fogueira, a de acesa: um leitor de save só precisa responder a essas marcas.
- `"compila": true` no `jogo.json` deixa o desenho do mapa para quando a pessoa clicar em Compilar mapa. Os dados (`dados`) entram sozinhos; o desenho (`mapa`) tem a versão dele em `mapa.txt`, que não depende do idioma. A nitidez (1 a 4, último argumento do extrator) fica em `mapa\nitidez.txt`: ela multiplica os azulejos e acrescenta zooms, sem mudar as coordenadas do `mundo.json`. O extrator conta o andamento em linhas `@ <0 a 1> <área>`.
- `chao`, em cada camada do `mundo.json`, diz em que andar cai uma posição: quadros de 4 m, `[quadro, andar, altura]` em fila.
- O leitor do save é `nucleo\src\leitores\darksouls3.rs`; o save só é lido. `darksouls3-blocos.csv` diz em que bloco do save ficam as marcas de cada grupo (marca / 10000).
- **No jogo (DirectX 11):** `overlay\src\darksouls3.rs`, com o mapa de `abiotic.rs`. Os endereços são da versão 1.15.2; noutra versão ele não liga e avisa em `dados\darksouls3-overlay.log`.
- **Offline:** o jogo não tem anti-cheat para desligar, mas pune quem joga online com o save mexido. O tracker cria o processo parado, põe a DLL, que barra as conexões para fora do PC, e só então deixa ele rodar. Sem a confirmação da DLL, o jogo é fechado.
- **Janela sem bordas:** é a janela comum do jogo sem a moldura. A opção do menu entra por três ponteiros de uma tabela, trocados na memória; a escolha fica em `dados\darksouls3-janela.txt`.
- `extrator-ds3\rota.mjs` gera o `jogo.json` e o `en.json`. Mudou a rota: rodar com `node`, não editar o JSON.
- Olhar um arquivo do jogo: `extrator-ds3.exe <pasta Game> <saída> cru|lista|param|textos <caminho ou tabela>`.

## Dark Souls II e Dark Souls Remastered
- `extrator-ds2\` lê a pasta `Game` do Scholar of the First Sin e `extrator-ds1\`, a pasta do Remastered, que traz os arquivos soltos. Os dois usam a base `souls\`, a mesma do III: desenho das áreas, andares, ícones e `mundo.json`.
- `cargo run --release -p extrator-ds1 -- <pasta do jogo> <saída> dados|mapa|tudo <porbr|engus> [nitidez]`; o do II é igual.
- No I, os nomes das fogueiras e das pessoas estão em `src\lugares.rs`: o jogo não guarda esses nomes por lugar. Os baús com lotes 4000 a 4999 ficam fora: são a reserva que devolve um item único perdido.
- As rotas ficam em `rota.mjs`, na pasta de cada extrator, e gravam com `souls\rota.mjs`.
- O save do II sai de `nucleo\src\leitores\darksouls2.rs`: fogueiras acesas, itens pegos, mochila, nível, tempo e lugar. As marcas são uma lista de números, não um bloco de bits. Os chefes saem dos contadores de vitória (`darksouls2_chefes.rs`). Para conferir com um save: `DS2_SAVE=<caminho inteiro> cargo test -p bittraker -- darksouls2 --nocapture`.
- O II abre offline e tem a janela sem bordas no menu do jogo (`overlay\src\darksouls2.rs` e `nucleo\src\bordas.rs`).
- O save do Remastered sai de `nucleo\src\leitores\darksouls1.rs`: flags do jogo, mochila, nível, ciclo, tempo e lugar. No `mundo.json`, fogueiras e chefes levam o número do objeto na fase; o leitor tem a tabela que troca pelo da flag. Para conferir: `DS1_SAVE=<caminho inteiro>`.
- **No jogo (DirectX 11):** os dois abrem offline como o III e usam o mapa de `abiotic.rs`. `overlay\src\souls.rs` tem o que é comum; `darksouls1.rs` e `darksouls2.rs`, os endereços de posição, mapa, nome e câmera, das versões 1.03.1 e 1.0.3. O overlay também lê as fogueiras, os chefes, os itens pegos e a mochila da memória; o save fica de reserva. O que foi lido fica em `dados\<jogo>-overlay.log`.
- Testado no jogo com os dois: posição, área, câmera, mapa e, no II, a marca verde (o save usado no Remastered já tinha tudo). O Remastered demora no título enquanto a conexão desiste: parece parado, mas segue. Os menus dele aceitam `E`, não Enter.
- O marcador de quem joga é desenhado duas vezes, por `voce` em `abiotic.rs` e em `janela\src\mapa.rs`: mudou um, mude o outro. A direção vai para a janela em radianos, com zero no sul (`souls::direcao`).

## A pasta do jogo fica limpa
Nada é gravado nela: overlay e pinos só existem na memória do processo que o Bittraker abriu. Pela Steam o jogo é o original. `abrir.originais` no `jogo.json` lista os programas e DLLs que vêm com o jogo; se aparecer outro na pasta, o Bittraker avisa.

## Biblioteca e módulos
Botão na faixa do canto direito ou **Ctrl+B**. Mostra os jogos com suporte, com busca pelo nome; em cinza, os que não estão instalados no Bittraker. Sem nenhum instalado, o programa abre nela, com todos coloridos.

- Cada jogo é um módulo em `app\jogos\<id>\`: `jogo.json`, `en.json`, `extrator.exe` e `modulo.json`. Código: `nucleo\src\modulos.rs` e `janela\src\biblioteca.rs`.
- A barra dos jogos se reordena arrastando, ou com Ctrl e uma seta. A ordem fica em `ordem` no `estado.json`; jogo novo entra no fim, e o primeiro é o que abre com o programa.
- **Instalar** abre `app\modulos\<id>.zip`; se não houver, baixa do lançamento `jogos` no GitHub. O endereço vem de `repository`, no `nucleo\Cargo.toml`; a variável `BITTRAKER_ORIGEM`, na compilação, troca por outro.
- **Remover** apaga o módulo, o mapa e os ícones. Ficam as marcações e as anotações.
- **Cada jogo tem versão própria**, no `jogos\catalogo.json`; o `monta.ps1` passa para o `modulo.json` de cada um:
  - `versao`: a do jogo. Mudou rota, dica, texto, mapa ou itens dele: aumentar.
  - `programa`: o Bittraker mais antigo em que ele funciona. Só muda quando o jogo passa a depender de algo novo do programa.
  - `dados`: muda quando o extrator passa a gravar algo diferente. O mapa de quem já usa é refeito.
- Ao abrir, a cada 6 horas e no botão de procurar, o Bittraker lê o `jogos.json` do lançamento `jogos` e atualiza sozinho os jogos instalados que ficaram para trás. O que pede um Bittraker mais novo espera o programa. Com o jogo aberto, espera ele fechar.
- A versão do catálogo que vai dentro do programa é a mínima que ele aceita.
- O overlay (`overlay.dll`), a janela e os leitores de save são do programa: correção neles sai com versão nova do Bittraker, mesmo que seja de um jogo só.
- Mudou o `Cargo.lock`: rodar `node docs/licencas.mjs`.

## Atualizador
Código em `nucleo\src\atualizador.rs`.

- **Procura** pelo redirecionamento de `releases/latest`, sem usar a API: vale a etiqueta `v<versão>` do último lançamento que não seja prévia.
- **Baixa** o `Bittraker.zip` para `dados\atualizacao\` e só aceita se tiver o programa, a DLL e o `versao.txt` da versão anunciada.
- **Troca** na abertura ou pelo botão: renomeia os arquivos atuais para `.velho`, copia os novos e abre o programa novo com `--atualizado --espera <pid>`. Erro no meio desfaz tudo.
- Testar sem o GitHub: compilar com `BITTRAKER_ORIGEM=http://127.0.0.1:<porta>` e servir `/releases/latest`, `/releases/download/v<versão>/` e `/releases/download/jogos/`.

### Publicar um jogo
1. Aumentar a `versao` dele em `jogos\catalogo.json`.
2. Rodar `monta.ps1` e depois `publica.ps1`, que mostra o que iria. Ele recusa um jogo que mudou e continua com o mesmo número.
3. `publica.ps1 -Envia`. Vai tudo para o lançamento `jogos`, sem criar outro.

### Publicar o programa
0. Publicar antes os jogos que mudaram: o programa novo procura por eles ao abrir.
1. Mudar `version` no `janela\Cargo.toml` e no `nucleo\Cargo.toml`: um teste confere se são iguais.
2. Rodar `monta.ps1`.
3. `gh release create v<versão> pacote\Bittraker.zip`. Quem procurar no meio do envio recebe erro e tenta de novo mais tarde.

### Publicar a versão de Linux
Sai à parte, com etiqueta `v<versão>-linux`, e nunca como a mais recente: a `releases/latest` é a do Windows, e o Bittraker de lá se atualiza por ela.
1. `./monta-overlay.sh --so-compila` e `./monta.sh --pacote`, no commit que vai ser marcado. Sai tudo em `pacote-linux/`.
2. No lançamento `jogos`: os zips `<id>-<versão>-linux.zip` e o `jogos-linux.json`. O Windows não olha esses nomes.
3. `gh release create v<versão>-linux pacote-linux/Bittraker-linux.zip --latest=false`.
4. Por último, o `versao-linux.txt` no lançamento `jogos`: é ele que avisa o Bittraker do Linux.
- Teste de uma instalação do zero: `cargo run --release -p nucleo --example do_zero -- <pasta vazia> <jogo>`.

## Adicionar um jogo
Só entra jogo com suporte. Falta de qualquer um destes passos deixa o jogo fora da biblioteca.
1. **Na biblioteca:** uma entrada em `jogos\catalogo.json` (vai dentro do programa), com a `versao` dele, e o extrator em `$extrator`, no `monta.ps1`.
2. **Rota e coleções:** criar `jogos\<nome>\jogo.json` seguindo o do Elden Ring (`fases`, `lendarios`, `conquistas`). Sem `leitor`, os passos são marcados à mão. O inglês dos textos vai num `en.json` ao lado.
3. **Marcando sozinho pelo save:** um leitor em `nucleo\src\leitores\`, registrado em `leitor()` no `mod.rs`, e `"leitor"` no `jogo.json`.

`cor` (opcional) é a cor de destaque na janela e no overlay; sem ela, a janela tira uma da capa do jogo.

`abrir.modo`: `steam` abre normalmente pela Steam; `direto` abre o `exe` sem passar por ela, para jogar offline. `bloqueia` lista processos que fazem o Bittraker fechar o jogo. `overlay` é `true` (DirectX 12) ou `"dx11"`, só em jogo sem anti-cheat ativo. `teclas` troca as do overlay (mapa, tamanho, anterior, próximo); `aberto` e `dica` são os textos com o jogo aberto. `bordas: true` acrescenta ao menu do jogo a opção de janela sem bordas (hoje no Dark Souls II e no III).

A seta ao lado de Jogar desliga mapa, passos e janela sem bordas em cada jogo. O que está desligado fica em `sem` no `estado.json` e no `overlay-<jogo>.json`, que a DLL relê com o jogo aberto; a janela sem bordas só é lida na abertura.

O overlay só é injetado no processo que o Bittraker criou, e a DLL não faz nada sem a variável `TRACKER_OVERLAY`.

`"mundo": true` liga as telas Mapa e Itens; hoje há extrator para Elden Ring, Baldur's Gate 3, Cyberpunk 2077, Abiotic Factor e os três Dark Souls. O que muda de um jogo para outro na página fica em `PERFIS` (`mundo.js`, `bg3.js`, `abf.js`, `souls.js`).
