---
status: accepted
---

# A fronteira de composição do Runtime é o SurfaceControl e a Transaction do framework

A fronteira entre o framework e a composição de tela do Runtime é o par `android.view.SurfaceControl` e `SurfaceControl.Transaction`, atendido por nativos próprios: a lógica no crate `host` (`crates/host/src/composicao.rs`), o registro em `glue/jni/composicao.cpp`, como o Binder e o `Parcel` do [ADR 0010](0010-binder-parcel-e-fila-de-mensagens-dentro-do-processo.md). Não entram o `libgui`, o `android_view_SurfaceControl.cpp` nem o SurfaceFlinger. Decidido pelo coordenador em 2026-12-19, na meta B.6 do [Degrau B](../roadmap/degrau-b-framework-sem-janela.md), quando o caminho da janela chegou às transações; Aceito pelo dono do projeto em 2026-12-19, no fechamento do Degrau B.

## O que o caminho mostrou

Depois do `Activity.onResume`, o `handleResumeActivity` chama `WindowManagerGlobal.addView`, e o construtor do `ViewRootImpl`, antes do `setView`, cria quatro `SurfaceControl.Transaction`; o inicializador de `SurfaceControl` pede o finalizador do objeto nativo da superfície. No Android esses nativos são do `android_view_SurfaceControl.cpp`, só do alvo android, sobre o `libgui`, que fala com o SurfaceFlinger por binder. Com o `relayout` sem superfície, o `SurfaceControl` da janela fica inválido, como o Android entrega a uma janela sem superfície, e o caminho só cria, junta, aplica e libera transações vazias, e grava a dica de transformação no `SurfaceControl` inválido, que no Android não faz nada.

## Como funciona

- A transação nativa guarda as operações pedidas; `merge` as move para a outra e esvazia a origem; `apply` as entrega a um ponto único do `host` e esvazia a transação. O finalizador, registrado no `NativeAllocationRegistry` pelo framework, libera de verdade.
- O ponto de entrega recusa o que não atende: na B.6 não existe superfície, e toda operação que cite uma falha com o nome dela e a superfície (`IllegalStateException` no Java).
- Nativo que o caminho não chama não é registrado e falha pelo nome. Registrados na B.6: `nativeCreateTransaction`, `nativeGetNativeTransactionFinalizer`, `nativeApplyTransaction`, `nativeMergeTransaction`, `nativeGetNativeSurfaceControlFinalizer` (que para o processo se chegar a ser chamado, porque o Runtime não cria objeto nativo de superfície) e `nativeSetTransformHint` (sem efeito com o objeto nulo, como no Android; com objeto, para o processo pelo nome). As propriedades de sobreposição (`android.hardware.OverlayProperties`) são as padrão do AOSP, RGBA 8888 em sRGB.
- O vsync que o `Choreographer` pede vem do relógio de quadros do `host` (`crates/host/src/quadros.rs`, temporizador do kqueue a 60 Hz, no `CLOCK_MONOTONIC` do `System.nanoTime`), observado na fila de mensagens da thread do receptor, como o `DisplayEventDispatcher` observa o canal de eventos no `Looper`.
- Testes: unitários em Rust da transação (criar e liberar sem vazamento, `merge` move e esvazia a origem, `apply` esvazia, operação sobre superfície inexistente dá erro com o nome) e o programa `tests/degrau-b-framework-sem-janela/b6/Composicao.java` no Runtime (transações vazias criadas, juntadas e aplicadas; setter sobre `SurfaceControl` inválido lança a exceção do framework; nativo não atendido falha pelo nome).

## Considered Options

- **(B) O `SurfaceControl` do `libgui` compilado para o hospedeiro:** recusado. Depende do binder com o SurfaceFlinger, que não existe no macOS; fazê-lo funcionar é escrever o SurfaceFlinger.
- **(C) Mudar o `ViewRootImpl` ou o `handleResumeActivity` para não criar transações:** recusado pela regra do Degrau de nenhuma classe do framework substituída.
- **(D) Parar a B.6 no `onResume`, sem `addView`:** recusado. O processo cai logo depois do `onResume`, e a meta não fecha.

## Consequences

- Ficam para o Degrau 1: a árvore de camadas, os buffers, a sincronia das transações com o `Choreographer` e a ligação com a janela do macOS. O ponto de entrega do `apply` é onde o compositor do Degrau 1 entra; até lá ele só recusa.
- O `relayout` continua sem superfície: o app mede e faz o layout, e nada é desenhado nem composto.
- Custo esperado por quadro deste caminho, por leitura de código, sem medição: um evento do relógio do `host` no kqueue e uma chamada de `dispatchVsync` por quadro pedido, e, por transação aplicada, uma travessia de JNI e a passagem das operações ao ponto de entrega, sem cópia de pixels; parado, sem animação, o `Choreographer` não pede quadro e o relógio fica desarmado.
