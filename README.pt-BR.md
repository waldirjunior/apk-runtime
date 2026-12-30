# APK Runtime

[English](README.md)

**Roda um app Android numa janela do macOS, como um app comum do macOS, sobre o ART e o framework do próprio Android.** Sem outro sistema operacional, sem imagem de sistema, sem emulador.

**De onde vem o código do Android:** o ART e o boot classpath (o `java.*` e as bibliotecas que vão com ele) são compilados do fonte do AOSP. As classes do framework (`android.*`) não são compiladas aqui: vêm já compiladas no jar `android-all` do Robolectric, feito a partir do AOSP, e o build as converte para DEX ([ADR 0006](docs/adr/0006-origem-do-framework.md)).

É um experimento: dar a um app Android janela, ícone no Dock e sandbox próprios no Mac, sem subir o Android. O app oficial [Orca Mobile](https://github.com/stablyai/orca) instala, pareia com o programa de desktop dele e usa um terminal.

<p align="center">
  <img src="docs/imagens/rn-template.webp" width="270" alt="Um app React Native numa janela do macOS: três cliques num contador, texto digitado num campo, uma lista rolando e um quadrado que começa a girar">
  <img src="docs/imagens/hello-kotlin.webp" width="270" alt="Um app Kotlin com Views do Android numa janela do macOS, depois de um clique e de um texto digitado">
  <img src="docs/imagens/hello-webview.webp" width="270" alt="Um app com WebView numa janela do macOS: uma página desenhada pelo Chromium embaixo de uma barra de Views do Android">
</p>

*Três dos nossos apps de exemplo no macOS: [React Native 0.88 com Hermes](apps/rn-template), em tempo real, [Kotlin com Views](apps/hello-kotlin) e [WebView](apps/hello-webview). [Como as imagens foram feitas](docs/imagens/README.md).*

> **Experimental. Antes de tentar:**
>
> - **Um só Mac testado** (Apple M4), com poucos apps. A maioria dos apps Android ainda não roda.
> - **Nunca reproduzido em outro Mac.** Um clone limpo só chegou à janela aberta no Mac em que o projeto é desenvolvido.
> - **Ainda não há binário.** Você compila do fonte.
> - **Só rode APK em que você confia.** O sandbox não foi feito para conter código hostil.
>
> `apk-runtime` é nome de trabalho.

## O que ele tem de diferente

- **ART de verdade, framework de verdade.** O DEX do app roda no ART do Android 16, portado para o macOS arm64. O framework é o do Android, e não uma reescrita: as classes do `framework.jar` vêm pré-compiladas, o build só tira delas as chamadas de rastreamento da fila de mensagens, e a metade nativa do framework é compilada do fonte do AOSP, com patches.
- **O app roda num processo só.** Os serviços do sistema são atendidos dentro dele. Ao lado rodam dois auxiliares nativos pequenos, fora do sandbox: um abre links no navegador, e o outro lê o idioma do Mac. Um app com WebView soma dois processos do Chromium. Todos terminam com o app.
- **As bibliotecas nativas do próprio app.** Os `.so` para arm64 são carregados por um loader ELF e ligados a uma camada de bionic sobre a libc do macOS.
- **Em sandbox.** Cada app só escreve nos dados dele. Não lê a sua pasta de usuário nem os arquivos dos outros apps. Ele lê a área de transferência e alcança qualquer serviço de rede, inclusive os do seu Mac.

### O que foi medido

Apple M4, 10 núcleos, 16 GB, macOS 26.7.5. Janela de teste de 360 x 640 pontos, a 60 Hz e em escala 1, sem os dois auxiliares. Uma janela em Retina tem quatro vezes os pixels. Desde 2026-12-28, o runtime também compila durante a execução os métodos Java mais usados, com o JIT do ART. Os dois últimos apps da tabela foram medidos com ele, em 2026-12-28. Os dois primeiros são de antes, com um interpretador mais lento, que hoje é só reserva.

**As leituras de uma coluna não são todas iguais.** O texto pequeno embaixo de cada número diz quando ele foi lido e o que soma. Não compare um pico com uma leitura 30 s depois de abrir nem com uma soma em repouso.

| App | Memória | Abertura, arquivos na memória | Rolagem | CPU parado |
|---|---|---|---|---|
| Kotlin com Views (`hello-kotlin`) | [71 MB](docs/medicoes/degrau-1.md)<br><sub>pico · processo do app</sub> | [0,77 s](docs/medicoes/degrau-1.md)<br><sub>até o primeiro quadro · mediana de 5 · interpretador antigo</sub> | não medida | [0,00%](docs/medicoes/degrau-1.md)<br><sub>janela de 10 s, parado · processo do app</sub> |
| WebView (`hello-webview`), os 3 processos | [172 MB](docs/medicoes/degrau-4.md)<br><sub>parado · soma de 3 processos · mediana de 3 (os picos somam 284,7 MB)</sub> | não medida | não medida | [0,36%](docs/medicoes/degrau-4.md)<br><sub>60 s parado, campo da página focado · soma de 3 processos · mediana de 3</sub> |
| React Native 0.88 (`rn-template`) | [137 MB](docs/medicoes/degrau-3.md)<br><sub>30 s depois de abrir · todos os processos do app · uma rodada · JIT</sub> | [0,63 s](docs/medicoes/degrau-3.md)<br><sub>até a tela completa · mediana de 5 · JIT</sub> | [59 quadros/s](docs/medicoes/degrau-3.md)<br><sub>uma rodada de 10 s · JIT</sub> | [6,6 milhões de instruções/s](docs/medicoes/degrau-3.md)<br><sub>60 s parado, uma rodada · todos os processos do app · JIT</sub> |
| Orca Mobile 0.0.78, um app Expo que não é nosso: tela inicial, sem parear | [181 MB](docs/medicoes/degrau-5.md)<br><sub>30 s depois de abrir · todos os processos do app · uma rodada · JIT</sub> | [0,85 s](docs/medicoes/degrau-5.md)<br><sub>até a tela completa · mediana de 5 · JIT</sub> | [60 quadros/s](docs/medicoes/degrau-5.md)<br><sub>uma rodada de 10 s · JIT</sub> | [8,7 milhões de instruções/s](docs/medicoes/degrau-5.md)<br><sub>60 s parado, uma rodada · todos os processos do app · JIT</sub> |

A memória é a pegada física. A CPU é a parte de um núcleo. Cada número vem de uma rodada própria: leia a página do link antes de comparar linhas. O que a tabela não mostra:

- **O uso real custa bem mais.** Pareado, o Orca Mobile ocupou [451 MB num teste e 547 MB numa leitura de uso real](docs/medicoes/degrau-6.md). Os dois somam o app e os processos auxiliares: o primeiro com um terminal aberto, o segundo logo depois de parear. Com um terminal aberto no uso real, só o processo do app gastou de 15% a 17% de um núcleo, ainda com o interpretador antigo. Num teste que usa o terminal sem parar por dez minutos, com o JIT, a memória dos processos somados [chegou a 754 MB e voltou a 524 MB](docs/medicoes/primeira-entrega.md#o-app-em-uso) trinta segundos depois.
- **A tela mais cara é a lista de agentes trabalhando**, com um indicador girando em cada um. No uso real, ela gastou cerca de 1.200 milhões de instruções por segundo, um quarto de um núcleo. Com o `nterp` e uma correção que redesenha só o que se moveu, essa lista gasta [832 milhões num teste com dez indicadores, e o Feed, com três, 331 milhões](docs/medicoes/degrau-6.md#2026-12-24-a-lista-com-agentes-trabalhando). Com o JIT, a mesma lista gasta [492 milhões, e o Feed, 231 milhões](docs/medicoes/degrau-j.md#2026-12-28-a-lista-com-agentes-o-feed-e-o-terminal-com-e-sem-o-jit). O que resta é quase todo o trabalho do próprio React Native a cada quadro.
- A nossa meta com o app parado é de [25 milhões de instruções por segundo](docs/plano.md). O Orca Mobile e o app de exemplo React Native a cumprem desde o `nterp`.
- As trocas de página do Orca Mobile ficam em [59 quadros/s](docs/medicoes/degrau-5.md), abaixo da rolagem dele.
- A primeira abertura depois de instalar o runtime levou [17,5 s com a máquina ocupada](docs/medicoes/degrau-6.md#2026-12-24-a-primeira-abertura-depois-de-instalar-um-runtime), enquanto o macOS conferia cada biblioteca. Agora o `runtime instalar` faz essa conferência antes: a instalação levou 18,2 s, e a primeira abertura, 1,07 s. A abertura depois de reiniciar o Mac não foi medida.

## O que funciona e o que não funciona

| Funciona hoje | Não funciona |
|---|---|
| Apps Kotlin e Java com Views, com diálogos, menus e seleção de texto | Apps que abrem uma segunda Activity deles mesmos |
| React Native na arquitetura nova, com Hermes e módulos Expo | Serviços iniciados ou vinculados, toast, publicar notificação, push |
| Bibliotecas nativas arm64 feitas para páginas de 16 KB, por JNI | Bibliotecas nativas alinhadas a 4 KB, que muito APK existente traz, e as x86 ou de 32 bits |
| Desenho com Skia na CPU | OpenGL, Vulkan e `SurfaceView`: nada de jogos nem vídeo |
| WebView, sobre o Chromium do CEF | Endereço remoto num WebView: só o conteúdo que o próprio app entrega |
| HTTPS e WebSocket, com os certificados em que o Mac confia | Escutar numa porta |
| Digitação com acentos, área de transferência, trackpad, mudar o tamanho da janela | Câmera, microfone, áudio, Bluetooth, localização |
| SQLite, e `AndroidKeyStore` para chaves AES-GCM | Chaves RSA e de curva elíptica, biometria |
| Instalar, atualizar e reverter um APK, com ícone no Dock | Play Services, Play Store, APK dividido |

**Não testado:** Jetpack Compose, Flutter, qualquer Mac que não o M4, telas acima de 60 Hz. Mac Intel não é atendido.

**Não começado:** Windows e Linux. Há estudos, sondas experimentais e [um documento que diz por onde começar](docs/roadmap/continuar-no-windows-e-linux.md), e nenhum porte.

**Não rode APK em que você não confia.** O sandbox separa os apps uns dos outros e dos seus arquivos. Ele não foi feito para conter código hostil, e usa uma interface do macOS que a Apple marca como obsoleta.

## Como funciona

```mermaid
flowchart TB
    L["Lançador .app<br/>um por app instalado"] --> P
    subgraph P["Processo do app, em sandbox"]
        direction TB
        A["Código do app: DEX e JavaScript"] --> F["Framework do Android, do AOSP"]
        A --> N[".so do app"]
        F --> S["Serviços do sistema<br/>atendidos no processo"]
        F --> R["ART, portado para o macOS"]
        N --> E["Loader ELF e camada de bionic"]
        F --> K["hwui e Skia, na CPU"]
        S --> H["Camada de hospedeiro: janela,<br/>entrada, rede, Keychain"]
        E --> H
        K --> H
        R --> H
    end
    P -. "só com WebView" .-> C["Dois processos do Chromium"]
    L -. "fora do sandbox" .-> X["Dois auxiliares pequenos:<br/>links e ajustes do Mac"]
    H --> M["macOS"]
```

1. O lançador cria os dois auxiliares, aplica o sandbox e depois carrega o ART e o framework no próprio processo.
2. O Android normalmente deixa os serviços do sistema em outro processo, atrás do binder. Aqui eles são objetos no mesmo processo, escritos em Kotlin.
3. Quando o app pede algo que nenhum serviço atende, a chamada falha com o nome do método. As poucas aceitas sem efeito são [decididas uma a uma](GLOSSARY.md).
4. O framework desenha com o `hwui` dele, num buffer que o macOS mostra na janela sem cópia.
5. O nosso código só chama o macOS pela camada de hospedeiro. Os portes do ART e da libcore ainda o chamam direto, e pediriam outro porte para outro sistema.

O [guia de visão geral](docs/guias/visao-geral.md) acompanha um app do clique ao primeiro quadro. Os outros estão no [índice dos guias](docs/guias/README.md). Só o README e os guias existem também em inglês.

## Experimente

Você compila do fonte. Não é preciso ter conta de desenvolvedor da Apple.

**Ainda não há nada para baixar.** A primeira versão será instalada por uma linha colada no Terminal, de graça: ela busca o APK Runtime nas versões deste repositório, confere, põe na pasta Aplicativos e abre, sem senha e sem `sudo`. Não será um DMG baixado pelo navegador, porque o app não é notarizado pela Apple, e o macOS bloqueia o que um navegador baixa sem isso. [O que o script faz, e em quem você confia ao rodá-lo](docs/guias/instalar-e-abrir.md#instalar-por-uma-linha-no-terminal).

**Você precisa** de um Mac com Apple Silicon e disto:

| Ferramenta | Testado com |
|---|---|
| Command Line Tools do Xcode | Apple clang 21 |
| Do [Homebrew](https://brew.sh) | `cmake` 4.5.1, `ninja` 1.13.2, `gradle` 9.9.4, `openjdk@17`, `openjdk@21` |
| Rust, pelo [rustup](https://rustup.rs) | 1.92 |
| SDK do Android | plataforma 36 e build-tools 36.0.0, exatamente |

```sh
brew install cmake ninja gradle openjdk@17 openjdk@21
brew install --cask android-commandlinetools
export JAVA_HOME="$(brew --prefix openjdk@17)/libexec/openjdk.jdk/Contents/Home"
sdkmanager --sdk_root="$HOME/Library/Android/sdk" "platforms;android-36" "build-tools;36.0.0"
```

O `sdkmanager` pede que você aceite a licença do SDK do Google.

Os comandos e scripts citados aqui:

| Comando ou script | O que faz |
|---|---|
| `scripts/conferir-ferramentas` | Confere as ferramentas. `--tudo` confere também o que só os testes pedem |
| `scripts/preparar-arvore` | Prepara a árvore: baixa as fontes |
| `scripts/compilar-art` | Compila o ART |
| `scripts/compilar-boot-classpath` | Compila as bibliotecas Java de baixo do framework |
| `scripts/compilar-framework` | Converte o framework pré-compilado para DEX |
| `scripts/compilar-servicos` | Compila os serviços do sistema |
| `scripts/compilar-cef` | Monta o motor do WebView |
| `scripts/empacotar` | Empacota o runtime |
| `scripts/compilar-hello-kotlin` | Compila o app de exemplo em Kotlin |
| `apk-runtime instalar` | Instala um APK |
| `apk-runtime executar` | Abre um app instalado |
| `apk-runtime remover` | Remove um app instalado |
| `--raiz` | A pasta em que ficam os apps instalados |
| `./verificar` | Roda as verificações do projeto. `--rapida` é a parte rápida |

```sh
git clone https://github.com/waldirjunior/apk-runtime.git apk-runtime
cd apk-runtime
scripts/conferir-ferramentas
```

O último comando confere as ferramentas, diz como instalar o que falta e que variável usar se uma delas está em outra pasta.

**Baixe as fontes**: cerca de 0,8 GB, 4 minutos na nossa conexão. Cada commit e cada SHA-256 é conferido.

```sh
scripts/preparar-arvore
```

**Compile o runtime e um app de exemplo.** O primeiro passo, o ART, é o demorado: 15 minutos no nosso M4. Todos os passos juntos levaram cerca de 20. A compilação roda com prioridade baixa, em até 6 núcleos.

```sh
scripts/compilar-art
scripts/compilar-boot-classpath
scripts/compilar-framework
scripts/compilar-servicos
scripts/compilar-cef
scripts/empacotar
scripts/compilar-hello-kotlin
```

**Instale e abra o app.**

```sh
saida/pacote/apk-runtime --raiz "$PWD/saida/apps-instalados" instalar saida/apps/hello-kotlin/hello-kotlin.apk
saida/pacote/apk-runtime --raiz "$PWD/saida/apps-instalados" executar apkruntime.hello
```

Abre uma janela com o título Hello Kotlin. Para remover o app:

```sh
saida/pacote/apk-runtime --raiz "$PWD/saida/apps-instalados" remover apkruntime.hello
```

**O que já conferimos:** todos esses comandos, do clone à janela aberta, no Mac em que o projeto é desenvolvido, numa pasta nova, com a pasta pessoal e os caches vazios. Todos os testes do projeto também passaram lá. As ferramentas já estavam instaladas. Ninguém experimentou ainda num segundo Mac.

Esses passos deixam a pasta com 8 GB. Com todos os apps de exemplo e testes compilados, ela ocupa 12 GB. O build e o app instalado guardam tudo na pasta do projeto: apagar a pasta remove os dois. Sem `--raiz`, o app é instalado para o seu usuário, com um ícone em `~/Applications` e uma chave no seu Keychain, e `apk-runtime remover apkruntime.hello` remove tudo.

## O que a integração contínua não testa

As verificações em Linux de cada pull request rodam formatação e lint, a maior parte das regras do projeto, a procura de segredos, um conjunto de testes em Python, os testes em Rust de dois crates pequenos e da lógica da janela do instalador, e a compilação de quatro crates para Linux e Windows, e do instalador para Windows. Elas **não** compilam nem rodam o runtime: nada de ART, framework, janela ou sandbox, nenhum outro teste do instalador, nenhum do loader, nenhum teste em Kotlin ou C++, nenhum teste de integração e nenhuma conferência das licenças dos módulos Maven. O verde delas não diz que funciona num Mac. Isso pede `./verificar` num Mac.

## Alternativas

Se você precisa rodar um app Android hoje, é provável que uma destas sirva melhor. Conferido em 2026-12-24, na documentação de cada projeto, menos o droidsim, que vem da página de comparação do apksim.

| Projeto | Como roda o app | Em que é melhor que este | Em que difere |
|---|---|---|---|
| [Emulador do Android](https://developer.android.com/studio/run/emulator) | Um Android inteiro num aparelho virtual | Compatibilidade, Play Services, sensores, qualquer tela ou versão. É a referência para testar | Sobe um sistema inteiro; o Google recomenda 16 GB de memória |
| [apksim](https://github.com/aglose/apksim) (Apache-2.0) | Um processo no macOS. Transforma o DEX em bytecode da JVM e o roda no HotSpot | Compose, Flutter em estágio inicial, 120 quadros por segundo, teste de tela, integração contínua no Linux, instalação pelo Homebrew. Os números dele mostram abertura mais rápida | Roda numa JVM, e não no ART. Feito para desenvolver e testar |
| [Waydroid](https://github.com/waydroid/waydroid) (GPL-3.0) | Um sistema Android inteiro num contêiner do Linux | Compatibilidade, com acesso direto ao hardware | Só no Linux, com um Android só para todos os apps |
| [Android Translation Layer](https://gitlab.com/android_translation_layer/android_translation_layer) (GPL-3.0) | ART no Linux, com a API do Android reimplementada | Jogos nativos: o README mostra Angry Birds e Beat Saber | Só no Linux. Reescreve o framework, e nós usamos o do AOSP |
| [WineDroid](https://github.com/sohzm/winedroid) (GPL-3.0) | Motor de DEX próprio, com JIT, e framework próprio, em Rust | macOS, Linux e navegador com o mesmo código, e uma lista pública de compatibilidade | Ele mesmo se diz muito no começo, com compatibilidade limitada |
| [droidsim](https://apksim.dev/latest/apksim-vs-droidsim/), na CLI do Android, do Google | Um simulador em prévia. Não achamos descrição do Google de como ele roda um app | Feito pelo Google, e instala com um comando | É uma prévia, escondida atrás de um ajuste |

O apksim é o mais próximo, e está mais adiantado. Parte do nosso loader ELF vem dele. O que exploramos aqui é até onde o ART e o framework do próprio AOSP servem de base para tratar um app Android como um app de desktop. O droidsim abre por um comando que também se chama `apksim`, e os dois não têm relação.

## O que aprendemos

- **O macOS não mapeia memória abaixo de 4 GiB, e o ART conta com isso.** O ART guarda as referências a objetos em 32 bits e espera o heap no começo do espaço de endereços. Nós o colocamos numa janela de 4 GiB alinhada a 4 GiB, e os 32 bits de baixo continuam a servir de referência. [ART no macOS](docs/guias/art-no-macos.md)
- **A mesma CPU não é a mesma ABI.** O Android e a Apple passam de jeitos diferentes os argumentos variádicos e os da pilha. As bibliotecas do NDK também leem o canário de pilha de um registrador que o macOS guarda para si, e o loader reescreve essa instrução: 19.330 vezes num app só. [Bibliotecas nativas](docs/guias/bibliotecas-nativas.md)
- **Um app React Native parado não está parado.** Ele pede um callback a cada quadro, mesmo sem nada a desenhar. O mesmo trabalho apareceu como 0,8% e como 3,1% de um núcleo, conforme a frequência que o macOS escolheu. Agora contamos instruções. [Desempenho](docs/guias/desempenho.md)
- **Um temporizador comum do macOS pode custar meio quadro.** Trocar duas esperas pelo temporizador preciso levou a rolagem de um app de 56 para 60 quadros por segundo, e a animação de um botão de 30 a 44 para 60. [Janela e quadros](docs/guias/janela-e-quadros.md)
- **Carregar o Chromium num processo que já roda pode derrubá-lo.** Ele troca o alocador do processo inteiro e supõe que só há uma thread. Com uma VM já rodando, 5 de 70 aberturas caíram. A saída é a do próprio Chrome: instalar uma zona de alocação provisória antes da primeira thread. [WebView sobre o CEF](docs/guias/webview-sobre-cef.md)
- **Sem certificado de desenvolvedor, mudar um byte de um programa o faz perder os itens dele no Keychain.** O macOS identifica pelo hash um programa com assinatura ad hoc. O lançador é um programa mínimo, feito para nunca mudar, e o que muda fica fora da assinatura. Se ele mudar, mesmo só por ser recompilado com outras ferramentas, as credenciais guardadas não abrem mais. [Isolamento e segredos](docs/guias/isolamento-e-segredos.md)

## Para onde vai, e como ajudar

O interpretador rápido do ART, o `nterp`, entrou em 2026-12-24 e cortou [54%](docs/medicoes/degrau-j.md) das instruções do Orca Mobile parado. O JIT, ligado por padrão desde 2026-12-28, cortou mais 45% do que restava. Os próximos passos são o Windows e o Linux.

Se você trabalha com um agente de código, o [`AGENTS.md`](AGENTS.md) diz a ele as regras do projeto, em inglês. Bons lugares para começar:

| Tarefa | Tamanho | Onde |
|---|---|---|
| Rodar em outro Mac e contar o que quebra, com o modelo e a versão do macOS | Pequena | [Experimente](#experimente) |
| Baixar os projetos do Android alguns de cada vez, em vez de um por um | Pequena | `scripts/baixar-aosp` |
| Carregar bibliotecas com relocações `DT_RELR` | Média | `crates/loader` |
| Mostrar um toast | Média | `ServicoDeNotificacoes.kt`, `SessaoDeJanela.kt` |
| Escrever um app pequeno em Jetpack Compose e listar o que ele pede | Média | `apps` |
| Abrir uma segunda Activity do mesmo app | Grande | `ServicoDeTarefas.kt` |
| Mostrar o conteúdo de um `SurfaceView` | Grande | [ADR 0015](docs/adr/0015-camada-da-janela-e-superficie-do-runtime.md) |

O `./verificar` roda a formatação, os testes e as regras do projeto. Ele pede mais algumas ferramentas, que o `scripts/conferir-ferramentas --tudo` lista. `git config core.hooksPath .githooks` roda a parte rápida dele a cada commit. Para mandar uma mudança, leia o [CONTRIBUTING](CONTRIBUTING.md), em inglês, e abra um pull request para `main` a partir de um branch. Vulnerabilidade se relata [em privado](SECURITY.md). Ele é mesclado depois que o `./verificar` passa num Mac. A [documentação do projeto](docs/README.md) explica como o trabalho é organizado. A maior parte do código foi escrita por agentes de código trabalhando em paralelo, e [um guia](docs/guias/agentes-em-paralelo.md) conta como.

## Licença

O nosso código é [MPL-2.0](LICENSE). Você pode usar em qualquer projeto, inclusive fechado. Quem distribui arquivos nossos alterados precisa oferecer o fonte deles a quem os recebe.

Os patches e os arquivos adaptados de outros projetos seguem a licença do que alteram. O [`NOTICE`](NOTICE) os lista. O [`fontes.json`](fontes.json) lista o que o build baixa, e o [`THIRD_PARTY.md`](THIRD_PARTY.md) traz os avisos que um binário precisa mostrar.

Um runtime compilado leva também código sob outras licenças, entre elas a GPLv2 com Classpath Exception (a biblioteca Java do Android) e a LGPL (dentro do CEF). Leia o [guia de licenças](docs/guias/licencas.md) antes de distribuir binários.

## Independência

Este projeto não tem ligação com o Google, a Apple nem com quem faz o Orca, e não é aprovado nem patrocinado por eles. Android é uma marca da Google LLC. Os demais nomes pertencem aos respectivos donos.
