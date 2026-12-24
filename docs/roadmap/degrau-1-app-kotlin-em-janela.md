# Degrau 1: app Kotlin mínimo em janela no macOS

**Estado:** Concluído em 2026-12-22 (iniciado em 2026-12-19) · **Prazo:** 3 semanas · **Critério de parada:** 6 semanas · **Ordem:** depois do Degrau B

## Objetivo

O app Kotlin mínimo, instalado por comando, abre em uma janela nativa do macOS, desenha a própria interface e responde a clique, teclado e redimensionamento.

## Depende de

[Degrau B](degrau-b-framework-sem-janela.md) concluído.

## App do Degrau

`apps/hello-kotlin`, o mesmo do Degrau B: texto, botão que incrementa um contador na tela, campo de texto. Emite marcadores de log para clique, texto digitado e tamanho do layout.

## Contexto

- O AOSP publica o código de desenho do framework para hospedeiro, incluindo macOS arm64 na árvore `android16-qpr2-release`, mas só com Skia em CPU e com o uso conhecido de gerar imagens, não de alimentar uma janela viva.
- Texto depende de arquivos de fonte e da configuração de fontes do sistema Android. A origem das fontes segue a decisão da meta P.8.
- **Anotação do Degrau B (2026-12-19), sem código:** o mapa de fontes do sistema do Runtime tem só a Roboto, no layout do Android dentro do pacote (`/system/fonts/Roboto-Regular.ttf`, com `/system/etc/font_fallback.xml` e o legado `/system/etc/fonts.xml`), e o processo do app o monta pelo caminho do próprio framework (`SystemFonts`), como no Degrau B. As fontes de reserva do macOS, decididas no portão P1, entraram neste Degrau ([descobertas](#fontes-de-reserva-do-macos)): a camada de hospedeiro diz que fonte o sistema usa para cada escrita, e o mapa ganha as famílias de reserva, que apontam para esses arquivos. Sem elas, um caractere fora da Roboto sairia como glifo ausente, o comportamento do Android sem fonte de reserva.

## Decisões a tomar no início

- **`MotionEvent` e `KeyEvent` nativos** (anotado no Degrau B, B.6, 2026-12-19, sem decisão nem preparo). O `MotionEvent` do Java é um invólucro do `MotionEvent` nativo do `libinput`: 54 métodos nativos na classe, 52 registrados por `android_view_MotionEvent.cpp` (960 linhas); o `KeyEvent` tem 6, 3 registrados por `android_view_KeyEvent.cpp` (212 linhas: nome e código de tecla, próximo id). Os dois lados:
  - pelo `Input.cpp` do AOSP (`frameworks/native/libs/input`, 1.472 linhas, mais o `input/Input.h`, 1.379), com patches para o macOS: sem as partes de `Parcel` (o `Parcel` do `libbinder`, que o Runtime não tem, [ADR 0010](../adr/0010-binder-parcel-e-fila-de-mensagens-dentro-do-processo.md)), com as constantes dos cabeçalhos que o `aidl` gera de `libs/input/android/os/*.aidl` (`IInputConstants`, `MotionEventFlag`, `PointerCaptureMode`, `PointerIconType`) escritas à mão ou com o `aidl` trazido, e sem os rótulos do evdev do `InputEventLabels.cpp` (619 linhas), que inclui cabeçalhos UAPI do kernel sob GPL, fora pelo [ADR 0002](../adr/0002-zero-gpl-no-runtime.md) e sem mudança sem resposta do dono do projeto. É o código do Android, com o histórico de amostras, os eixos e as transformações de coordenadas; custo de patches em código de terceiros;
  - por nativos próprios no crate `host`, como o `KeyCharacterMap` da B.6 (ADR 0010, seção do `KeyCharacterMap`): só os nativos que o caminho chamar, com o formato de memória do `MotionEvent` reescrito; custo de reescrever e manter o comportamento das 52 funções.

## Metas

| Meta | Resultado | Verificação |
|---|---|---|
| D1.2 | Interface da camada de hospedeiro definida, com implementação macOS e implementação sem janela para testes | ADR da interface; a implementação sem janela passa os testes unitários nos dois sistemas |
| D1.3 | Janela nativa aberta pelo Runtime, com título e ícone do app | Marcador de janela criada; captura de tela mostra a janela |
| D1.4 | A hierarquia de Views é desenhada com Skia em CPU e apresentada na janela, com texto legível | Captura de tela igual à referência, dentro da tolerância |
| D1.5 | Quadros produzidos no ritmo do display, e só quando algo muda | Com o app parado por 10 s, o contador de quadros desenhados não avança |
| D1.6 | Clique do mouse chega ao app como toque | Clique sintético no botão: o contador na tela incrementa e o marcador aparece |
| D1.7 | Teclado chega ao app como teclas e texto, incluindo acentos | Texto sintético com acentuação aparece no campo e no marcador |
| D1.8 | Redimensionar a janela refaz o layout; a densidade da tela é respeitada | Marcador com o novo tamanho; captura de tela nítida em tela de alta densidade |
| D1.9 | Instalador, primeira versão: instalar, executar, listar e remover | O teste instala o APK, executa pelo nome do pacote, lista, remove e confere que a pasta da Instalação sumiu |
| D1.10 | Fechar a janela encerra o processo | Nenhum processo do Runtime 5 s depois de fechar |

D1.2 vem primeiro. D1.9 pode andar junto com as demais.

## Estado das metas

| Meta | Estado | Evidência |
|---|---|---|
| D1.2 | Concluída | `crates/host/src/hospedeiro.rs` (a interface), `hospedeiro/macos.rs` e `hospedeiro/sem_janela.rs` (as implementações), em C em `crates/host/include/host/hospedeiro.h`; o `processo-do-app` (`glue/processo/processo_do_app.cpp`) por `executar --janela`, `--janela-de-teste` ou `--sem-janela`; [ADR 0014](../adr/0014-camada-de-hospedeiro-da-janela.md), proposto; 14 testes unitários em Rust da interface e o programa da D0.5 pelo `processo-do-app` sem janela (`scripts/teste_vm_art.py`); [descobertas](#d12-a-camada-de-hospedeiro-da-janela); verificação local em `evidencias/degrau-1/d1.2-a-d1.5-verificacao-local.log` |
| D1.3 | Concluída | A janela nativa com o rótulo e o ícone do APK, aberta pela sessão de janelas (`SessaoDeJanela.kt`, `Hospedeiro.kt`, `glue/jni/hospedeiro.cpp`); `scripts/teste_janela.py`: a janela descrita lida dela, visível com o primeiro quadro, sem tomar o foco; [descobertas](#d13-e-d14-a-janela-com-a-interface-do-app); verificação local em `evidencias/degrau-1/d1.2-a-d1.5-verificacao-local.log` |
| D1.4 | Concluída | A camada da janela, o `BLASTBufferQueue`, o `Surface` e a `ANativeWindow` do Runtime (`composicao.rs`, `glue/jni/composicao.cpp`, `glue/jni/superficie.cpp`) e o pipeline de CPU com `patches/frameworks/base/0003`; [ADR 0015](../adr/0015-camada-da-janela-e-superficie-do-runtime.md), proposto; `scripts/teste_janela.py`: o quadro entregue igual à referência de `tests/degrau-1-app-kotlin-em-janela/referencias/`, o texto na caixa medida, o botão e o campo onde o layout diz; testes unitários em Rust da camada e das transações; [descobertas](#d13-e-d14-a-janela-com-a-interface-do-app); verificação local em `evidencias/degrau-1/d1.2-a-d1.5-verificacao-local.log` |
| D1.5 | Concluída | O período do relógio de quadros vem da tela da janela (`glue/jni/receptor_de_quadros.cpp`); `scripts/teste_janela.py`: 20 s parado sem quadro e até 0,1% de CPU nos últimos 10 s do repouso (medido de 0,03% a 0,07%), uma invalidação dá um quadro, três no mesmo intervalo dão um; [descobertas](#d15-quadros-só-quando-algo-muda); verificação local em `evidencias/degrau-1/d1.2-a-d1.5-verificacao-local.log` |
| D1.6 | Concluída | A fila de eventos da janela na camada de hospedeiro (`crates/host/src/hospedeiro/eventos.rs`), com o botão esquerdo do mouse como toque; o receptor da janela sobre ela (`glue/jni/receptor_de_entrada.cpp`); o `MotionEvent` e o `KeyEvent` nativos do AOSP (`Input.cpp`, `android_view_MotionEvent.cpp`, `android_view_KeyEvent.cpp`) com `patches/frameworks/native/0001` e `patches/frameworks/base/0004`; as animações do `RenderThread` com `patches/frameworks/base/0005`; `scripts/teste_entrada.py`, sem janela e com a janela nativa: o toque que o app recebe, o contador na tela e o marcador, o arrasto, o CANCEL na perda do foco; testes unitários em Rust da fila e do gesto; [descobertas](#d16-o-clique-como-toque); verificação local em `evidencias/degrau-1/d1.6-verificacao-local.log` |
| D1.7 | Concluída | As teclas e o texto como eventos da janela (`eventos.rs`, `teclas_do_macos.rs`, o `NSTextInputClient` em `macos.rs`); a tecla como `KeyEvent` pelo receptor de entrada e o texto pela `InputConnection` da View com o foco (`ServicoDeEntradaDeTexto.digitar`); os serviços `content` e `clipboard`; `scripts/teste_texto.py`, sem janela e com a janela nativa: "ação é útil" no campo, Backspace, setas, Ctrl+A, Ctrl+C e Ctrl+V, Esc, Enter, uma tecla morta composta pelo macOS, a letra sem editor, e o campo focado com só o cursor piscando; [descobertas](#d17-teclado-e-texto); verificação local em `evidencias/degrau-1/d1.7-verificacao-local.log` |
| D1.8 | Concluída | O tamanho e a escala como eventos da janela (`eventos.rs`, `macos.rs`); a tela, a configuração e a Activity acompanhando (`ServicoDeTarefas.telaMudou`, `ControladorDeAtividade.mudarConfiguracao`, `SessaoDeJanela.mudancasDeTamanho`); a superfície trocada no quadro seguinte (`glue/jni/superficie.cpp`); `scripts/teste_tamanho.py`, sem janela e com a janela nativa: arrasto, mínimo, janela deitada, outra escala, o marcador do app com o tamanho novo e o que a janela mostra antes de o app desenhar; [descobertas](#d18-redimensionar-e-densidade); verificação local em `evidencias/degrau-1/d1.8-verificacao-local.log` |
| D1.9 | Concluída | O comando `apk-runtime`, na raiz do pacote do Runtime (`crates/instalador`), com `instalar`, `executar`, `listar` e `remover`, e o formato da Instalação num crate só (`crates/instalacao`), que a fachada também usa; `scripts/teste_instalador.py`, com o `hello-kotlin.apk` e o pacote de verdade, numa raiz temporária; 20 testes unitários em Rust (o ZIP, o manifesto binário, a tabela de recursos, a assinatura, o nome do pacote, a pasta que não é do Instalador, o app aberto); [descobertas](#d19-o-instalador); verificação local em `evidencias/degrau-1/d1.9-verificacao-local.log` |
| D1.10 | Concluída | O pedido de fim do app como evento da janela, com o prazo de 3 s na camada de hospedeiro (`crates/host/src/hospedeiro/fechamento.rs`); a Activity terminada pelo ciclo de vida (`ServicoDeTarefas.fechar`, `ControladorDeAtividade`); `scripts/teste_fechamento.py`, sem janela e com a janela nativa: o botão de fechar, sair do app, SIGTERM e `Activity.finish`, com `onPause`, `onStop` e `onDestroy`, a preferência do `onStop` no disco, código 0 e nenhum processo; a thread de interface parada, encerrada no prazo com o motivo; a exceção não tratada; [descobertas](#d110-fechar-a-janela-encerra-o-processo); verificação local em `evidencias/degrau-1/d1.10-verificacao-local.log` |

## Descobertas

### Inventário

O inventário está em [`docs/pesquisa/inventario-degrau-1.md`](../pesquisa/inventario-degrau-1.md). O que ele muda no Degrau, com a marcação de lá:

- No Android 16 o `Surface` da janela sai de um `BLASTBufferQueue` sobre o `SurfaceControl` que o `relayout` devolve (leitura de código): o caminho até o primeiro quadro pede nativos de objeto de `SurfaceControl`, de `BLASTBufferQueue` e de `android.view.Surface`, do Runtime, na mesma fronteira do [ADR 0013](../adr/0013-fronteira-de-composicao-no-surfacecontrol.md).
- O pipeline de CPU do `libhwui` de hospedeiro desenha num buffer só e não entrega o quadro (fato, `SkiaCpuPipeline.cpp`): serve para janela viva com um patch de cerca de 40 linhas que troca o buffer a cada quadro e o entrega com a área alterada, sem mudar o desenho.
- O `Surface` do `libhostgraphics` responde sucesso sem fazer nada em `perform` e `lock` (fato): a `ANativeWindow` do Runtime estende o tipo que o JNI espera e sobrescreve tudo o que o caminho usa.
- As cinco direções do início se sustentam (detalhe no inventário). Na direção 3, o `Input.cpp` pede também a troca da tabela de rótulos do evdev por uma gerada do NDK e o sorteio do id de evento no macOS.
- Estimativa: primeira parte (D1.2 a D1.5 e medições) de 10 a 16 dias de trabalho; segunda parte, de 14 a 26; contra 15 dias úteis de prazo e 30 de critério de parada.

### D1.2, a camada de hospedeiro da janela

Fatos conferidos neste MacBook, salvo onde está escrito leitura de código.

**A interface** ([ADR 0014](../adr/0014-camada-de-hospedeiro-da-janela.md), proposto): `crates/host/src/hospedeiro.rs`, em C em `crates/host/include/host/hospedeiro.h`. A tela da janela (pixels, densidade, período do quadro), a janela (abrir com título e ícone em PNG; ela aparece com o primeiro quadro; descrever para os testes), a superfície (uma por janela, até três buffers RGBA, que até o Degrau 2 eram BGRA: tirar um livre com a idade do conteúdo e a espera, entregar, devolver), a contagem e a cópia do último quadro entregue, e o laço da thread principal. Duas implementações: macOS (`hospedeiro/macos.rs`: AppKit na thread principal pelos crates `objc2`, `IOSurface` como conteúdo da camada, a fila principal do libdispatch entre as threads) e sem janela (`hospedeiro/sem_janela.rs`: 720 x 1280 a 320 dpi e 60 Hz, memória comum). A densidade é 160 dpi por ponto da tela do sistema (1 dp = 1 ponto), e a janela abre com 360 x 640 pontos.

**O processo.** `glue/processo/processo_do_app.cpp` (o `processo-do-app` em `system/bin` do pacote) inicia o hospedeiro na thread principal, cria a VM e chama o `main` numa thread de 8 MiB de pilha, e entrega a principal ao laço do hospedeiro. `executar --janela`, `--janela-de-teste` ou `--sem-janela` o escolhe; sem essas opções o processo continua sendo o `dalvikvm`, e os testes dos Degraus 0 e B não mudaram.

**Crates novos** (do crates.io, travados no `Cargo.lock`, conferidos pela varredura de licenças): `objc2` 0.6 (MIT), `objc2-foundation` 0.3 (MIT), `objc2-app-kit`, `objc2-quartz-core` e `objc2-core-foundation` 0.3 (Zlib, Apache-2.0 ou MIT), com as dependências deles (`objc2-encode`, `block2`, `bitflags`, `dispatch2` e outros, todos MIT ou Apache-2.0). IOSurface, Core Foundation, Core Graphics e libdispatch são chamados direto, em C, sem crate.

**Testes:** 14 unitários em Rust da interface (`hospedeiro/testes.rs`: a tela sem janela, a densidade por escala, a troca de buffers com a idade, um tirado por vez, uma superfície por janela, a cópia do último quadro, a janela sem janela, a espera e o máximo de três buffers com uma implementação de buffers sempre em uso) e a conferência das constantes do cabeçalho em C contra o Rust. A implementação sem janela, além de memória e threads, depende da fila de eventos, que usa o `kqueue`: noutro sistema, falta uma implementação da fila antes de ela rodar.

### D1.3 e D1.4, a janela com a interface do app

Fatos conferidos neste MacBook, salvo onde está escrito leitura de código.

**O caminho, visto rodando** ([ADR 0015](../adr/0015-camada-da-janela-e-superficie-do-runtime.md), proposto). A sessão de janelas abre a janela nativa ao adicionar a janela da Activity, com o rótulo (`Hello Kotlin`) e o ícone do APK (o `@drawable/icone` do `hello-kotlin`, um vetor desenhado pelo framework num `Bitmap` de 256 x 256 e entregue em PNG); o `relayout` cria a camada da janela; o `ViewRootImpl` monta o `BLASTBufferQueue` do Runtime e o `Surface`; o `ThreadedRenderer` entrega o `Surface` ao `RenderThread`; o pipeline de CPU do `libhwui` (com `patches/frameworks/base/0003`) tira um `IOSurface`, desenha com o Skia e o entrega; a thread principal o põe como conteúdo da camada da janela. Nenhum pixel é copiado entre o Skia e a janela. O que o caminho pediu, na ordem:

| Parada | Onde | Solução |
|---|---|---|
| `nsecs_t` desconhecido ao compilar | `gui/Surface.h` do `libhostgraphics`, que não inclui o `utils/Timers.h` | A cola inclui o `utils/Timers.h` antes |
| `UnsatisfiedLinkError` em `Hospedeiro.nativeTela` | O teste pede a tela antes de o `libandroid_runtime` carregar | `Hospedeiro` carrega a biblioteca ao iniciar |
| Camada recusada com as flags de criação `0x40404` | `SurfaceControl.Builder` cria oculta por padrão; no Android o gerente de janelas a mostra depois do primeiro desenho | A sessão de janelas cria a camada visível; a janela nativa já aparece só com o primeiro quadro |
| `UnsatisfiedLinkError` em `nativeSetFrameRateSelectionStrategy` | `ViewRootImpl.prepareSurfaces`, os votos de taxa de quadros ao SurfaceFlinger (dVRR) | `ro.view.vrr.enabled=false` no `build.prop`: o display do Runtime não tem taxa variável por camada, como um aparelho sem dVRR |
| `UnsatisfiedLinkError` em `nativeAddTransactionCompletedListener` | `ViewRootImpl.createSyncIfNeeded`, o tempo do primeiro quadro para o `ApplicationStartInfo` (flag `app_start_info_timestamps`, fixa e ligada) | O ouvinte é chamado quando a transação é aplicada (sem SurfaceFlinger, aplicada é concluída), com `TransactionStats` sem cerca de apresentação (a `SyncFence` vazia de um aparelho sem ela); o `nGetDestructor` da `SyncFence` para o processo se for chamado, porque o Runtime não cria cerca. A transação vai junto do quadro pelo `nativeMergeWithNextTransaction`, aplicada quando o quadro daquele número é entregue |
| `UnsatisfiedLinkError` em `Process.setThreadPriority` | O `HandlerThread` do `SurfaceSyncGroupTimer` | A prioridade do Android vira a classe de serviço do macOS da thread (`pthread_set_qos_class_self_np`, `crates/host/src/processo.rs`), sob o teto do processo |
| `UnsatisfiedLinkError` em `nativeSetExtendedRangeBrightness` | `HdrRenderState` no primeiro desenho | Aceita só a razão 1 e 1 (SDR); outra é recusada com o nome |
| `UnsatisfiedLinkError` em `nativeSanitize` | `SurfaceSyncGroup.onTransactionReady` | Sem efeito: as operações que o Runtime atende são todas das que um app pode pedir |
| O texto e o botão debaixo da barra de ação no primeiro quadro | O Android 16 obriga o app com `targetSdk` 35 ou mais a ir de borda a borda: o `PhoneWindow` não ajusta o conteúdo, e o `ActionBarOverlayLayout` passa a altura da barra como inset em vez de encolher o conteúdo (leitura de código, `PhoneWindow.java` linha 2541, `ActionBarOverlayLayout.java` linha 496) | O `hello-kotlin` trata os insets como um app real precisa: `android:fitsSystemWindows` no layout raiz |
| `UnsatisfiedLinkError` em `BinderInternal.handleGc` | O `GcWatcher` no finalizador, depois da primeira coleta de lixo | Anota o instante da coleta; o libbinder também zera a contagem de referências a binders de outros processos, que no Runtime não existem |

Pela leitura, antes de rodar, entraram na `ANativeWindow` o número do próximo quadro (`GET_NEXT_FRAME_ID`, que o `CanvasContext` usa a cada quadro) e o modo de escala `FREEZE`. Ficam recusadas, com o código no log, a pré-alocação de buffers (`ALLOCATE_BUFFERS`, operação 45) e os carimbos de tempo dos quadros (`ENABLE_FRAME_TIMESTAMPS`, operação 25); o `CanvasContext` segue sem elas.

**O teste da meta** (`scripts/teste_janela.py`, programa `services/src/testeNoRuntime/.../TestesDaJanelaNativa.kt`), pelo lançador do pacote, numa Instalação nova, sem janela e com a janela nativa de teste: a janela com o título e o ícone do APK, lidos dela (no macOS, do `NSWindow` e do ícone da aplicação); o quadro entregue à janela, lido do buffer que ela mostra, igual à referência do tamanho dele (`tests/degrau-1-app-kotlin-em-janela/referencias/`: 720 x 1280, o da tela de escala 2 e o do hospedeiro sem janela, e 360 x 640, o da tela de escala 1, a principal deste MacBook hoje); a tinta do texto do recurso dentro da caixa que o layout mediu e em toda a largura da linha; o botão e o campo com tinta nas caixas do layout; abaixo das Views, só o fundo da janela; com a janela nativa, nenhum processo do teste vem para o primeiro plano (`lsappinfo front`, sem permissão de privacidade; a primeira forma do teste exigia que o app em primeiro plano não mudasse e falhou quando o usuário trocou de app durante a verificação).

**Tolerância da comparação**, declarada em `TestesDaJanelaNativa.comparar`: até 2 níveis por canal num pixel e até 0,1% dos pixels além disso. O desenho é o do Skia na CPU, sem nada que varie entre execuções (mesmo código, mesma fonte, mesmo layout, sem animação nem cursor); visto rodando, o quadro sai igual byte a byte (0 pixels diferentes, maior diferença 0, nas execuções desta rodada). A margem só absorve arredondamento de borda com antisserrilhado se o Skia mudar de caminho de rasterização; um glifo trocado ou um elemento deslocado de um pixel passa dela.

### D1.5, quadros só quando algo muda

Fatos conferidos neste MacBook.

O `Choreographer` só pede vsync quando há invalidação, e o relógio de quadros do `host` só bate quando pedido (B.6); o período passou a ser o da tela da janela (o hospedeiro sem janela dá 60 Hz; a tela principal deste MacBook, 60 Hz). No mesmo teste da D1.4: com o app parado, nenhum quadro entregue em 20 s, sem janela e com a janela nativa (a meta pede 10 s); uma invalidação dá um quadro; três invalidações postadas antes do vsync seguinte dão um. A CPU do processo, pelo `proc_pid_rusage` do macOS, nos últimos 10 s do repouso: de 0,03% a 0,07% (limite do teste, 0,1%); no repouso inteiro, até 0,05% sem janela e até 0,25% com a janela nativa. O que roda no repouso é trabalho de uma vez só da abertura, com cada thread identificada em [`docs/medicoes/degrau-1.md`](../medicoes/degrau-1.md): com a janela nativa, a medição de abertura de app do macOS (`libapp_launch_measurement`) por 11 s, enquanto o app não fica ativo, que é o caso da janela de teste; nos dois casos, a limpeza do heap do ART (`HeapTaskDaemon`) e a saída da thread de reserva do `AsyncTask`, 3 s depois do último trabalho. A primeira forma do teste media com o `ps`, que arredonda o tempo de CPU a 10 ms, num repouso de 10 s; um único despertar nos últimos 5 s dava 0,20% e o teste falhava às vezes. O repouso passou a 20 s e a medida ao `proc_pid_rusage`. Não foi conferido se, com a janela que vem para a frente (`--janela`), a medição termina antes: o teste não pode tomar o foco.

### Medições da primeira parte

Em [`docs/medicoes/degrau-1.md`](../medicoes/degrau-1.md) ([`evidencias/degrau-1/medicoes-primeira-parte.txt`](../../evidencias/degrau-1/medicoes-primeira-parte.txt), por `tests/degrau-1-app-kotlin-em-janela/medir-degrau-1.sh`): da linha de comando ao primeiro quadro na janela nativa em 0,92 s (0,82 s sem janela), contra 0,89 s da B.6 até a Activity ociosa; desenho no Skia abaixo de 1 ms por quadro em 360 x 640 e cerca de 1 ms em 720 x 1280, entrega à janela abaixo de 0,1 ms; pico da pegada física de 67,7 MB com a janela, contra 51,4 MB no Degrau B (8,4 MB do desenho e 7,9 MB da janela), e 62,0 MB depois de 60 s parado; parado, nenhuma thread roda depois do trabalho de uma vez só da abertura.

### D1.6: o clique como toque

Decisão tomada: `MotionEvent` e `KeyEvent` pelo `Input.cpp` do AOSP (as direções do [início](#decisões-a-tomar-no-início)). Fatos conferidos neste MacBook.

- **O caminho.** O `NSView` da janela recebe o botão esquerdo, converte para pixels a partir do canto superior esquerdo (o AppKit conta o Y de baixo para cima, em pontos) e põe o toque na fila de eventos do hospedeiro, com o instante do evento passado para o relógio monotônico do Runtime. A fila de mensagens da thread de interface observa o descritor da fila; o receptor da janela monta o `MotionEvent` nativo e chama o `dispatchInputEvent` do framework, sem passar por socket. Como no Android, os MOVE se acumulam num lote com histórico, consumido uma vez por quadro, e DOWN, UP e CANCEL saem na hora, depois do lote em aberto.
- **O gesto é da camada de hospedeiro.** O gesto começa no aperto e acaba na soltura; perder o foco no meio vira CANCEL com `FLAG_CANCELED`, e o resto daquele gesto não chega ao app. A roda e o botão direito ficam fora.
- **O `Input.cpp` pediu um corte a mais que o do inventário:** além do `Parcel`, o `Input.h` tem o `PointerCaptureRequest`, do despachante de entrada, que guarda um `IBinder` do `libbinder`; saiu no mesmo patch. Nenhum cabeçalho do kernel nem licença nova: o `Input.cpp` e os quatro `.aidl` são Apache-2.0, e o `InputEventLabels.cpp` ficou fora do download.
- **O primeiro clique do macOS.** Uma `NSWindow` sem foco guarda o primeiro clique para se ativar e não o entrega à vista. É o comportamento de app nativo, e fica. Por isso o evento sintético com a janela de teste, que não toma o foco, vai direto à vista; o trecho do AppKit entre a janela e a vista só é exercitado pela conferência manual.
- **O `RenderThread` de hospedeiro não animava.** Sem callback de quadro, a animação de toque do botão (o ripple, que anda no `RenderThread`) ficava parada. Com `patches/frameworks/base/0005` ela anda no período do display, e o vsync só bate enquanto há animação: a janela volta a zero quadros depois.
- **Som e vibração do toque.** O display do Runtime se declara sem retorno de toque (`Display.FLAG_TOUCH_FEEDBACK_DISABLED`), e o framework não pede o serviço `audio` nem o de vibração a cada clique.
- **O foco chega ao `input_method`**, que responde que não há método de entrada (`InputBindResult.NO_IME`), até a D1.7.
- **Do clique ao quadro**, com a prioridade reduzida dos testes: mediana de 59 a 87 ms nas execuções desta meta, quase tudo Java no interpretador. Com a prioridade normal, num ensaio de cinco cliques, 34 ms sem janela e 30 ms com a janela nativa; a medição para o registro é do fechamento.

### D1.8: redimensionar e densidade

Fatos conferidos neste MacBook.

- **O caminho.** O `NSWindow` avisa o tamanho ou a escala novos; a camada de hospedeiro põe o evento na fila da janela, e um tamanho que a thread de interface ainda não leu dá lugar ao novo. Lido o evento, a tela do app passa a ser a dele, e o gerente de tarefas manda numa transação só, como o Android: a configuração do processo, a mudança de cada Activity e o tamanho das janelas (`WindowStateResizeItem`), sem marcar arrasto. O `ViewRootImpl` refaz o layout e troca o tamanho do `BLASTBufferQueue`; a superfície do hospedeiro é trocada no próximo buffer tirado, porque o `RenderThread` pode estar no meio de um quadro do tamanho anterior.
- **A Activity é recriada pela regra do Android**, com o código do próprio framework (`SizeConfigurationBuckets`): deitar a janela, mudar a densidade ou cair numa classe de tamanho menor recriam uma Activity que não declara a mudança em `android:configChanges`; um arrasto que não cruza limite dos recursos do app, não. A recriação guarda a janela e o estado das Views (o texto do campo), e perde o que o app só tem na memória (o contador do `hello-kotlin`), como num Android com janelas livres.
- **O que a janela mostra durante o arrasto.** O quadro anterior fica no canto superior esquerdo, sem esticar, e a área que o app ainda não desenhou mostra a cor de fundo do tema do app (a da `TaskDescription`, que o Android usa no mesmo lugar). Conferido pixel a pixel com a thread de interface parada: o Core Animation desenha a camada da janela na memória do próprio processo (`renderInContext`), o que não pede permissão de Gravação de Tela.
- **O período do display também acompanha a tela em que a janela está.** O `RenderThread` do `libhwui` fica com o período da abertura, que só rege o passo das animações dele.
- **O mínimo** da janela é 240 x 320 pontos.
- **Mudar de tela com outra escala** foi testado com o evento feito pelo processo: este Mac tem uma tela só. Numa máquina com duas telas de escala diferente, falta conferir à mão.
- **Quadros durante o arrasto**, com a prioridade reduzida dos testes: de 12 a 31 em 0,96 s. A medição com a prioridade normal é do fechamento.
- **O marcador do tamanho** é do layout do app (`layout: 960x1400 px a 320 dpi`): uma Activity que não declara a mudança não recebe `onConfigurationChanged`, como no Android.

### D1.7: teclado e texto

Fatos conferidos neste MacBook.

- **Texto e tecla são caminhos separados, e nada chega pelos dois.** O `NSView` da janela entrega cada tecla ao sistema de entrada de texto do macOS (`interpretKeyEvents`), que compõe o acento e devolve o texto pronto por `insertText`. O texto vai à View com o foco por `commitText`, na `InputConnection` que o framework entregou ao serviço `input_method`, como faria um método de entrada. Enter, Backspace, Tab, Esc, setas, funções e os atalhos com Ctrl ou Comando vão como `KeyEvent`. Com uma composição em aberto, toda tecla é da composição.
- **Sem editor com o foco**, a letra vira as teclas do teclado virtual do Android, com o caractere, ou um evento só com os caracteres, quando o teclado virtual não tem tecla para ela: o que o `BaseInputConnection` do framework faz.
- **A tecla de um atalho é a do caractere do layout em uso**, não a da posição: Ctrl+C é o C num teclado de qualquer país.
- **A tecla morta foi testada de verdade, sem permissão e sem foco.** Um `NSEvent` feito de um `CGEvent` que nunca é mandado ao sistema passa pela composição do macOS (`´` e `a` dão `á`), desde que o teste ative o contexto de entrada da própria janela. O teste acha uma tecla morta no layout em uso.
- **Perder o foco com teclas apertadas** solta cada uma com `FLAG_CANCELED`, como o `InputDispatcher`.
- **Segurar uma letra repete a letra**, em vez de abrir o painel de acentos do macOS: o painel troca a letra que o app já recebeu.
- **O cursor do campo focado** pisca a cada 500 ms: 20 quadros em 10 s, com só a área dele redesenhada (2 x 25 pixels na tela deste Mac) e cerca de 1% de CPU, com a prioridade reduzida dos testes. O repouso sem quadro nenhum vale sem campo focado ou com a janela sem foco.
- **Serviços que o caminho pediu:** `content` (observadores das configurações de digitação), `clipboard` (neste Degrau, só dentro do processo; a do macOS entrou na [D3.7](degrau-3-react-native.md#d37-área-de-transferência)), o modo de toque e os insets pedidos na sessão de janelas. O `input_method` continua respondendo que não há método de entrada nem teclado na tela.
- **Clicar num campo que já tem texto abre a alça do cursor**, que no Android é uma segunda janela do app: ver [as janelas por cima da Activity](#janelas-por-cima-da-activity).

### D1.10: fechar a janela encerra o processo

Fatos conferidos neste MacBook.

- **Um pedido só, por muitos caminhos.** O botão de fechar, Cmd+W, Cmd+Q, o fim da sessão do macOS, SIGTERM e o Ctrl+C do terminal viram o mesmo evento da janela. O app o trata como o fim da tarefa no Android: o pause avisado de que a Activity está terminando, `onStop` e `onDestroy`; destruída a última Activity, o Runtime espera as gravações pendentes de `SharedPreferences` e sai com 0. `Activity.finish()` segue pelo mesmo caminho. O tempo do pedido até o fim do processo fica entre 0,12 e 0,20 s com o app de teste.
- **O prazo de 3 s** corre numa thread da camada de hospedeiro, porque a thread de interface pode ser a que parou. Vencido, o Runtime encerra o processo com o código 3 e diz na saída de erro se o app não leu o pedido ou se leu e não terminou.
- **Sair do app e o fim da sessão esperam o app** (`NSTerminateLater`); quem termina o processo é ele, ou o prazo.
- **A janela tem uma barra de menus mínima**, com sair (Cmd+Q), fechar (Cmd+W) e minimizar (Cmd+M): sem ela, os atalhos do macOS não existem.
- **Uma exceção que o app não trata encerra o processo**, com a pilha no log e o código 10, como no Android. Antes, a janela ficava na tela sem ninguém para atendê-la.

### D1.9: o Instalador

Fatos conferidos neste MacBook.

- **O APK é lido sem iniciar a VM.** O Instalador lê do arquivo o pacote, o rótulo (inclusive quando é um recurso da tabela `resources.arsc`), a versão e se há assinatura, dos esquemas 1, 2, 3 ou 3.1. Conferir a assinatura é do Degrau 6. Os leitores do ZIP, do XML binário e da tabela de recursos são próprios, em Rust sem `unsafe`; do lado de fora vem só o descompressor `miniz_oxide` (MIT, Zlib ou Apache-2.0), com a dependência `adler2` (0BSD, MIT ou Apache-2.0).
- **A Instalação aparece e some inteira.** Ela é montada numa pasta temporária ao lado do destino e entra por renomeação; na remoção, sai por renomeação antes de ser apagada.
- **`remover` só apaga o que o Instalador criou:** a pasta precisa ter o `instalacao.json` com a marca do formato e o nome do pacote igual ao da pasta. O nome do pacote passa pela regra do Android antes de virar caminho, e `..`, barra e parte vazia são recusados.
- **Com o app aberto, não abre de novo nem remove.** O processo do app mantém travado o arquivo `em-uso` da Instalação, que é a entrada padrão dele, vazia como a de um app no Android: a trava vale até o último processo do app sair, mesmo que o comando que o abriu morra antes.
- **Pacote já instalado é recusado** com a mensagem de que a Atualização manual vem no Degrau 6, e os dados ficam como estavam.
- **A raiz padrão** é `~/Library/Application Support/APK Runtime/Instalacoes`; `--raiz` escolhe outra. Os testes usam uma temporária e conferem que a padrão não muda.
- **O pacote do Runtime** passou a levar os serviços falsos (`system/framework/servicos.jar`) e o comando do Instalador; por isso `scripts/testar` agora empacota depois de compilar os serviços.

### Fontes de reserva do macOS

O que fica pronto: um texto fora da Roboto usa as fontes do próprio macOS, sem glifo ausente (`crates/host/src/fontes.rs`; `scripts/teste_fontes.py`; verificação local em `evidencias/degrau-1/fontes-verificacao-local.log`). Fatos conferidos neste MacBook.

- **O sistema escolhe a fonte de cada escrita.** A camada de hospedeiro pergunta ao Core Text, para 27 escritas na ordem do mapa de fontes do AOSP, que fonte ele usa para uma amostra naquele idioma, e acrescenta ao `font_fallback.xml` uma família por escrita. O framework monta o mapa pelo caminho dele, sem código novo do lado do Android. Os arquivos aparecem em `/system/fonts/reserva`, só para leitura, e são lidos de onde estão: nada é copiado.
- **O mesmo ideograma sai com a fonte de cada idioma:** `直` em japonês usa a Hiragino Sans, e em chinês, a Hiragino Sans GB.
- **A PingFang não serve.** A fonte de chinês do macOS guarda os contornos num formato só da Apple (a tabela `hvgl`), que o FreeType não lê: os ideogramas sairiam em branco. O Runtime confere se a fonte tem contorno ou imagem que o FreeType desenhe e, se não tiver, usa a alternativa do próprio macOS (Hiragino Sans GB e STHeiti).
- **O emoji funciona inteiro.** A Apple Color Emoji guarda os desenhos em PNG, que o FreeType lê: o emoji sai colorido, e uma sequência (`👩‍💻`) vira um glifo só.
- **Perguntar ao macOS leva de 33 a 37 ms**, numa thread que corre junto com a partida da VM e termina antes de alguém ler o mapa. O custo medido na abertura, em dez execuções alternadas com e sem as fontes, foi de 13 ms com a prioridade normal e nenhum com a reduzida; a pegada física sobe 3,5 MB. Os dois ficam abaixo do limite combinado (50 ms ou 10 MB), e a lista entra inteira, sem carregar sob demanda.
- **Só com o hospedeiro de janela.** Com o `dalvikvm`, o mapa continua só com a Roboto, e os testes dos Degraus 0 e B não mudam.
- **O negrito dessas escritas é sintetizado** pelo Android a partir do peso normal: só uma fonte por escrita entra no mapa.

### Janelas por cima da Activity

O que fica pronto: a alça do cursor, a barra de copiar e colar, os menus e os diálogos aparecem dentro da janela do app (`SessaoDeJanela.kt`, `crates/host/src/hospedeiro/janelas.rs`; `scripts/teste_janelas_filhas.py`; verificação local em `evidencias/degrau-1/janelas-filhas-verificacao-local.log`). Não estava nas metas: a D1.7 mostrou que clicar num campo com texto já abre uma segunda janela, e sem ela o app caía. Fatos conferidos neste MacBook.

- **O lugar é o do Android.** A sessão de janelas calcula onde cada janela fica com o `WindowLayout` do próprio framework, o mesmo cálculo do `WindowManagerService`, e a janela presa a outra (menu, alça) segue o lugar dela. A ordem também é a do Android: cada janela com as presas a ela logo acima, pelo tipo.
- **O toque vai à janela certa pelas regras do `InputDispatcher`:** a mais alta que recebe toque naquele ponto; o gesto inteiro fica com quem recebeu o começo; o diálogo toma também o toque fora dele, que o fecha sem chegar à Activity; e a barra de copiar só recebe na parte desenhada, porque a janela dela é maior. O teclado vai à mais alta que aceita o foco, e volta à Activity quando ela fecha.
- **O que está abaixo de um diálogo escurece** no valor que o tema pede (`dimAmount`), e a sombra do diálogo aparece em volta dele. O teste confere os pixels da foto da janela, sem janela e com a nativa.
- **Redimensionar com um diálogo aberto** o leva para o meio da tela nova.
- **Um menu (`PopupMenu`) pediu mais duas coisas,** achadas depois do commit das janelas, por um teste só dele ([`evidencias/degrau-1/menus-verificacao-local.log`](../../evidencias/degrau-1/menus-verificacao-local.log)). A animação de saída compara a identidade da janela (`getWindowId`). E toda lista mede a velocidade do dedo a cada toque (`VelocityTracker`): entrou o `VelocityTracker.cpp` do `libinput`, um arquivo do mesmo projeto do AOSP do `Input.cpp`, sem dependência nova. Sem ele, o primeiro toque numa lista derrubava o app.
- **Uma janela pode fechar antes de o primeiro quadro dela terminar.** O aviso do fim do desenho chega depois da remoção, e a sessão de janelas o recusava, o que derrubava o app com a máquina carregada. Como no Android, o aviso agora é ignorado; o teste passou dez vezes seguidas com cinco processos ocupando a CPU.
- **A lista suspensa de um `Spinner`** usa a mesma janela e a mesma lista do menu, e não tem teste próprio. A rolagem continua fora do escopo e não foi testada.
- **Um diálogo sem campo de texto fecha a conexão do campo de baixo sem avisar o `input_method`.** As letras iam para a conexão fechada e se perdiam. Agora o serviço pergunta ao `InputMethodManager` do app se ela ainda vale, e, se não vale, elas viram teclas para a janela com o foco.
- **A lupa de texto não aparece.** Ao arrastar a alça, o Android mostra uma lupa, feita com uma cópia dos pixels da janela (`PixelCopy`). O `libhwui` de hospedeiro ignorava esse pedido sem responder; com `patches/frameworks/base/0006` ele responde com erro, e o framework descarta a lupa e segue o arrasto. Um app que chame `PixelCopy` recebe o mesmo erro.

### Preparo do fechamento

- **O teste de integração** é `tests/degrau-1-app-kotlin-em-janela/integracao.sh`: três vezes seguidas, pelo comando do Runtime e com a janela nativa de teste, instala, executa, clica três vezes, digita "ação é útil", redimensiona, fecha e remove. Confere o que cada comando diz, o que a janela mostra contra as imagens de referência, os marcadores do app na ordem, o código de saída, os processos e a pasta apagada. Leva 10 s. A verificação local passa a rodá-lo quando o Degrau for marcado como concluído ([`evidencias/degrau-1/integracao-tres-voltas.log`](../../evidencias/degrau-1/integracao-tres-voltas.log)).
- **A conferência manual** está em [`degrau-1-conferencia-manual.md`](degrau-1-conferencia-manual.md): os oito passos com o comando exato e, à parte, o que nenhum teste automático alcança.
- **As medições** estão em [`docs/medicoes/degrau-1.md`](../medicoes/degrau-1.md): 30,5 ms do clique ao quadro, 14,6 ms da tecla ao quadro e 59,5 quadros por segundo com a borda arrastada.
- **O marcador do texto digitado** (`campo: ...`), que [o app do Degrau](#app-do-degrau) pedia, faltava no `hello-kotlin` e entrou.
- **O pedido de devolver memória.** Depois de destruir ou recriar uma Activity, o framework pede ao alocador que devolva o que está sem uso (`ActivityThread.nPurgePendingResources`). O nativo faltava, e cada recriação deixava um erro no log, sem outro efeito. Agora o pedido vai ao alocador do macOS.

### Correções da revisão

Quatro revisores leram o código da segunda parte antes do fechamento. Cada achado foi reproduzido com um teste que falha antes de ser corrigido; o que cada teste dizia está em [`evidencias/degrau-1/revisao-reproducoes.txt`](../../evidencias/degrau-1/revisao-reproducoes.txt).

- **Atalho repetido.** Soltar o Ctrl antes do C deixava o C preso, e a cópia seguinte era ignorada em silêncio; com o Comando, acontecia sempre. A tecla agora é solta pela posição dela no teclado, e a soltura que o macOS não avisa vem quando o Comando sobe.
- **Texto digitado logo depois de o app trocar o do campo.** Não estava na revisão: apareceu ao testar o texto do painel de emoji. Quando o app muda o texto de um campo com foco, como um app de mensagens que o limpa ao enviar, o framework troca a conexão do campo e descarta o que chega até a nova valer. Nesse intervalo o texto vai como teclas, e nada se perde.
- **Tecla depois de um acento à espera.** Enter, Tab, Backspace e setas se perdiam com um acento por completar. O app recebe o acento e depois a tecla.
- **Diálogo aberto no `onCreate` ou no `onResume`** ficava atrás da janela da Activity. A janela da Activity fica sempre embaixo das outras dela.
- **Janela escondida no meio de um toque** ficava com o gesto pela metade e sem saber que perdeu o foco. Recebe o cancelamento e o aviso.
- **Abertura numa tela de escala diferente da anunciada.** O app desenhava numa densidade e o clique chegava noutra. A tela da janela é informada assim que ela abre. Este Mac tem uma tela só: testado com a escala sintética.
- **Quadro a caminho da janela** podia ser redesenhado antes de aparecer. O buffer só volta a ficar livre quando outro toma o lugar dele. O arrasto continua em 59 quadros por segundo, e o clique, em 32 ms.
- **O que a janela mostra passou a ser conferido pela foto dela,** e não pelo último quadro entregue: com a janela em branco, o teste da D1.3 e da D1.4 passava. A foto também é comparada a cada tamanho e escala da D1.8 e, na integração, com duas imagens de referência: ao abrir e depois de tudo o que o usuário fez.
- **Os testes da D1.7 conferem o marcador do próprio app,** e os das janelas por cima da Activity tomam a vaga da tela, como os outros que abrem janela nativa.

### Fica para depois

- **A lupa de texto e o `PixelCopy`**, que pedem a cópia dos pixels da superfície e camadas presas à da janela (o que o `SurfaceView` também pede). A camada presa existe, mas mostrá-la é recusado com o nome (ADR 0015).
- **A animação de abrir e fechar de um diálogo e a transparência da janela inteira** (`LayoutParams.alpha`), que no Android são do gerente de janelas: a janela aparece e some de uma vez, opaca onde o app a desenha opaca.
- **Janelas de sistema**, como o toast: recusadas com o nome.

## Inventário dos serviços falsos e dos nativos (atualizado no Degrau 1)

O inventário da [B.8](degrau-b-framework-sem-janela.md#inventário-dos-serviços-falsos-b8) com o que o Degrau 1 acrescentou, conferido contra as classes compiladas, as tabelas de registro da cola e as classes do framework por `scripts/teste_inventario_de_servicos.py`; a tabela da B.8 fica como o registro do fechamento do Degrau B. Cada serviço estende a classe gerada da interface, e os métodos atendidos são os que a classe do Runtime sobrescreve; todos os outros falham com `MetodoNaoAtendido`, com o nome do serviço e do método.

### Serviços falsos

| Serviço | Classe do Runtime | Interface | Métodos atendidos | Falham de propósito | Testes de contrato |
|---|---|---|---|---|---|
| `servicemanager` | `RegistroDeServicos` | `android.os.IServiceManager` | `getService`, `checkService`, `getService2`, `checkService2`, `addService`, `listServices`, `isDeclared`, `getDeclaredInstances` | 8 | `TestesDoRegistro` (B.3) |
| `permissionmgr` | `ServicoDePermissoes` | `android.permission.IPermissionManager` | `getSplitPermissions`, `checkPermission`, `shouldShowRequestPermissionRationale` | 30 | `TestesDoLeitorDeApk` (B.4), `TestesDosServicosDoApp` (D5.4) |
| `activity` | `ServicoDeAtividades` | `android.app.IActivityManager` | `attachApplication`, `finishAttachApplication`, `checkPermissionForDevice`, `getContentProvider`, `setRenderThread`, `broadcastIntentWithFeature`, `publishContentProviders`, `registerReceiverWithFeature`, `unregisterReceiver`, `getMemoryInfo`, `getMyMemoryState`, `getHistoricalProcessExitReasons`, `setProcessStateSummary` | 254 | `TestesDoProcessoDoApp` (B.5), `TestesDaJanela` (B.6), `RoteiroDoRnTemplate` (D3.3), `TestesDosServicosDoApp` (D5.4) |
| `package` | `ServicoDePacotes` | `android.content.pm.IPackageManager` | `getPackagesForUid`, `getApplicationInfo`, `getPackageInfo`, `notifyDexLoad`, `hasSystemFeature`, `getSdkSandboxPackageName`, `getActivityInfo`, `getReceiverInfo`, `getServiceInfo`, `getProviderInfo`, `queryProperty`, `getInstallSourceInfo`, `getInstallerPackageName`, `getPermissionControllerPackageName`, `queryIntentContentProviders`, `queryIntentReceivers`, `resolveContentProvider`, `resolveIntent` | 206 | `TestesDoProcessoDoApp` (B.5), `TestesDaJanela` (B.6), `TestesDoLeitorDeApk` (D3.1), `TestesDosServicosDoApp` (D5.4), `TestesDosServicosDoApp` (D5.4) |
| `activity_task` | `ServicoDeTarefas` | `android.app.IActivityTaskManager` | `getActivityClientController`, `startActivity` | 96 | `TestesDaJanela` (B.6), `TestesDosServicosDoApp` (D5.4) |
| (do `activity_task`) | `ControladorDeAtividade` | `android.app.IActivityClientController` | `reportSizeConfigurations`, `activityResumed`, `activityIdle`, `activityRelaunched`, `finishActivity`, `activityPaused`, `activityDestroyed`, `setTaskDescription`, `getDisplayId` | 60 | `TestesDaJanela` (B.6; D1.8: quando a Activity é recriada; D1.10: o fim dela), `TestesDoTamanho` (D1.8), `TestesDoFechamento` (D1.10) |
| `window` | `ServicoDeJanelas` | `android.view.IWindowManager` | `openSession`, `setInTouchMode`, `getCurrentAnimatorScale`, `hasNavigationBar` | 154 | `TestesDaJanela` (B.6) |
| (do `window`) | `SessaoDeJanela` | `android.view.IWindowSession` | `addToDisplayAsUser`, `relayout`, `relayoutAsync`, `finishDrawing`, `updateRequestedVisibleTypes`, `onRectangleOnScreenRequested`, `reportSystemGestureExclusionChanged`, `setInsets`, `setOnBackInvokedCallbackInfo`, `getWindowId`, `remove` | 31 | `TestesDaJanela` (B.6), `TestesDaJanelaNativa` (D1.3 e D1.4: a janela nativa e a camada no `relayout`), `TestesDoTamanho` (D1.8), `TestesDasJanelasFilhas` (as janelas por cima da Activity) |
| (da sessão de janelas) | `IdentidadeDaJanela` | `android.view.IWindowId` | nenhum: só identifica a janela | 3 | `TestesDaJanela` e `TestesDasJanelasFilhas` (as janelas por cima da Activity) |
| `display` | `ServicoDeTelas` | `android.hardware.display.IDisplayManager` | `getDisplayInfo`, `getDisplayIds`, `getPreferredWideGamutColorSpaceId`, `getOverlaySupport`, `registerCallbackWithEventMask` | 59 | `TestesDaJanela` (B.6) |
| `input_method` | `ServicoDeEntradaDeTexto` | `com.android.internal.view.IInputMethodManager` | `addClient`, `getImeTrackerService`, `startInputOrWindowGainedFocusAsync`, `showSoftInput`, `hideSoftInput` | 33 | `TestesDaJanela` (B.6), `TestesDaEntrada` (D1.6: o foco da janela), `TestesDoTexto` (D1.7: o texto pela `InputConnection`), `TestesDaJanela` (D3.6) |
| `content` | `ServicoDeConteudo` | `android.content.IContentService` | `registerContentObserver`, `unregisterContentObserver` | 39 | `TestesDaJanela` (D1.7), `TestesDoTexto` (D1.7) |
| `clipboard` | `ServicoDeAreaDeTransferencia` | `android.content.IClipboard` | `setPrimaryClip`, `clearPrimaryClip`, `getPrimaryClip`, `getPrimaryClipDescription`, `hasPrimaryClip`, `hasClipboardText`, `addPrimaryClipChangedListener`, `removePrimaryClipChangedListener` | 4 | `TestesDaJanela` (D1.7), `TestesDoTexto` (D1.7), `RoteiroDoRnTemplate` (D3.7: a do sistema) |
| `input` | `ServicoDeEntrada` | `android.hardware.input.IInputManager` | `getInputDeviceIds`, `getInputDevice`, `getVelocityTrackerStrategy`, `registerInputDevicesChangedListener`, `setPointerIcon` | 75 | `TestesDaJanela` (B.6), `TestesDaEntrada` (D1.6: a tela de toque), `TestesDaJanela` e `TestesDaEntrada` (D3.5: o mouse) |
| `user` | `ServicoDeUsuarios` | `android.os.IUserManager` | `isUserUnlockingOrUnlocked`, `isUserUnlocked` | 103 | `TestesDaJanela` (B.6), `TestesDosServicosDoApp` (D5.4) |
| `uimode` | `ServicoDeModoDeInterface` | `android.app.IUiModeManager` | `getCurrentModeType`, `addCallback`, `getContrast`, `getForceInvertState`, `getNightMode` | 23 | `TestesDaJanela` (D3.3), `TestesDosServicosDoApp` (D5.4) |
| `audio` | `ServicoDeAudio` | `android.media.IAudioService` | `playSoundEffect` | 276 | `TestesDaJanela` (D3.4) |
| `connectivity` | `ServicoDeConectividade` | `android.net.IConnectivityManager` | `getActiveNetwork`, `getActiveNetworkInfo`, `getActiveLinkProperties`, `getNetworkInfo`, `getLinkProperties`, `getNetworkCapabilities`, `getAllNetworks`, `getAllNetworkInfo`, `isActiveNetworkMetered`, `getRestrictBackgroundStatusByCaller`, `getEnabledConnectivityManagerFeatures`, `getProxyForNetwork`, `requestNetwork`, `listenForNetwork`, `releaseNetworkRequest` | 78 | `TestesDosServicosDoApp` (D5.7) |
| `notification` | `ServicoDeNotificacoes` | `android.app.INotificationManager` | `areNotificationsEnabled`, `getPackageImportance`, `getZenMode`, `createNotificationChannels`, `getNotificationChannel`, `getNotificationChannels`, `deleteNotificationChannel`, `setNotificationDelegate`, `getNotificationDelegate`, `cancelAllNotifications`, `getAppActiveNotifications` | 160 | `TestesDosServicosDoApp` (D5.7), `RoteiroDoOrcaMobile` (D5.9) |
| `power` | `ServicoDeEnergia` | `android.os.IPowerManager` | `acquireWakeLock`, `releaseWakeLock` | 69 | `TestesDosServicosDoApp` (D5.7) |
| `keystore2` | `ServicoDoCofre` | `android.system.keystore2.IKeystoreService` | `getSecurityLevel`, `getKeyEntry`, `updateSubcomponent`, `listEntries`, `listEntriesBatched`, `getNumberOfEntries`, `deleteKey`, `grant`, `ungrant` | 3 | `TestesDoCofre`, `RoteiroDoCofre` (D5.5) |
| (do `keystore2`) | `ServicoDoCofre$Nivel` | `android.system.keystore2.IKeystoreSecurityLevel` | `generateKey`, `importKey`, `importWrappedKey`, `createOperation` | 4 | `TestesDoCofre` (D5.5) |
| (do `keystore2`) | `ServicoDoCofre$Operacao` | `android.system.keystore2.IKeystoreOperation` | `updateAad`, `update`, `finish`, `abort` | 2 | `TestesDoCofre` (D5.5) |

### Nativos do caminho da janela

Os nativos que a cola registra no caminho da janela, e quantos da classe ficam sem registro e falham pelo nome (`UnsatisfiedLinkError`). Os de `android.view.MotionEvent` (50 de 54) e `android.view.KeyEvent` (3 de 6), e os 7 de `android.view.VelocityTracker`, são os do AOSP, registrados pelas fontes de `core/jni`; do `MotionEvent` ficam fora os dois que passam o evento por um `Parcel`.

| Classe | Nativos atendidos | Falham de propósito |
|---|---|---|
| `android.view.SurfaceControl` | `nativeCreate`, `nativeCopyFromSurfaceControl`, `nativeGetHandle`, `nativeGetNativeSurfaceControlFinalizer`, `nativeCreateTransaction`, `nativeGetNativeTransactionFinalizer`, `nativeApplyTransaction`, `nativeMergeTransaction`, `nativeClearTransaction`, `nativeSanitize`, `nativeSetTransformHint`, `nativeSetFlags`, `nativeSetExtendedRangeBrightness`, `nativeReparent`, `nativeSetWindowCrop`, `nativeAddTransactionCompletedListener` | 112 |
| `android.view.SurfaceSession` | `nativeCreate`, `nativeDestroy` | 0 |
| `android.hardware.OverlayProperties` | `nGetDestructor`, `nCreateDefault`, `nIsCombinationSupported`, `nSupportMixedColorSpaces` | 3 |
| `android.hardware.SyncFence` | `nGetDestructor` | 6 |
| `android.graphics.BLASTBufferQueue` | `nativeCreate`, `nativeDestroy`, `nativeUpdate`, `nativeIsSameSurfaceControl`, `nativeGetSurface`, `nativeMergeWithNextTransaction`, `nativeApplyPendingTransactions`, `nativeSetApplyToken`, `nativeSetTransactionHangCallback`, `nativeSetWaitForBufferReleaseCallback` | 5 |
| `android.view.Surface` | `nativeIsValid`, `nativeRelease`, `nativeDestroy` | 19 |
| `android.view.DisplayEventReceiver` | `nativeInit`, `nativeGetDisplayEventReceiverFinalizer`, `nativeScheduleVsync`, `nativeGetLatestVsyncEventData` | 0 |
| `android.view.InputChannel` | `nativeOpenInputChannelPair`, `nativeGetFinalizer`, `nativeDispose`, `nativeDup`, `nativeGetToken` | 3 |
| `android.view.InputEventReceiver` | `nativeInit`, `nativeDispose`, `nativeFinishInputEvent`, `nativeConsumeBatchedInputEvents` | 3 |
| `android.view.KeyCharacterMap` | `nativeDispose`, `nativeGetKeyboardType`, `nativeGetCharacter`, `nativeGetDisplayLabel`, `nativeGetNumber`, `nativeGetEvents` | 8 |
| `android.app.ActivityThread` | `nPurgePendingResources` | 1 |
| `android.os.Process` | `getElapsedCpuTime`, `getFreeMemory`, `getTotalMemory`, `setArgV0Native`, `sendSignal`, `sendSignalQuiet`, `setThreadPriority` | 30 |
| `com.android.internal.os.BinderInternal` | `getContextObject`, `handleGc` | 7 |

## Fora do escopo

- Bibliotecas nativas do app (Degrau 2).
- Rolagem, gestos de vários dedos, arrastar e soltar.
- Editor de método de entrada completo: composição de texto para idiomas asiáticos fica para depois da Primeira entrega.
- Conferência de assinatura e Atualização manual (Degrau 6). O Instalador aqui recusa APK sem assinatura, e só.
- Desenho por GPU.
- Lançador `.app`. Aqui o app é iniciado por comando.

## Testes unitários

- Camada de hospedeiro: conversão de coordenadas e de densidade, tabela de teclas, conversão de eventos de mouse em toque.
- Agendamento de quadros: sem mudança não há quadro; uma invalidação gera um quadro; várias no mesmo intervalo geram um.
- Instalador: criação do layout da Instalação, pacote já instalado, APK inválido, remoção com dados presentes, nome de pacote malicioso (com separador de caminho).
- Serviços falsos novos de janela, display e entrada: um teste de contrato por método atendido.

## Validação

- **Automática, verificação local:** instala e executa o app, compara a captura de tela, injeta clique, texto e redimensionamento, confere os marcadores e a ausência de processo residual.
- **Manual:**
  1. Instalar o APK de teste pelo comando. Esperado: mensagem com o pacote e a pasta da Instalação.
  2. Executar. Esperado: janela com texto, botão e campo; texto nítido.
  3. Clicar no botão três vezes. Esperado: contador em 3.
  4. Digitar "ação é útil" no campo. Esperado: texto igual.
  5. Redimensionar a janela. Esperado: layout acompanha, sem área preta nem conteúdo esticado.
  6. Deixar parado por um minuto e olhar o Monitor de Atividade. Esperado: uso de CPU perto de zero.
  7. Fechar. Esperado: nenhum processo do Runtime.
  8. Remover. Esperado: pasta da Instalação apagada.

## Guardrails do Degrau

- Nenhuma chamada a API do macOS fora da camada de hospedeiro.
- O código de desenho do AOSP entra por patch mínimo; a apresentação na janela é código próprio.
- O Instalador não aceita caminho de APK que não seja arquivo local.

## Definição de concluído

Além da lista comum em [`qualidade.md`](../qualidade.md):

- [x] D1.2 a D1.10 concluídas.
- [x] ADR da interface da camada de hospedeiro aceito.
- [x] Memória e tempo de abertura registrados em `docs/medicoes/`, sem meta neste Degrau.
- [x] Roteiro manual executado, os oito passos com o resultado esperado. Quem roda é o coordenador, por decisão do dono do projeto de 2026-12-19.

## Riscos e saída

| Risco | Saída |
|---|---|
| O código de desenho de hospedeiro do AOSP não serve para janela viva | Escrever a ponte entre a hierarquia de Views e o Skia diretamente; registrar em ADR |
| O desenho exercita partes do ART que o conjunto DEX não cobriu | Corrigir no porte do ART, com teste novo no conjunto DEX do Degrau 0 |
| Texto não desenha por falta de fontes ou de dados de idioma | Depende da decisão da meta P.8; sem ela este Degrau não fecha |

## Registro de conclusão

| Campo | Valor |
|---|---|
| Data | 2026-12-22 |
| Commit | `ab82b51` (conferência com a janela na frente) e `2c5a35e` (as três verificações, já com a primeira parte do Degrau 2); este registro entrou no commit de fechamento |
| Saída da verificação local | Verde três vezes seguidas, 272 testes de script, a integração do Degrau em três voltas a cada uma: [`evidencias/degrau-1/conferencia-2026-12-22.txt`](../../evidencias/degrau-1/conferencia-2026-12-22.txt) |
| Memória e abertura | Pico de 71,0 MB de pegada física; primeiro quadro em 0,77 s, com a abertura quente. A abertura a frio, como `qualidade.md` a define, começa no Degrau 3 ([`docs/medicoes/degrau-1.md`](../medicoes/degrau-1.md)) |
| Conferência | Rodada pelo coordenador em 2026-12-22, com o Mac cedido pelo dono do projeto: os oito passos com o resultado esperado, mostrados a ele, com imagens. ADRs 0014 e 0015 aceitos por ele no mesmo dia |
