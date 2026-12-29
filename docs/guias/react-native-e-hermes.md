# React Native e Hermes sobre o framework do Android, no macOS

Este guia responde o que um app React Native pede do Android, o que faltava no Runtime para ele chegar à primeira tela e responder a toque e digitação, e quanto isso custa.

Estado: em `main`, o template do React Native 0.88 e o Orca Mobile oficial abrem, desenham e respondem a clique, rolagem e texto, e o Orca Mobile pareia e usa o terminal; o Java roda no interpretador rápido do ART, e o compilador JIT não está em `main`.

## O problema

React Native é uma biblioteca para escrever apps em JavaScript que desenham com os componentes nativos do sistema. Num APK Android, ele tem três partes:

- **Hermes**, o motor de JavaScript. O app traz o programa já compilado para o bytecode dele.
- **Código C++**, em bibliotecas `.so`: o **Fabric** (o sistema que monta a árvore de componentes na tela), o **JSI** (a interface pela qual o JavaScript chama C++ direto, sem serializar mensagens) e os **TurboModules** (módulos nativos carregados quando usados).
- **Código Java e Kotlin**, que cria as Views do Android e fala com os serviços do sistema.

O Runtime não reimplementa nenhuma das três. Ele roda o ART (a máquina virtual Java do Android) e o framework reais do AOSP (o código aberto do Android) num processo por app, sem máquina virtual nem emulador ([visão geral](visao-geral.md)). As classes do framework vêm pré-compiladas, e o ART é compilado do fonte ([ADR 0006](../adr/0006-origem-do-framework.md)). O trabalho está em dar a esse código o que ele espera em volta: bibliotecas carregáveis, serviços do sistema, uma janela, um relógio de quadros e uma entrada.

```mermaid
flowchart LR
    JS["JavaScript no Hermes"] -->|"JSI"| CPP["Fabric e TurboModules em C++"]
    CPP -->|"JNI"| J["Views e módulos em Java"]
    J --> FW["Framework do AOSP"]
    FW --> SF["Serviços falsos no mesmo processo"]
    FW --> H["Camada de hospedeiro: janela, entrada, quadros"]
```

Serviço falso é um objeto do próprio processo que responde no lugar de um serviço do sistema Android. Ele atende só o que o caminho do app pede e falha com o nome no resto. Camada de hospedeiro é a parte do Runtime que fala com o macOS.

## O que veio antes: as bibliotecas e o SoLoader

SoLoader é o carregador de bibliotecas nativas do React Native. Ele procura arquivos em pastas do Android, lê as dependências de cada um e só então pede a carga. Num teste feito no começo do projeto, com uma ferramenta que já existia, o App âncora morreu nesse ponto, porque não havia um arquivo `libdl.so` ([ADR 0018](../adr/0018-nomes-e-arquivos-das-bibliotecas-nativas.md)). App âncora é o app que define a primeira entrega do projeto, o Orca Mobile.

O Runtime tem um loader ELF próprio, arquivos de fachada em `/system/lib64` e shims das funções de sistema ([bibliotecas nativas](bibliotecas-nativas.md)). O Degrau 2 construiu isso, e o Degrau 3, o do React Native, não precisou mudar nada no loader nem nos shims ([o que faltou](../roadmap/degrau-3-react-native.md#o-que-faltou-na-ordem-em-que-apareceu)). Degrau é cada app de uma sequência de dificuldade crescente que o Runtime precisa executar.

Três detalhes do SoLoader importam:

- **Bibliotecas fundidas.** O React Native junta várias bibliotecas em `libreactnative.so` e `libhermestooling.so`. O SoLoader do app chama o `JNI_OnLoad` de cada uma por um método nativo que a biblioteca fundida registra ([descobertas](../roadmap/degrau-2-biblioteca-nativa.md#o-loader)).
- **A primeira pasta basta.** O SoLoader tenta primeiro a pasta de bibliotecas extraídas e depois o interior do APK. O loader do Runtime não carrega de dentro do APK.
- **Falha em cascata.** Quando uma biblioteca não carrega, o SoLoader extrai tudo de novo e tenta outra vez. O motivo está na primeira mensagem `dlopen failed` do log ([relatório do loader](../../evidencias/degrau-2/relatorio-loader.md#o-que-as-próximas-etapas-precisam-saber)).

## O que o Hermes exige

Hermes é uma biblioteca C++ como as outras, e o que ele pede são funções da bionic (a libc do Android). No levantamento das bibliotecas do App âncora ([superfície Android](../pesquisa/orca-mobile-superficie-android-completo.md)), ele usa semáforos, `sigaction`, `setjmp`, `getrusage`, o fuso por `tzset`, `madvise` e arquivos de `/proc/self`. Dois pontos:

- Os shims recusam `sigaction` para os sinais que o ART trata. O Hermes define `SIGPROF`, que não está entre eles ([ADR 0019](../adr/0019-shims-de-bionic-em-duas-camadas.md#consequences)).
- No Hermes, `Date` usa a libc e `Intl` usa o Java. Os dois precisam responder com o mesmo fuso. O Java só conhecia GMT, porque a base de fusos não estava onde o Android 16 a procura, e isso foi corrigido ([Degrau 5](../roadmap/degrau-5-orca-tela-inicial.md#o-que-mais-se-viu-no-runtime)).

As bibliotecas React Native e Hermes do template oficial têm o mesmo build-id (a identificação do binário) que as do App âncora ([o app](../roadmap/degrau-3-react-native.md#o-app)). O que o template provou vale para o binário que o App âncora usa.

## Fabric e JSI não pediram adaptação; o framework em volta pediu

JSI e Fabric são C++ dentro das bibliotecas do app. Eles chamam o Java por JNI, e isso passa pela ponte do loader. Nenhuma linha do React Native nem do app mudou para o Runtime ([o app](../roadmap/degrau-3-react-native.md#o-app)).

O que travou foi o framework e os serviços em volta. No template, na ordem em que apareceu ([tabela completa](../roadmap/degrau-3-react-native.md#o-que-faltou-na-ordem-em-que-apareceu)):

- A biblioteca AppCompat pede informações de componentes do manifesto ao gerente de pacotes.
- `ViewRootImpl`, a raiz de cada janela, pede propriedades do manifesto e prioridade para a RenderThread (a thread que desenha).
- O React Native consulta o serviço `uimode`, e cada toque num `Pressable` pede o som de toque ao serviço `audio`.
- O campo de texto pede para mostrar o teclado na tela. O Runtime recusa, porque não há teclado na tela.
- A área de transferência precisou de um serviço sobre a do macOS.

Quem pede um serviço e aceita a falta dele segue sem erro. `connectivity`, `autofill` e `accessibility` estavam nessa lista no Degrau 3. Como o framework roda sem um sistema Android completo está em [framework sem o sistema](framework-sem-o-sistema.md).

## A primeira tela: o aviso do próprio React Native engana

O Degrau 3 marcava o primeiro quadro pelo aviso `CONTENT_APPEARED` do React Native. A conferência por imagem mostrou a janela vazia. O aviso sai quando a raiz recebe a primeira View, e o componente `SafeAreaProvider` só monta os filhos depois de saber as margens da tela. Quadro é uma imagem inteira de uma janela do app entregue para exibição.

O marcador passou a ser o quadro entregue depois de o título da tela entrar nela, e o teste compara a imagem com uma referência ([o que é o primeiro quadro](../roadmap/degrau-3-react-native.md#o-que-é-o-primeiro-quadro), [teste](../../tests/degrau-3-react-native/integracao_do_app.py)). Quem mede abertura de app React Native num ambiente novo deve conferir a imagem, e não só o evento.

Como o quadro chega à tela do macOS está em [janela e quadros](janela-e-quadros.md).

## Toque, rolagem e digitação

A camada de hospedeiro converte os eventos do macOS em eventos do Android. O que os testes e o app pediram:

- **Shift, Ctrl e Alt como teclas.** A seleção de texto com Shift e setas não funcionava em campo nenhum. O framework conta com o evento da própria tecla Shift.
- **Rolagem.** O trackpad dá pontos, e a roda do mouse dá linhas. O Runtime entrega pixels inteiros num evento de rolagem de mouse e guarda a fração. A inércia é a do macOS, porque o mouse que o Runtime declara não ativa a inércia do Android ([rolagem](../roadmap/degrau-3-react-native.md#d35-rolagem)).
- **Área de transferência.** Só colar lê o conteúdo. As perguntas "há texto?" usam os tipos, sem ler. Cmd+A, C, X e V chegam ao app como Ctrl ([área de transferência](../roadmap/degrau-3-react-native.md#d37-área-de-transferência)).
- **Ponteiro.** A cada evento de mouse, o framework pede um token do canal de entrada e um ícone de ponteiro. O Runtime dá o token e recusa o ícone: o ponteiro continua sendo a seta do macOS.

Os testes fazem a entrada de dentro do próprio processo do app, sem permissão do sistema e sem tomar o foco. Eles digitam "ação é útil", apagam, selecionam e substituem ([testar um Runtime](testar-um-runtime.md)).

A tela do terminal do App âncora é uma página num WebView, e não um componente React Native ([WebView sobre CEF](webview-sobre-cef.md)). Teclas de controle, colagem e redimensionamento nela foram testados contra um servidor de teste ([relatório do pareamento](../../evidencias/degrau-6/relatorio-do-pareamento.md)), e o dono do projeto os aceitou com o Orca real ([Degrau 6](../roadmap/degrau-6-primeira-entrega.md)).

## Módulos do Expo e o Orca Mobile

Expo é um conjunto de ferramentas e módulos sobre o React Native. O Orca Mobile usa Expo SDK 58. Os módulos dele são bibliotecas e classes Java que pedem coisas que um template não pede. O APK oficial abre sem mudança nele e sem código específico para ele no Runtime ([Degrau 5](../roadmap/degrau-5-orca-tela-inicial.md#descobertas)).

O que os módulos e o Firebase pediram ([tabela completa](../roadmap/degrau-5-orca-tela-inicial.md#d54-o-que-o-app-pediu)):

| Quem pede | O que faltava | Resposta do Runtime |
|---|---|---|
| `expo-task-manager` | Os `meta-data` da aplicação; sem eles o app encerrava | Lidos do manifesto |
| Firebase, ML Kit, `androidx.startup` | Provedores de conteúdo publicados antes de `Application.onCreate` | Entregues pelo gerente de atividades |
| `expo-secure-store` | O cofre de chaves `AndroidKeyStore` | Cofre sobre o Keychain ([isolamento e segredos](isolamento-e-segredos.md)) |
| AsyncStorage | SQLite do Android | O SQLite do AOSP, compilado no Runtime ([ADR 0037](../adr/0037-sqlite-do-aosp-no-libandroid-runtime.md)) |
| `expo-notifications`, Firebase | Permissões e notificações | Decididas pelo manifesto, sem perguntar ([ADR 0038](../adr/0038-permissoes-decididas-pelo-manifesto-sem-perguntar.md)) |
| Tema do app | O modo noturno do sistema | A aparência do macOS |

O Play Services, o conjunto de serviços do Google, responde como ausente. O Runtime não o imita.

Dois casos pedem cuidado. A biblioteca `libexpo-modules-v2.so` só carrega pelo código do app: o `JNI_OnLoad` dela procura uma classe que pede uma biblioteca embutida, e um `System.load` direto encerra o processo, como faria no Android ([descobertas](../roadmap/degrau-2-biblioteca-nativa.md#o-loader)). E o `expo-secure-store` apaga o valor quando o framework responde que a chave não existe. Por isso um cofre que não abre lança outra exceção ([ADR 0030](../adr/0030-cofre-de-chaves-com-chave-mestra-no-keychain.md)).

## O que custa: o Java não vem compilado

O Java começa no nterp, o interpretador rápido do ART, e o JIT compila durante a execução o que mais roda ([estudo](../pesquisa/desempenho-do-java.md), [desempenho](desempenho.md)). Nada vem compilado da instalação, como viria no Android. O código C++ do React Native e o Hermes não dependem disso.

Duas consequências aparecem num app React Native parado:

- O React Native pede um callback a cada quadro enquanto a Activity está retomada, mesmo sem nada para montar. Os `setTimeout` do JavaScript também dependem desse callback ([CPU parado](../roadmap/degrau-3-react-native.md#cpu-parado)). No Android é igual, e aqui cada volta custa mais.
- Com a janela coberta ou minimizada, o relógio de quadros bate a cada 250 ms, e o app continua retomado. Pausar a Activity faria o app encerrar conexões, como se tivesse ido para segundo plano ([ADR 0032](../adr/0032-relogio-de-quadros-lento-com-a-janela-coberta.md)). O preço é um temporizador atrasar até cerca de 265 ms.

A verificação de classes também custava. O Android verifica as classes do sistema ao montar a imagem de boot, que o Runtime não tem. Um patch dispensa a verificação só para as classes do boot classpath, o conjunto de classes do sistema que fica na pasta do Runtime, em que o app não escreve ([`art/0066`](../../patches/art/0066-verificar-so-as-classes-do-app.patch)). Quem decide é o arquivo DEX (o bytecode Java) de onde a classe vem. A primeira versão decidia pelo carregador de classes, e um app também consegue definir classe no carregador do sistema.

## Armadilhas

| Sintoma | Causa | Solução |
|---|---|---|
| Janela vazia no "primeiro quadro" | `CONTENT_APPEARED` sai antes de `SafeAreaProvider` montar os filhos | Marcar pelo conteúdo ([Degrau 3](../roadmap/degrau-3-react-native.md#o-que-é-o-primeiro-quadro)) |
| Seleção com Shift e setas não funciona | Shift não chegava como tecla | A camada de hospedeiro envia a tecla ([Degrau 3](../roadmap/degrau-3-react-native.md#o-que-faltou-na-ordem-em-que-apareceu)) |
| `NullPointerException` na abertura do App âncora | `getApplicationInfo` sem `metaData` | Ler do manifesto ([Degrau 5](../roadmap/degrau-5-orca-tela-inicial.md#d54-o-que-o-app-pediu)) |
| `onConfigurationChanged` nunca roda | O `ActivityThread` descarta configuração sem número de sequência | O Runtime envia o número ([Degrau 5](../roadmap/degrau-5-orca-tela-inicial.md#o-que-mais-se-viu-no-runtime)) |
| O app recusa a página que o servidor manda, cerca de 1 em cada 14 pareamentos | Matriz Java grande vinha com lixo depois de uma coleta: o `madvise` do macOS não zera | [`art/0086`](../../patches/art/0086-objeto-grande-liberado-zerado-no-macos.patch) |
| Um núcleo ocupado em 31% a 41% depois da primeira tecla num campo | O AppKit tentava oferecer senhas salvas, e o sandbox barrava o processo que as lista | Desligar a oferta ([`macos.rs`](../../crates/host/src/hospedeiro/macos.rs)) |
| Rolagem abaixo de 60 quadros por segundo | O macOS atrasava o temporizador comum do relógio de quadros | Temporizador preciso ([correções](../pesquisa/desempenho-do-java.md#o-que-já-foi-corrigido)) |

## Números medidos

Os números são de um MacBook com Apple M4 e macOS 26.7.5, com o JIT, no pacote de `b3485a1`.

| O que | Valor | Onde foi medido |
|---|---|---|
| Abertura do template, arquivos já na memória, até o quadro do React Native | 0,63 s | 2026-12-28 ([Degrau 3](../medicoes/degrau-3.md)) |
| Abertura do Orca Mobile, arquivos já na memória, até a tela inicial | 0,85 s | 2026-12-28 ([Degrau 5](../medicoes/degrau-5.md)) |
| Primeira execução de uma cópia nova do Orca Mobile | 5,00 s | 2026-12-28 ([Degrau 5](../medicoes/degrau-5.md)) |
| Memória 30 s depois de abrir: template e Orca Mobile | 137 MB e 181 MB | 2026-12-28 ([Degrau 3](../medicoes/degrau-3.md), [Degrau 5](../medicoes/degrau-5.md)) |
| Parado, à vista: template e Orca Mobile | 6,6 e 8,7 milhões de instruções por segundo; a meta é de até 25 milhões | 2026-12-28 ([Degrau 3](../medicoes/degrau-3.md), [Degrau 5](../medicoes/degrau-5.md)) |
| Rolagem: Orca Mobile e template | 60,0 e 59,4 quadros por segundo | 2026-12-28 ([Degrau 5](../medicoes/degrau-5.md), [Degrau 3](../medicoes/degrau-3.md)) |
| Trocas de página no Orca Mobile | 59,3 quadros por segundo | 2026-12-28 ([Degrau 5](../medicoes/degrau-5.md)) |
| Thread de interface por quadro do template, mediana: rolagem e animação | 1,5 ms e 0,9 ms | 2026-12-28 ([Degrau 3](../medicoes/degrau-3.md)) |
| Atraso de um `setTimeout` de 1 s com a janela coberta | 56 a 74 ms | 2026-12-28 ([Degrau 3](../medicoes/degrau-3.md)) |

## Sem resposta ainda

- A abertura a frio, depois de reiniciar o Mac, foi medida uma vez só, no Orca Mobile: 2,26 s, para até 3 ([Primeira entrega](../medicoes/primeira-entrega.md#a-abertura-a-frio)).
- Os Degraus 3 e 5 seguem "Em andamento": falta a conferência, no [roteiro de aceite](../roadmap/aceite-da-primeira-entrega.md).
- A tela do App âncora não foi comparada com um Android de verdade. O dono do projeto aceitou o visual como está.
- Câmera, leitura de QR, áudio e notificações push estão fora da primeira entrega. A permissão de câmera volta negada.
- Publicar uma notificação falha, e `CursorWindow` entre processos não existe.
- React Native sem a New Architecture e versões diferentes da 0.88 não foram testados.
- Uma vez, abrir o terminal voltou para a lista de projetos, e a causa não é conhecida ([relatório](../../evidencias/degrau-6/relatorio-do-pareamento.md#o-terminal-que-voltou-à-lista)).

## Onde ler mais

- [Degrau 3: template React Native](../roadmap/degrau-3-react-native.md)
- [Degrau 5: Orca Mobile na tela inicial](../roadmap/degrau-5-orca-tela-inicial.md)
- [O desempenho do Java](../pesquisa/desempenho-do-java.md)
- [App do Degrau 3](../../apps/rn-template/App.tsx) e [teste do Degrau 5](../../tests/degrau-5-orca-tela-inicial/integracao_do_app.py)
- [ADR 0032: relógio lento com a janela coberta](../adr/0032-relogio-de-quadros-lento-com-a-janela-coberta.md)
- [Bibliotecas nativas](bibliotecas-nativas.md)
