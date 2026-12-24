---
status: accepted
---

# Com a janela coberta, o relógio de quadros desacelera, e o ciclo de vida do app não muda

Quando ninguém vê a janela do app (toda coberta por outras, minimizada, noutro espaço ou com a tela apagada), a camada de hospedeiro afasta as batidas do vsync para uma a cada 250 ms, e as devolve ao período da tela assim que a janela reaparece. A Activity continua retomada, com o foco que tinha. Aceito pelo dono do projeto em 2026-12-24; proposto em 2026-12-23, no [Degrau 3](../roadmap/degrau-3-react-native.md), com a direção dada pelo coordenador.

## O que o código mostra

- O React Native pede um callback a cada quadro enquanto a Activity está retomada, haja ou não o que desenhar (`FabricUIManager.DispatchUIFrameCallback` e `JavaTimerManager.TimerFrameCallback`, na 0.88.1). Com a janela parada, isso custa cerca de 1% de um núcleo no interpretador.
- Os `setTimeout` do JavaScript disparam nesse callback: sem quadro, não há temporizador.
- O `onPause` da Activity chega ao JavaScript como `AppState` em segundo plano, e muitos apps encerram a conexão ali.

## Como funciona

- `crates/host/src/quadros.rs` tem um ritmo só para o processo. O relógio de cada `Choreographer` o consulta ao agendar, e o `RenderThread` do `libhwui`, que tem temporizador próprio, também (`patches/frameworks/base/0065`).
- As batidas lentas continuam em múltiplos do período da tela, e o período anunciado ao app não muda: para ele, são quadros pulados.
- Descoberta a janela, o quadro já pedido é trazido para a próxima batida da tela, em vez de esperar o fim dos 250 ms.
- Quem diz que a janela está coberta é o `occlusionState` do `NSWindow`. A janela de teste fica atrás das outras e o ignora: nos testes, o estado vem de uma entrada sintética, e nenhuma medição depende do que está na tela.
- O processo declara ao macOS uma atividade do usuário que o tira do App Nap. Sem ela, o sistema pode afrouxar os temporizadores de um app que ninguém vê. A máquina continua podendo dormir.

## A escolha dos 250 ms

Medido em 2026-12-23, sob a trava, com o app parado e a janela coberta por 60 s ([`intervalo-coberta.txt`](../../evidencias/degrau-3/intervalo-coberta.txt)). À vista, o mesmo app gasta de 1,1% a 1,4% de um núcleo.

| Intervalo | CPU coberta | Atraso medido de um `setTimeout` de 1 s | Pior atraso, pelo código |
|---|---|---|---|
| 125 ms | 0,20% | 44 a 70 ms | cerca de 140 ms |
| **250 ms** | 0,10% | 61 a 69 ms | cerca de 265 ms |
| 500 ms | 0,05% | 30 a 36 ms | cerca de 515 ms |

O atraso medido não separa os três: no teste, o temporizador nasce de um clique, que o app recebe junto de uma batida, e 1 s cai perto de outra. Num instante qualquer, vale a última coluna, o intervalo mais um período da tela. Com 250 ms a CPU já cai mais de dez vezes; ir a 500 ms economiza 0,05% de um núcleo e dobra o pior atraso.

## Considered Options

- **Pausar a Activity:** recusada. Num desktop, cobrir a janela é uso normal, e o app o trataria como ir para segundo plano.
- **Parar o relógio:** recusada. Os temporizadores do React Native parariam, e com eles os sinais de vida de uma conexão.
- **Mudar o React Native para só pedir quadro quando há o que fazer:** recusada pelo guardrail do Degrau.

## Consequences

- Com a janela coberta, um temporizador do app atrasa até cerca de 265 ms. Um que se repete acumula o atraso a cada volta.
- Uma animação que anda só no `RenderThread` pode levar até 250 ms para voltar ao ritmo da tela depois de a janela reaparecer.
- Ao reaparecer, a janela mostra por um instante o último quadro, de até 250 ms antes.
- Com a janela à vista, o custo do callback do React Native continua.
