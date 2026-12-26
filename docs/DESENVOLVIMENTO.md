# Desenvolvimento

Como o Bittraker funciona por dentro. Para usar, veja o [README](../README.pt-BR.md).

## Compilar
Precisa do [Rust](https://rustup.rs) (1.90 ou mais novo) com as ferramentas de C++ do Visual Studio.

```powershell
git clone https://github.com/b1itt3ss-creator/bittraker
cd bittraker
powershell -ExecutionPolicy Bypass -File monta.ps1
```

- `monta.ps1` compila e monta `app\` (o que se usa: `app\Bittraker.exe`) e `pacote\` (o que vai para o GitHub: `Bittraker.zip`, sem nenhum jogo, e `jogos\`, com um zip por jogo e o índice das versões).
- `launcher\` é o programa, `overlay\` é a DLL desenhada no jogo (DirectX 11 ou 12), `jogos\` são os dados de cada jogo.
- `vendor\hudhook\` é a biblioteca do overlay (MIT, 0.9.3) com uma mudança (em `dx11.rs` e `dx12.rs`): a janela de teste que ela cria para achar endereços usa o adaptador por software. Na placa de verdade, ela desligava o Smooth Motion da NVIDIA.
- `extrator\` lê o jogo instalado e gera o mapa, os itens e os ícones em `app\dados\<jogo>\`. Roda sozinho no primeiro uso e quando o jogo atualiza. É um programa separado com licença GPL-3.0, por causa da biblioteca `fromsoft-formats`.
- `app\dados\` tem imagens do jogo: é para uso próprio, não distribuir.

## Visual
Botão no canto direito ou **Ctrl+T**. A escolha fica em `app\estado.json` (`visual`).

- **Modo:** Escuro, Claro ou Automático (segue o Windows). Vale também no overlay e no painel do mapa no jogo.
- **Layout:** Palco (arte em tela cheia e estantes), Moldura (arte num quadro, a cor dela ao fundo), Mural (tudo à vista, sem rolar para o lado), Lateral (arte fixa de um lado, estantes do outro).
- **Ctrl+K** busca passos, conquistas, itens, modos e layouts.
- **Personalizar cores** (no mesmo painel): cores, vidro e textos de cada modo, paletas prontas e suas; vale também no overlay, se você quiser. Código em `launcher\src\cores.js`.
- Código: `launcher\src\visual.js` (`MODOS`, `LAYOUTS`) e `visual.css` (cores em variáveis por `data-modo`, composição por `data-layout`); os mesmos nomes ficam em `main.rs`. No jogo, `overlay\src\tema.rs`.
- Fotografar o overlay sem abrir o jogo: `FOTO_DADOS=app/dados FOTO_SAIDA=<pasta> cargo test --release -p overlay foto` (opcionais: `FOTO_MODO`, `FOTO_FUNDO`).

## Idiomas
Português e inglês. No automático, segue o Windows: português se ele estiver em português, inglês em qualquer outro caso (`em_ingles`, no `main.rs`). A escolha manual fica em `estado.json` (`idioma`: `auto`, `pt` ou `en`).

- **O código é escrito em português.** `idioma\en.json` tem o inglês de cada texto: a chave é o próprio texto em português.
- **Na página** (`ui.html` e os `.js`), o que se traduz fica entre `⟦` e `⟧`; a troca acontece ao servir o arquivo. **Em Rust**, `tr("…")` e, com valores, `tf!("… {}", x)`.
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
- `larian\` lê os formatos do jogo (pak, lsf, save, banco do Osiris). `extrator-bg3\` gera `app\dados\baldursgate3\`: 124 regiões com andares, itens, missões, lojas e ícones. O leitor do save é `launcher\src\leitores\baldursgate3.rs`; os saves só são lidos.
- `extrator-bg3\rota.mjs` gera o `jogos\baldursgate3\jogo.json` (rota, coleções, dicas e o lugar de cada passo). Mudou a rota: rodar com `node`, não editar o JSON.
- O progresso muda quando o jogo salva. A posição no mapa é a do último save.
- **No jogo (DirectX 11):** o passo e os pontos aparecem no minimapa e no mapa grande do próprio jogo; o passo fora da vista vira uma seta na borda. No mapa grande, o menu à esquerda liga e desliga cada categoria (botão direito: só esta; Insert recolhe) e o mouse num pino mostra o que há ali. End escolhe o que marcar (tudo, só o passo, nada), Delete próximo passo, Shift+Delete passo anterior, Insert tamanho. As teclas F não servem: F8 é o carregamento rápido do BG3. Mudam em `abrir.teclas`.
- Testar o overlay sem abrir o jogo: `FOTO_JOGO=baldursgate3` no teste por foto, ou `cargo run --release -p overlay --example janela_dx11 -- <overlay.dll> <dados\overlay-baldursgate3.json> <saida.png>`.

## Abiotic Factor
- `unreal\` lê os formatos da Unreal Engine 5.4 (contêineres, pacotes, texturas, malhas, saves). O jogo vem sem os nomes dos campos; `unreal\src\exe.rs` tira do programa do jogo a descrição deles, então uma atualização comum não quebra a leitura.
- `extrator-abf\` gera `app\dados\abioticfactor\`: o mapa, desenhado de cima a partir das malhas das fases e cortado em andares, mais itens, receitas, diário, e-mails, trocas e pesca. O leitor do save é `launcher\src\leitores\abioticfactor.rs`; os saves só são lidos. O jogo troca maiúsculas e minúsculas nos nomes que grava: comparar sempre sem diferenciar.
- `extrator-abf\rota.cjs` gera o `jogo.json` e o `en.json` da rota. Mudou a rota: rodar com `node`, não editar o JSON. Ele precisa dos dados nos dois idiomas: `extrator-abf.exe <jogo> <pasta> dados pt-BR` e `dados en`.
- **No jogo (DirectX 12):** `overlay\src\abiotic.rs`. Ele lê a câmera e a posição da memória, sem endereço fixo; o que achou fica em `dados\abioticfactor-overlay.log`. M abre o mapa (menos no chat e com o cursor do jogo na tela), Delete próximo passo, Shift+Delete anterior, Insert tamanho.
- Testar o overlay sem abrir o jogo: `FOTO_JOGO=abioticfactor` no teste por foto, com `FOTO_EU=leste,sul,altura,giro` para escolher a posição.

## A pasta do jogo fica limpa
Nada é gravado nela: overlay e pinos só existem na memória do processo que o Bittraker abriu. Pela Steam o jogo é o original. `abrir.originais` no `jogo.json` lista os programas e DLLs que vêm com o jogo; se aparecer outro na pasta, o Bittraker avisa.

## Biblioteca e módulos
Botão no canto direito ou **Ctrl+B**. Mostra os jogos com suporte; em cinza, os que não estão instalados no Bittraker.

- Cada jogo é um módulo em `app\jogos\<id>\`: `jogo.json`, `en.json`, `extrator.exe` e `modulo.json`. Código: `launcher\src\modulos.rs` e `biblioteca.js`.
- **Instalar** abre `app\modulos\<id>.zip`; se não houver, baixa do lançamento `jogos` no GitHub. O endereço vem de `repository`, no `launcher\Cargo.toml`; a variável `BITTRAKER_ORIGEM`, na compilação, troca por outro.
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
Código em `launcher\src\atualizador.rs`.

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
1. Mudar `version` no `launcher\Cargo.toml`.
2. Rodar `monta.ps1`.
3. `gh release create v<versão> pacote\Bittraker.zip`. Quem procurar no meio do envio recebe erro e tenta de novo mais tarde.

## Adicionar um jogo
Só entra jogo com suporte. Falta de qualquer um destes passos deixa o jogo fora da biblioteca.
1. **Na biblioteca:** uma entrada em `jogos\catalogo.json` (vai dentro do programa), com a `versao` dele, e o extrator em `$extrator`, no `monta.ps1`.
2. **Rota e coleções:** criar `jogos\<nome>\jogo.json` seguindo o do Elden Ring (`fases`, `lendarios`, `conquistas`). Sem `leitor`, os passos são marcados à mão. O inglês dos textos vai num `en.json` ao lado.
3. **Marcando sozinho pelo save:** um leitor em `launcher\src\leitores\`, registrado em `leitor()` no `mod.rs`, e `"leitor"` no `jogo.json`.

`cor` (opcional) é a cor de destaque na janela e no overlay; sem ela, a janela tira uma da capa do jogo.

`abrir.modo`: `steam` abre normalmente pela Steam; `direto` abre o `exe` sem passar por ela, para jogar offline. `bloqueia` lista processos que fazem o Bittraker fechar o jogo. `overlay` é `true` (DirectX 12) ou `"dx11"`, só em jogo sem anti-cheat ativo. `teclas` troca as do overlay (mapa, tamanho, anterior, próximo); `aberto` e `dica` são os textos com o jogo aberto.

O overlay só é injetado no processo que o Bittraker criou, e a DLL não faz nada sem a variável `TRACKER_OVERLAY`.

`"mundo": true` liga as telas Mapa e Itens; hoje há extrator para Elden Ring, Baldur's Gate 3 e Abiotic Factor. O que muda de um jogo para outro na página fica em `PERFIS` (`mundo.js`, `bg3.js`, `abf.js`).
