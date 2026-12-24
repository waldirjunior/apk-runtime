# Janela, desenho e Quadros

Este guia responde como a tela de um app Android aparece numa janela do macOS, como a entrada chega ao app, e o que faltou para chegar a 60 Quadros por segundo.

Estado: apps abrem numa Janela nativa, desenham na CPU, recebem clique, rolagem, teclado e texto com acento, e redimensionam; nas trocas de página do Orca Mobile, o app público que o projeto usa como alvo, ainda faltam alguns Quadros por segundo.

## O problema

No Android, um app não desenha na tela. Ele desenha num `Surface`, uma fila de buffers, e outro processo, o SurfaceFlinger, junta os buffers de todos os apps. O gerente de janelas do `system_server` diz onde cada janela fica. A entrada vem do kernel por um despachante. No macOS não há nenhuma dessas peças.

Do lado do macOS há outras regras. O AppKit, a biblioteca de janelas, só aceita janela e eventos na thread principal do processo, e o laço dele não volta. Um `CALayer` é a unidade que o sistema compõe na tela. Um `IOSurface` é um bloco de memória que um `CALayer` mostra sem cópia.

O projeto põe tudo o que fala com o sistema atrás de uma interface, a Camada de hospedeiro ([`hospedeiro.rs`](../../crates/host/src/hospedeiro.rs), [ADR 0014](../adr/0014-camada-de-hospedeiro-da-janela.md)). Ela tem a implementação do macOS e uma sem janela, para testes. Como o framework sobe até o `onResume` está em [framework-sem-o-sistema.md](framework-sem-o-sistema.md).

## O AppKit fica na thread principal e a VM em outra

O processo do app com janela é um executável próprio ([`processo_do_app.cpp`](../../glue/processo/processo_do_app.cpp)). Ele inicia a Camada de hospedeiro na thread principal, cria a VM numa segunda thread e deixa a principal no laço do AppKit. A segunda thread vira a thread de interface do Android.

A pilha dessa thread tem 8 MiB. Uma thread nova no macOS nasce com 512 KiB, pouco para o interpretador.

Rodar a VM na thread principal foi recusado: a janela congelaria com o Java ocupado.

```mermaid
flowchart LR
    subgraph P["Thread principal"]
        W["NSWindow, menus, eventos"]
        L["CALayer com o IOSurface"]
    end
    subgraph U["Thread de interface"]
        F["Framework: entrada, layout, Choreographer"]
    end
    subgraph R["RenderThread"]
        S["Skia na CPU"]
    end
    W -- "fila de eventos" --> F
    F -- "lista de desenho" --> S
    S -- "Quadro no IOSurface" --> L
```

## O Skia desenha na CPU direto no IOSurface

O framework desenha com o `libhwui`, que usa o Skia, a biblioteca de desenho 2D do Android. O AOSP tem um `libhwui` de hospedeiro com um caminho só de CPU, feito para gerar imagens. Ele tirava um buffer uma vez e nunca entregava o resultado.

O [patch 0003](../../patches/frameworks/base/0003-pipeline-de-cpu-entrega-quadros-a-janela.patch) faz o caminho tirar um buffer por Quadro, desenhar nele e entregar. Nenhuma linha de desenho muda. O patch também informa a idade do buffer, ou seja, há quantos Quadros ele foi usado. Com isso, o framework redesenha só a área alterada.

O buffer é um `IOSurface`. Entregar um Quadro é pôr o `IOSurface` como conteúdo do `CALayer`, na thread principal ([`macos.rs`](../../crates/host/src/hospedeiro/macos.rs)). Nenhum pixel é copiado entre o Skia e a janela. Há até três buffers por superfície. Um buffer só é reusado quando outro tomou o lugar dele na janela e o sistema já não o lê.

Para o `libhwui` chegar a esses buffers, o Runtime implementa a `ANativeWindow`, a interface nativa de um `Surface` ([`superficie.cpp`](../../glue/jni/superficie.cpp)). Ele também implementa o `SurfaceControl` e o `BLASTBufferQueue`, as peças que no Android falam com o SurfaceFlinger ([ADR 0013](../adr/0013-fronteira-de-composicao-no-surfacecontrol.md)). Aqui o buffer vai direto à janela.

O projeto não usa a GPU para desenhar o app. A medição mostrou que o desenho não é o gargalo ([abaixo](#chegar-a-60-quadros-por-segundo-foi-difícil)).

### As cores

O pixel de um `Bitmap` do Android é RGBA, e as bibliotecas nativas dos apps leem nessa ordem. No macOS o Skia usa BGRA por padrão. O build fixa o Skia em RGBA (`SK_R32_SHIFT=0` no [`CMakeLists.txt`](../../compilacao/CMakeLists.txt)), e o `IOSurface` usa o mesmo formato. Assim nada converte o Quadro, e o Skia fica no caminho rápido dele ([ADR 0015](../adr/0015-camada-da-janela-e-superficie-do-runtime.md)). O alfa é pré-multiplicado.

## Cada Janela do app é uma Camada

Um app Android pede várias janelas: a da Activity, diálogos, menus, a alça do cursor. No Runtime há uma Janela nativa só, e cada Janela do app é uma Camada dentro dela ([`janelas.rs`](../../crates/host/src/hospedeiro/janelas.rs)). O Core Animation compõe as Camadas, sem o Runtime redesenhar.

O `WindowLayout` do próprio framework calcula o lugar de cada uma. O toque vai à janela certa pelas regras do despachante de entrada do Android. Abrir uma `NSWindow` para cada diálogo foi recusado, porque foco e toque passariam a seguir as regras do macOS.

Esta peça não estava planejada. Clicar num campo com texto abre a alça do cursor, que é uma segunda janela, e o app caía ([Degrau 1](../roadmap/degrau-1-app-kotlin-em-janela.md#janelas-por-cima-da-activity)).

A página de um WebView é uma Camada atrás da janela que a contém ([ADR 0023](../adr/0023-camada-da-pagina-atras-da-janela-do-app.md), [webview-sobre-cef.md](webview-sobre-cef.md)). O `SurfaceView` fica com a área vazia, e o app continua.

## Entrada

Tudo o que a janela recebe entra numa fila única, na ordem de chegada ([`eventos.rs`](../../crates/host/src/hospedeiro/eventos.rs)). A thread de interface observa essa fila como o Android observa o canal de entrada.

**Clique e rolagem.** O botão esquerdo vira toque. O AppKit conta o eixo Y de baixo para cima, em pontos, e o Runtime converte para pixels a partir do alto. Os objetos `MotionEvent` e `KeyEvent` são os do AOSP, compilados do `libinput` com um [patch pequeno](../../patches/frameworks/native/0001-input-sem-parcel-no-macos.patch). Reescrever os cerca de 50 métodos nativos do `MotionEvent` foi recusado. A roda e o trackpad viram rolagem de mouse, com a inércia do macOS.

**Texto e tecla são dois caminhos.** Cada tecla passa pelo sistema de entrada de texto do macOS, que compõe o acento e devolve o texto pronto. O Runtime entrega o texto à View com foco pela `InputConnection`, como um teclado do Android faria ([`ServicoDeEntradaDeTexto.kt`](../../services/src/main/kotlin/apkruntime/servicos/ServicoDeEntradaDeTexto.kt)). Enter, Backspace, setas e atalhos vão como `KeyEvent`. Sem editor com foco, o texto vira teclas. Nada chega pelos dois caminhos.

Três defeitos apareceram. Um acento à espera da letra engolia Enter e setas. Soltar o Comando antes da letra deixava a tecla presa. E, quando o app limpava o campo depois de enviar, o texto digitado logo depois se perdia.

**Atalhos e menus.** No Mac se copia com Comando e no Android, com Ctrl. Comando com A, C, X e V chega ao app como Ctrl. Os outros atalhos com Comando chegam com a tecla Meta. A barra de menus do macOS é mínima: sair, fechar e minimizar. Os menus do app são Janelas do app.

**Área de transferência.** O Serviço falso de área de transferência fala com o `NSPasteboard` ([`ServicoDeAreaDeTransferencia.kt`](../../services/src/main/kotlin/apkruntime/servicos/ServicoDeAreaDeTransferencia.kt)). As perguntas do framework sobre o conteúdo não o leem. O texto de outro app só é lido quando o app cola. Os testes usam uma área própria.

## O relógio de Quadros

No Android, o `Choreographer` pede um vsync (o sinal de cada atualização da tela) só quando há o que fazer. O Runtime dá esse sinal com um temporizador do `kqueue`, em múltiplos do período da tela ([`quadros.rs`](../../crates/host/src/quadros.rs)). Sem pedido, o temporizador fica desarmado. Um app Kotlin parado não produz Quadro nenhum, e o teste da [D1.5](../roadmap/degrau-1-app-kotlin-em-janela.md#d15-quadros-só-quando-algo-muda) confere isso.

A `RenderThread`, que desenha, tem um temporizador próprio para animações que andam sem a thread de interface, como o efeito de toque num botão. O `libhwui` de hospedeiro não animava. O [patch 0005](../../patches/frameworks/base/0005-callbacks-de-quadro-no-renderthread-de-hospedeiro.patch) trouxe os callbacks do Android.

## Chegar a 60 Quadros por segundo foi difícil

A meta é de 60 Quadros por segundo em rolagem e animação. Parte do que faltava era defeito do Runtime e parte era da medição.

**O que a primeira leitura mostrou.** O template do React Native deu 58,5 na rolagem e 59,5 na animação ([Degrau 3](../medicoes/degrau-3.md#fluidez)). O Orca Mobile deu 50,8 na rolagem e 56,8 nas trocas de página ([Degrau 5](../medicoes/degrau-5.md#fluidez)). O desenho na CPU cabia com folga nos 16,7 ms. A suspeita registrada no Degrau 3 foi a carga da máquina.

**Erros de medição.**

- A animação do template não podia passar de 59,5. A cada volta, 360 graus e 0 graus dão a mesma imagem, e não há Quadro novo a entregar.
- O teste de rolagem invertia o sentido, e a lista parava por um instante.
- No Orca Mobile, a rolagem batia no fim da página e parava. O teste foi ajustado.
- A CPU em porcentagem depende da frequência do processador. O mesmo trabalho deu de 0,76% a 3,13% ([desempenho.md](desempenho.md)).

**Defeito no relógio.** O Runtime pedia ao macOS um temporizador comum. O macOS junta temporizadores para economizar energia e os atrasa em até meio Quadro. A opção `NOTE_CRITICAL` pede precisão. Com ela, o Orca Mobile foi de 55,8 para 59,9 e o template, de 53,2 para 59,1 ([estudo](../pesquisa/desempenho-do-java.md#o-que-já-foi-corrigido)). Com a janela coberta, a folga continua.

**Defeito na RenderThread.** Ela esperava a hora do Quadro numa `condition_variable`, que o macOS também adia. O efeito de toque num botão ficava entre 30 e 44 Quadros por segundo. O [patch 0066](../../patches/frameworks/base/0066-espera-precisa-no-renderthread.patch) troca a espera pela fila da Camada de hospedeiro, com o temporizador preciso. O botão chegou a 60.

**O que sobrou.** Em 2026-12-24, a rolagem do Orca Mobile batia 60,0. A do template ficava em 58,95, e as trocas de página, em 57,4. Um protótipo de interpretador mais rápido devolve parte das trocas de página, e não muda o template ([Os Quadros que faltam](../pesquisa/desempenho-do-java.md#os-quadros-que-faltam)). Esse interpretador, o nterp, entrou em `main` depois dessas medidas.

**Por que não Skia sobre Metal.** O plano previa passar o desenho para a GPU se a meta falhasse. Numa janela em escala 2 de quase a tela toda, com 4,9 milhões de pixels, o desenho na CPU teve mediana de 2,9 ms. Um jogo ou um mapa poderia mudar essa resposta.

Vários números do projeto foram tirados com a máquina carregada, e as medições dizem isso.

## Janela coberta: o relógio desacelera

O React Native pede um callback a cada Quadro enquanto a Activity está na frente, haja ou não o que desenhar. Os `setTimeout` do JavaScript disparam nele ([react-native-e-hermes.md](react-native-e-hermes.md)).

Pausar a Activity quando a janela é coberta faria o app fechar conexões. Parar o relógio pararia os temporizadores. A escolha foi bater uma vez a cada 250 ms enquanto ninguém vê a janela, sem mudar o ciclo de vida ([ADR 0032](../adr/0032-relogio-de-quadros-lento-com-a-janela-coberta.md)). Quem informa é o `occlusionState` da `NSWindow`.

A primeira forma só desacelerava o `Choreographer`, e uma animação sem fim na `RenderThread` continuava a 60 ([patch 0065](../../patches/frameworks/base/0065-ritmo-da-janela-no-renderthread.patch)). O processo também declara uma atividade ao macOS, para sair do App Nap, que afrouxa os temporizadores de apps escondidos.

## Redimensionar

A `NSWindow` avisa o tamanho ou a escala novos, e o evento entra na fila da janela. Um tamanho que o app ainda não leu dá lugar ao mais novo. O Runtime monta a configuração nova e a manda ao app numa transação, como o Android ([`ServicoDeTarefas.kt`](../../services/src/main/kotlin/apkruntime/servicos/ServicoDeTarefas.kt)).

A regra do framework decide se a Activity é recriada. Numa recriação, o app perde o que só tinha na memória, como num Android com janelas livres. Enquanto o app não desenha o tamanho novo, o Quadro anterior fica no canto superior esquerdo, sem esticar, e o resto mostra a cor de fundo do tema.

A densidade é de 160 dpi por ponto do macOS, então 1 dp é 1 ponto. A janela abre com 360 x 640 pontos e não encolhe além de 240 x 320 ([Degrau 1, D1.8](../roadmap/degrau-1-app-kotlin-em-janela.md#d18-redimensionar-e-densidade)).

## Fontes

O pacote traz só a Roboto. Para as outras escritas, a Camada de hospedeiro pergunta ao Core Text, a biblioteca de texto do macOS, qual fonte ele usa para cada uma de 27 escritas. Ela acrescenta essas fontes ao mapa de fontes do Android ([`fontes.rs`](../../crates/host/src/fontes.rs)). Os arquivos são lidos do lugar, sem cópia.

A PingFang, a fonte de chinês do macOS, guarda os contornos num formato que o FreeType, o rasterizador do Android, não lê. Os ideogramas saíam em branco. O Runtime confere se a fonte pode ser desenhada e, se não puder, usa outra do próprio macOS.

## Armadilhas

| Sintoma | Causa | Solução |
|---|---|---|
| Rolagem perde Quadros com a máquina livre | O macOS junta e atrasa temporizadores comuns | `NOTE_CRITICAL` em [`quadros.rs`](../../crates/host/src/quadros.rs) |
| Efeito de toque entre 30 e 44 Quadros por segundo | `condition_variable` adiada na `RenderThread` | [Patch 0066](../../patches/frameworks/base/0066-espera-precisa-no-renderthread.patch) |
| Efeito de toque parado no primeiro Quadro | O `RenderThread` de hospedeiro ignorava callbacks de Quadro | [Patch 0005](../../patches/frameworks/base/0005-callbacks-de-quadro-no-renderthread-de-hospedeiro.patch) |
| Animação a 60 com a janela coberta | A `RenderThread` tinha relógio próprio | [Patch 0065](../../patches/frameworks/base/0065-ritmo-da-janela-no-renderthread.patch) |
| Quem pede um `PixelCopy` espera para sempre | O `Readback` de hospedeiro ignorava o pedido | [Patch 0006](../../patches/frameworks/base/0006-pixelcopy-de-hospedeiro-responde-com-erro.patch) |
| O primeiro toque numa lista derruba o app | Faltava o `VelocityTracker` nativo | Compilado do AOSP ([Degrau 1](../roadmap/degrau-1-app-kotlin-em-janela.md#janelas-por-cima-da-activity)) |
| Diálogo aberto no `onCreate` fica atrás da Activity | A ordem de chegada virava ordem das Camadas | A janela da Activity fica sempre embaixo ([`janelas.rs`](../../crates/host/src/hospedeiro/janelas.rs)) |
| Depois de um Ctrl+C, a cópia seguinte é ignorada | A soltura da tecla era casada com as modificadoras do momento | Soltar pela posição da tecla ([`eventos.rs`](../../crates/host/src/hospedeiro/eventos.rs)) |
| Teste verde com a janela em branco | O teste lia o último buffer entregue, e não o que a janela mostrava | Fotografar as Camadas ([correções da revisão](../roadmap/degrau-1-app-kotlin-em-janela.md#correções-da-revisão)) |
| Até meio núcleo gasto num campo de texto | O AppKit tentava oferecer senhas e o sandbox recusava, sem parar | `NSAutoFillHeuristicsEnabled` desligado em [`macos.rs`](../../crates/host/src/hospedeiro/macos.rs) |

## Números medidos

| O que | Valor | Onde foi medido |
|---|---|---|
| Linha de comando até o primeiro Quadro, app Kotlin | 0,77 s | MacBook arm64, 2026-12-22, [Degrau 1](../medicoes/degrau-1.md) |
| Do clique ao Quadro com o efeito | 30,5 ms | [Degrau 1](../medicoes/degrau-1.md) |
| Da tecla ao Quadro com a letra | 14,6 ms | [Degrau 1](../medicoes/degrau-1.md) |
| Quadros por segundo arrastando a borda, app Kotlin | 59,5 | [Degrau 1](../medicoes/degrau-1.md) |
| Rolagem do Orca Mobile | 60,0 Quadros por segundo | Apple M4, macOS 26.7.5, 2026-12-24, [estudo](../pesquisa/desempenho-do-java.md#comparação) |
| Rolagem do template do React Native | 58,95 Quadros por segundo | Idem |
| Trocas de página do Orca Mobile | 57,4 Quadros por segundo | Idem |
| Desenho na CPU, Orca Mobile em escala 2, 360 x 640 pontos | mediana 2,7 ms, percentil 95 3,2 ms | [Os Quadros que faltam](../pesquisa/desempenho-do-java.md#os-quadros-que-faltam) |
| Desenho na CPU, template em 1440 x 850 pontos, escala 2 | mediana 2,9 ms, percentil 95 5,1 ms | Idem |
| CPU do template com a janela coberta | 0,10% de um núcleo | Apple M4, [ADR 0032](../adr/0032-relogio-de-quadros-lento-com-a-janela-coberta.md) |

## Sem resposta ainda

- O relógio de Quadros é um temporizador, sem ligação com o vsync real da tela. O efeito de fase entre os dois não foi medido.
- O `IOSurface` é criado sem espaço de cor declarado. A fidelidade numa tela de gama larga não foi conferida.
- Duas telas com escalas diferentes só foram testadas com eventos feitos pelo próprio processo.
- O botão direito, o movimento do ponteiro sem botão e arrastar arquivos para a janela não chegam ao app.
- A composição de texto de idiomas asiáticos não aparece no campo antes de ser confirmada. A janela de candidatos não acompanha o cursor ([`macos.rs`](../../crates/host/src/hospedeiro/macos.rs)).
- A animação de abrir e fechar diálogos, o toast e o conteúdo de um `SurfaceView` não existem.
- Só a implementação do macOS existe, e a fila e o relógio usam o `kqueue` ([windows-e-linux.md](windows-e-linux.md)).
- A CPU com o Orca Mobile parado e à vista continua alta para quem não desenha nada ([desempenho.md](desempenho.md)).

## Onde ler mais

- [Degrau 1: app Kotlin em janela](../roadmap/degrau-1-app-kotlin-em-janela.md).
- [ADR 0014](../adr/0014-camada-de-hospedeiro-da-janela.md), a Camada de hospedeiro e a entrada.
- [ADR 0015](../adr/0015-camada-da-janela-e-superficie-do-runtime.md), Camadas e superfície.
- [ADR 0032](../adr/0032-relogio-de-quadros-lento-com-a-janela-coberta.md), a janela coberta.
- [Estudo do desempenho do Java](../pesquisa/desempenho-do-java.md).
- [Camada de hospedeiro do macOS](../../crates/host/src/hospedeiro/macos.rs).
