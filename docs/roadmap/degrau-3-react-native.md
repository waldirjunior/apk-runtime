# Degrau 3: template React Native New Architecture

**Estado:** Em andamento (iniciado em 2026-12-22) · **Prazo:** 4 semanas · **Critério de parada:** 8 semanas · **Ordem:** depois do Degrau 2

## Objetivo

Um app React Native 0.88 com New Architecture chega à primeira tela no macOS, aceita toque, rolagem e digitação, e as medições de desempenho são feitas. É o Degrau que decide se o projeto segue.

## Depende de

[Degrau 2](degrau-2-biblioteca-nativa.md) concluído.

## App do Degrau

`apps/rn-template`: app React Native 0.88, Hermes, Fabric e TurboModules ligados, compilado localmente em modo release para arm64. Uma tela com texto, botão com contador, campo de texto, lista rolável de 200 itens, uma animação contínua que pode ser ligada e desligada, e um botão que cola o conteúdo da área de transferência no campo. Marcador de log em cada interação e no primeiro quadro.

As versões de React Native e Hermes são as mesmas do Orca Mobile `android-v0.0.78`.

## Contexto

- Não há evidência pública de React Native New Architecture rodando neste tipo de runtime. O apksim morre antes de carregar `libreactnative.so`.
- O trabalho pesado do React Native está em C++ e JavaScript; o Java faz a ponte e monta as Views.

## Metas

| Meta | Resultado | Verificação |
|---|---|---|
| D3.1 | As bibliotecas do React Native carregam pelo SoLoader | Marcador depois do ponto em que o apksim falha: `MainApplication.onCreate` termina |
| D3.2 | O Hermes executa o bundle do app | Marcador emitido pelo JavaScript |
| D3.3 | O Fabric monta a árvore de Views e a primeira tela é desenhada | Marcador de primeiro quadro; captura de tela igual à referência |
| D3.4 | Toque e clique chegam aos componentes | Clique sintético no botão: contador incrementa |
| D3.5 | Rolagem por roda e por trackpad | Rolagem sintética: o último item da lista fica visível |
| D3.6 | Digitação no campo de texto, com acentos, seleção e apagar | Texto sintético aparece no campo e no marcador |
| D3.7 | Colar da área de transferência do macOS | O texto posto na área de transferência aparece no campo |
| D3.8 | A animação roda sincronizada com o display e para quando desligada | Contador de quadros avança com a animação ligada e para com ela desligada |
| D3.9 | Script de medição pronto e medições registradas | Arquivo em `docs/medicoes/degrau-3.md` com os cinco campos de [`qualidade.md`](../qualidade.md) |
| D3.10 | Portão P4 | Decisão do dono do projeto registrada neste arquivo |

## Estado das metas

| Meta | Estado | Evidência |
|---|---|---|
| D3.1 | Pronta | Marcador `MainApplication.onCreate: fim`, na primeira execução; `tests/degrau-3-react-native/integracao_do_app.py` |
| D3.2 | Pronta | Marcador `bundle: executado pelo Hermes`, emitido pelo JavaScript; mesmo teste |
| D3.3 | Pronta | O quadro do marcador `primeiro quadro` tem o conteúdo do React Native, conferido por imagem ([o que é o primeiro quadro](#o-que-é-o-primeiro-quadro)), e a janela é igual a `tests/degrau-3-react-native/referencias/rn-template-*.png`, sem janela (720 x 1280) e na janela nativa (360 x 640); mesmo teste |
| D3.4 | Pronta | Três cliques sintéticos, o contador na View e nos marcadores; mesmo teste |
| D3.5 | Pronta | Trackpad até o item 200 e roda de volta ao primeiro, com os marcadores da lista; `TestesDaEntrada` (o evento que o app recebe) e os testes da fila em `crates/host/src/hospedeiro/eventos.rs`; [descobertas](#d35-rolagem) |
| D3.6 | Pronta | "ação é útil", apagar, selecionar com Shift e setas e trocar a seleção; mesmo teste e `TestesDoTexto` |
| D3.7 | Pronta | O texto copiado por outro app chega ao campo pelo botão, e Cmd+A, C, X e V funcionam; mesmo teste e `TestesDaJanela`; [descobertas](#d37-área-de-transferência) |
| D3.8 | Pronta, com ressalva | Quadros com a animação ligada e nenhum com ela desligada; mesmo teste. A CPU parado não chega a 0%, e bate a meta: [descobertas](#cpu-parado) |
| D3.9 | Pronta, menos a abertura a frio | [`medicoes/degrau-3.md`](../medicoes/degrau-3.md), refeita com o JIT em 2026-12-28. Memória, CPU parado e processos residuais batem a meta. A rolagem fica em 59,4 quadros por segundo. A abertura depois de reiniciar o Mac espera três reinicializações, com `medir-abertura-a-frio.sh` |
| D3.10 | Pronta | Decidido pelo dono do projeto em 2026-12-24: [seguir, com o nterp e o JIT agora](#portão-p4) |

## Descobertas

### O app

- **As bibliotecas são as do Orca Mobile.** O React Native 0.88.1 e o Hermes 260318099.0.5 dos AARs oficiais têm o mesmo build-id que `libreactnative`, `libhermesvm`, `libjsi`, `libfbjni` e `libhermestooling` do APK `android-v0.0.78`. O que funciona aqui é o binário que o Orca Mobile usa.
- **O build cabe em 2 núcleos** e não espera a trava: `scripts/compilar-rn-template` leva cerca de 4 minutos do zero e nada se nenhuma entrada mudou. Do template, mudam o `compileSdk`, as build-tools e o NDK, que são os do projeto, e o Gradle é o 9.4.1 do próprio template, fixado em `fontes.json`: o plugin do React Native é em Kotlin 2.2, que não lê a biblioteca do Gradle instalado.
- **Licenças conferidas em 2026-12-22:** os 86 módulos Maven do APK (Apache-2.0, MIT e BSD-3-Clause) e os 18 pacotes npm que entram no bundle (MIT) estão na lista do G1.
- **Nenhuma linha do React Native nem do app mudou para acomodar o Runtime.**

### O que faltou, na ordem em que apareceu

O Degrau 5 parte desta tabela.

| O que faltou | Quem chama | O que se fez |
|---|---|---|
| `IPackageManager.getServiceInfo` | AppCompat, ao abrir a Activity (`AppLocalesMetadataHolderService`) | Responde os componentes do manifesto, com os irmãos `getActivityInfo`, `getReceiverInfo` e `getProviderInfo`; o desligado só com a flag |
| `IPackageManager.queryProperty` | `ViewRootImpl`, ao criar a janela | As propriedades da aplicação, lidas do manifesto; as de componente falham com o nome |
| `IActivityManager.setRenderThread` | `HardwareRenderer` | Aceito sem efeito: não há outro app com quem disputar prioridade |
| Serviço `uimode` | `AndroidInfoModule` do React Native | `ServicoDeModoDeInterface`: aparelho comum, contraste padrão |
| Serviço `audio`, `playSoundEffect` | `SoundManagerModule`, a cada toque num `Pressable` | `ServicoDeAudio`: os sons de toque estão desligados |
| `IInputMethodManager.showSoftInput` e `hideSoftInput` | `ReactEditText`, ao ganhar e perder o foco | Recusados: não há teclado na tela |
| Tecla Shift como tecla | `ArrowKeyMovementMethod`: a seleção com Shift e setas não funcionava em campo nenhum | A camada de hospedeiro manda Shift, Ctrl e Alt também como teclas |
| Rolagem | `ReactScrollView` | `ACTION_SCROLL` de mouse, abaixo |
| `InputChannel.nativeGetToken` | `ViewRootImpl.updatePointerIcon`, em todo evento de mouse | Um Binder por canal |
| `IInputManager.setPointerIcon` | Idem | Recusado: o ponteiro continua a ser a seta do macOS |
| Área de transferência do sistema | `ClipboardModule` | O serviço passou a ser sobre a do macOS, abaixo |

Pedidos e ausentes, sem impedir nada, porque quem chama aceita a falta: `accessibility`, `autofill`, `connectivity`, `content_capture`, `graphicsstats`, `netstats`, `network_management`, `platform_compat`, `sensitive_content_protection_service`, `textservices` e `voiceinteraction`. Da `ANativeWindow`, as operações 25 (tempos dos quadros) e 45 (pré-alocação) continuam recusadas.

O loader e os shims não precisaram de nenhuma mudança.

### D3.5, rolagem

- **Os pixels são os do sistema.** O trackpad dá pontos, e a roda, linhas, que valem 40 pontos cada. A camada de hospedeiro entrega pixels inteiros e guarda a fração para a rolagem seguinte; o eixo do evento é a fração que o app volta a multiplicar pelo fator dele (64 dp).
- **A inércia não se soma.** O Android 16 dá uma inércia própria à rolagem de um mouse (`DifferentialMotionFlingHelper`), mas só se o dispositivo declara o alcance do eixo. O mouse do Runtime não declara, e fica a inércia do macOS.
- **Com Shift, o macOS já troca o eixo da roda.** O evento vai sem o Shift: com ele, o `HorizontalScrollView` leria o eixo vertical, que veio vazio.

### D3.7, área de transferência

- **Só colar lê.** As perguntas do framework (há conteúdo? há texto?) usam os tipos do `NSPasteboard`, sem o conteúdo. O texto só é lido em `getPrimaryClip`.
- **O que o app copia volta inteiro para ele**, com o que não é texto, enquanto ninguém copiar outra coisa. Para os outros apps vai o texto.
- **Os testes usam uma área com nome próprio**, e pedir a do usuário num teste derruba o processo.
- **Quem ouve mudanças** só é avisado do que o próprio app copia. Avisar do que os outros copiam fica para quando um app precisar.
- **Cmd+A, C, X e V chegam como Ctrl.** Os outros atalhos com o Comando, Cmd+Z entre eles, continuam chegando com a tecla Meta.

### O que é o primeiro quadro

É o quadro entregue à janela depois de o título da tela, um `Text` do React Native, entrar nela. O marcador `primeiro quadro` do app sai na entrega desse quadro, e o teste de integração guarda a imagem dele e a compara com a referência da tela pronta, a lista incluída. Só fica de fora a faixa da barra de rolagem, que a lista mostra ao aparecer e apaga depois.

O aviso do próprio React Native (`ReactMarker`, `CONTENT_APPEARED`) não serve: ele sai quando a raiz recebe a primeira View, e o `SafeAreaProvider` só monta os filhos depois de saber as margens. O quadro seguinte a esse aviso é só o fundo. O marcador usava esse aviso até a conferência por imagem mostrar a janela vazia.

### Janela coberta

Com a janela toda coberta ou minimizada, o relógio de quadros bate devagar e o app continua retomado, com o foco e os temporizadores dele ([ADR 0032](../adr/0032-relogio-de-quadros-lento-com-a-janela-coberta.md)). O roteiro da integração confere o contador, a animação, o temporizador de 1 s e a volta ao ritmo da tela, e que o `AppState` só muda ao fechar.

### CPU parado

Com o app visível e nada mudando, 6,6 milhões de instruções por segundo com o JIT, quase tudo na thread de interface, e 12,4 com o nterp; nenhum quadro é desenhado. A meta é de até 25 milhões. Antes do nterp eram [34 milhões](../../evidencias/desempenho/medicoes.txt). A causa é do React Native: `FabricUIManager.DispatchUIFrameCallback` (`ReactAndroid/src/main/java/com/facebook/react/fabric/FabricUIManager.java`, no método `schedule`) pede um callback a cada quadro enquanto a Activity está retomada, haja ou não o que montar. No Android é igual; aqui cada volta passava pelo interpretador. Os `setTimeout` do JavaScript também dependem de um callback por quadro (`JavaTimerManager.TimerFrameCallback`). Com a janela à vista, o portão P4 decidiu baixar o preço de cada volta, com o Java mais rápido, e o nterp já o fez; com ela coberta, ele cai com o [relógio lento](#janela-coberta).

### Portão P4

Decidido pelo dono do projeto em 2026-12-24, com o [estudo do desempenho do Java](../pesquisa/desempenho-do-java.md) em mãos. O que ficou decidido:

- **O projeto segue**, com um Degrau de otimização: o nterp e o JIT entram agora, antes do fim da Primeira entrega. O estudo recomendava só o nterp agora, e deixava escritos o risco alto e o prazo aberto do JIT. O arquivo desse Degrau é da frente React Native.
- **Skia sobre Metal e a imagem de boot AOT não estavam entre as opções.** O estudo não as recomendou: o desenho não é o gargalo, e a abertura a frio ainda não foi medida.
- **A meta de CPU parado** passou de 1% de um núcleo para até 25 milhões de instruções por segundo ([o porquê](../plano.md#5-orçamento-de-desempenho)).

## Fora do escopo

- Módulos Expo (Degrau 5).
- WebView (Degrau 4).
- Rede. O app do Degrau não faz requisição.
- Otimização. Se as medições ficarem fora da meta, o trabalho vira Degrau próprio, decidido no portão P4.

## Testes unitários

- Shims acrescentados neste Degrau: um caso de conformidade por função nova.
- Serviços falsos novos (área de transferência, método de entrada): contrato por método.
- Camada de hospedeiro: conversão de rolagem do trackpad em gesto, incluindo inércia; leitura e escrita da área de transferência.
- Script de medição: dado um registro de processos e de quadros sintético, o script produz os cinco campos corretos.

## Validação

- **Automática, verificação local:** compila o app, instala, executa, confere marcadores e captura de tela, injeta clique, rolagem, texto e colagem; registra as medições.
- **Manual**, com os comandos exatos em [`degrau-3-conferencia-manual.md`](degrau-3-conferencia-manual.md); o que ainda falta conferir está no [aceite da Primeira entrega](aceite-da-primeira-entrega.md):
  1. Reiniciar o Mac, instalar e abrir o app. Esperado: primeira tela em até 3 s.
  2. Clicar no botão, rolar a lista até o fim, digitar "ação é útil", colar um texto copiado de outro app. Esperado: cada ação funciona como em um app nativo.
  3. Ligar a animação e observar por 30 s. Esperado: movimento contínuo, sem engasgo visível.
  4. Desligar a animação, deixar parado um minuto, olhar o Monitor de Atividade. Esperado: CPU perto de zero, memória dentro da meta.
  5. Rodar o script de medição. Esperado: arquivo de medições gerado.
  6. Fechar. Esperado: nenhum processo do Runtime.

## Medições e metas

| Medida | Meta | Se não bater |
|---|---|---|
| Memória | até 700 MB (este app, sem WebView, deve ficar bem abaixo) | Trabalho obrigatório antes do Degrau 5 |
| CPU parado | até 25 milhões de instruções por segundo, com a janela à vista ([meta trocada no P4](#portão-p4); era abaixo de 1% de um núcleo) | Idem |
| Abertura a frio | até 3 s | Degrau próprio de imagem de boot AOT antes do Degrau 5 |
| Fluidez | 60 quadros por segundo | Degrau próprio de Skia sobre Metal antes do Degrau 5 |
| Processos residuais | zero | Corrigir neste Degrau |

## Guardrails do Degrau

- O app é compilado do fonte localmente. Nenhum APK de React Native pronto é versionado.
- Nenhuma alteração no código do React Native para acomodar o Runtime. Se o app precisa de mudança para funcionar, o defeito é do Runtime.
- As medições que fecham meta são feitas com a máquina sem outro trabalho pesado em execução, e o arquivo de medição registra isso.

## Definição de concluído

Além da lista comum em [`qualidade.md`](../qualidade.md):

- [ ] D3.1 a D3.10 concluídas.
- [ ] Medições registradas, com a data e o commit.
- [x] Portão P4 decidido: seguir ou parar, e quais Degraus de otimização entram antes do Degrau 5.
- [x] Se algum Degrau de otimização entrou, o arquivo dele existe em `roadmap/` no mesmo formato: o [Degrau J](degrau-j-java-mais-rapido.md).
- [ ] Roteiro manual executado pelo dono do projeto.

### O que falta para fechar

Conferido em 2026-12-24, no `main` de `2e619ff`. O código e as metas do Degrau estão prontos.

| O que falta | De quem depende |
|---|---|
| A abertura a frio, em três reinicializações do Mac, com `medir-abertura-a-frio.sh` | Medida, com alguém para reiniciar |
| A rolagem do `rn-template` fica em 59,4 quadros por segundo, com e sem o JIT, para a meta de 60 ([medida](../medicoes/degrau-3.md#2026-12-28-com-o-jit)) | Decisão do dono do projeto: aceitar o desvio |
| O roteiro de conferência, agora no [aceite da Primeira entrega](aceite-da-primeira-entrega.md) | Conferência do coordenador |
| O teste de integração em três verificações locais seguidas, e o registro de conclusão | Coordenador: a verificação só roda o teste de um Degrau marcado como concluído. Chamado à parte em 2026-12-24, ele passa, em 52 s |

## Riscos e saída

| Risco | Saída |
|---|---|
| Alguma biblioteca do React Native usa algo que os shims não conseguem atender | Registrar o símbolo ou o comportamento exato e levar ao portão P4 |
| O interpretador deixa a abertura acima de 3 s | Degrau de imagem de boot AOT, como o apksim faz |
| Skia em CPU não sustenta 60 quadros por segundo | Degrau de Skia sobre Metal |
| O Critério de parada é atingido | O dono do projeto decide o replanejamento; não há troca automática para máquina virtual |

## Registro de conclusão

| Campo | Valor |
|---|---|
| Data | |
| Commit | |
| Saída da verificação local | |
| Medições | [`docs/medicoes/degrau-3.md`](../medicoes/degrau-3.md), sem a abertura a frio |
| Decisão do portão P4 | Dono do projeto, 2026-12-24: seguir, com o nterp e o JIT agora ([registro](#portão-p4)) |
| Conferência do dono do projeto | |
