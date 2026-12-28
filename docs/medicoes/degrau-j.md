# Medições do Degrau J

O Orca Mobile oficial (`android-v0.0.78`), sem modificação e sem pareamento, na janela nativa de teste, 360 x 640 pontos em escala 1 e 60 Hz, num MacBook com Apple M4 e macOS 26.7.5. "Antes" é o pacote de `f9dd045`, com o interpretador em C++; "depois", o deste Degrau, com o nterp. As rodadas se alternam entre os dois, por `tests/desempenho-do-java/comparar.py`.

## 2026-12-24: o nterp

Com a máquina ocupada por outros trabalhos do projeto (carga de 24 a 30). As instruções não mudam com a carga nem com a frequência do processador, e são elas que valem aqui. A saída está em [`medicoes-do-nterp.txt`](../../evidencias/degrau-j/medicoes-do-nterp.txt).

| Orca Mobile | Antes | Depois | Meta | Bate |
|---|---|---|---|---|
| **Parado na tela inicial, milhões de instruções por segundo** | 37,7 | **17,5** | até 25 | Sim |
| Abertura, bilhões de instruções | 21,6 | 13,3 | | |
| Parado, pegada de memória | 184 MB | 182 MB | até 700 MB | Sim |

- **O app parado** gasta 54% menos. Seis rodadas, em três pacotes, deram de 17,1 a 18,9 milhões, e sobram pelo menos 6 milhões até o teto. No pacote com a correção da pilha cheia, `0b609e9`, são 17,2 milhões, contra 38,5 do antigo na mesma hora.
- **O teto é um teste**, em `tests/degrau-j-java-mais-rapido/integracao.sh`, sem folga além dos 25 milhões: rodadas iguais diferem em até 2 milhões com o nterp.

### Tempo e quadros

No pacote de `0b609e9`, com a prioridade normal e sob a trava de trabalho pesado, em rodadas alternadas ([`medicoes-de-tempo.txt`](../../evidencias/degrau-j/medicoes-de-tempo.txt)). Medianas. A carga era de 18,7 no começo da primeira linha e de 4 a 5 da rolagem em diante: a abertura e as trocas do Orca Mobile foram medidas com a máquina ainda ocupada, e as rodadas alternadas a fazem pesar igual nos dois.

| | Antes | Depois | Rodadas |
|---|---|---|---|
| Orca Mobile: abertura, arquivos na memória | 1,38 s | **1,00 s** | 7 |
| Orca Mobile: trocas de página, quadros por segundo | 58,1 | **59,1** | 4 |
| Orca Mobile: trocas, thread de interface, percentil 95 | 6,7 ms | **4,8 ms** | 4 |
| Orca Mobile: trocas, RenderThread, percentil 95 | 2,6 ms | 3,2 ms | 4 |
| Orca Mobile: rolagem, quadros por segundo | 59,7 | 59,9 | 4 |
| `rn-template`: abertura, arquivos na memória | 0,84 s | **0,70 s** | 7 |
| `rn-template`: rolagem, quadros por segundo | 58,9 | 59,4 | 3 |
| `rn-template`: rolagem, thread de interface, percentil 95 | 12,3 ms | **9,3 ms** | 3 |

- **As trocas de página ainda não chegam a 60.** Falta um quadro por segundo.
- **A rolagem do Orca Mobile não separa os dois:** a diferença é menor do que a que há entre rodadas iguais.
- **A RenderThread fica mais lenta nas trocas com o nterp,** como no protótipo. A causa continua sem investigação, e cabe com folga nos 16,7 ms do quadro.
- **A abertura a frio não foi medida.** Ela pede reiniciar o Mac.

### Custo de cada operação

Em instruções da máquina, num app parado e sem janela, por `medir_custo_do_java.py`. "Antes" é o do [estudo](../pesquisa/desempenho-do-java.md#para-onde-vão-as-700-mil-instruções).

| Operação | Antes | Depois |
|---|---|---|
| Ler e escrever campos | 1.191 | 215 |
| Chamar um método virtual | 1.095 | 216 |
| Criar um objeto | 1.271 | 273 |
| Chamada JNI comum | 2.079 | 786 |
| Chamada JNI rápida (`@FastNative`) | 2.039 | 381 |
| Uma mensagem na fila (`Handler`) | 94.351 | 44.632 |
| Um quadro com um callback vazio (`Choreographer`) | 391.761, antes da retirada do rastreamento | 149.960 |

## 2026-12-24: o JIT contra o nterp

O mesmo pacote, o da entrada do JIT desligado, com e sem `-Xusejit:true`, em rodadas alternadas e sob a trava de trabalho pesado. A carga da máquina ficou entre 3 e 9. Medianas. A saída está em [`medicoes-do-jit.txt`](../../evidencias/degrau-j/jit/medicoes-do-jit.txt).

| | nterp | JIT | Rodadas |
|---|---|---|---|
| **Orca Mobile parado, milhões de instruções por segundo** | 16,9 | **9,2** | 3 |
| Orca Mobile parado, pegada de memória | 181 MB | 181 MB | 3 |
| Orca Mobile: abertura, arquivos na memória | 1,01 s | **0,88 s** | 7 |
| Orca Mobile: abertura, bilhões de instruções | 13,2 | **11,4** | 7 |
| Orca Mobile: trocas de página, quadros por segundo | 59,1 | 59,3 | 4 |
| Orca Mobile: trocas, thread de interface, percentil 95 | 4,6 ms | **3,2 ms** | 4 |
| Orca Mobile: trocas, RenderThread, percentil 95 | **3,0 ms** | 3,8 ms | 4 |
| Orca Mobile: rolagem, quadros por segundo | 59,95 | 60,00 | 4 |
| Orca Mobile: rolagem, thread de interface, percentil 95 | 1,75 ms | **1,39 ms** | 4 |
| `rn-template`: abertura, arquivos na memória | 0,69 s | **0,65 s** | 7 |
| `rn-template`: rolagem, quadros por segundo | 59,4 | 59,4 | 4 |
| `rn-template`: rolagem, thread de interface, percentil 95 | 9,8 ms | **7,1 ms** | 4 |

- **O app parado** gasta 45% menos que com o nterp.
- **Pareado, com o terminal recebendo saída,** o app gasta cerca de 20% menos instruções e ocupa uns 30 MB a mais: 462 MB contra 430, mediana de 20 minutos, uma execução de cada. A diferença de memória [não se repetiu](#2026-12-28-uma-hora-de-uso-e-a-memória-com-e-sem-o-jit) em 2026-12-28. Em uma hora com o JIT a pegada não cresceu, e o código e os dados dele chegaram a 1,7 MB ([uso longo](../../evidencias/degrau-j/jit/uso-longo.txt)).
- **As trocas de página continuam abaixo de 60.** A diferença entre os dois é menor do que a que há entre rodadas iguais.
- **A RenderThread fica mais lenta nas trocas,** como já tinha ficado do interpretador em C++ para o nterp. O código dela é nativo. A causa continua sem investigação.

| Operação, em instruções da máquina | nterp | JIT |
|---|---|---|
| Ler e escrever campos | 214 | 12 |
| Chamar um método virtual | 216 | 62 |
| Criar um objeto | 272 | 184 |
| Chamada JNI comum | 784 | 809 |
| Chamada JNI rápida (`@FastNative`) | 381 | 128 |
| Uma mensagem na fila (`Handler`) | 44.574 | 7.529 |
| Um quadro com um callback vazio (`Choreographer`) | 146.833 | 84.483 |

**O código direto para chamadas JNI não compensa.** Com o Orca Mobile pareado e o terminal recebendo saída, o caminho genérico do JNI foi 0,9% das amostras em execução (8 de 860, em 30 segundos de `sample`).

## 2026-12-28: a lista com agentes, o Feed e o terminal, com e sem o JIT

O mesmo pacote com e sem `-Xusejit:true`, três rodadas alternadas de cada, sob a trava de trabalho pesado, com o Mac na bateria e carga entre 3 e 7. Janela de 1200 x 800 pontos em 2x, a do [Degrau 6](degrau-6.md#2026-12-24-a-lista-com-agentes-trabalhando). O app está pareado com o servidor de teste. Medianas. A saída está em [`lista-e-terminal.txt`](../../evidencias/degrau-j/jit/lista-e-terminal.txt).

| Orca Mobile pareado | nterp | JIT | Diferença |
|---|---|---|---|
| **Lista, 10 agentes trabalhando, milhões de instruções por segundo no app** | 832 | **492** | -41% |
| **Feed, 3 agentes trabalhando, milhões de instruções por segundo no app** | 332 | **231** | -30% |
| Feed, sem agentes, milhões de instruções por segundo no app | 23 | 21 | -9% |
| **Terminal, com o agente, milhões de instruções por segundo no app** | 108 | **84** | -23% |
| Terminal parado, milhões de instruções por segundo no app | 32 | 22 | -30% |
| Terminal, com o agente, milhões de instruções por segundo na página | 82 | 80 | |
| Lista: CPU do app, de um núcleo | 28,0% | 16,1% | |
| Lista: thread de interface, de um núcleo | 17,4% | 6,3% | |
| Lista: `RenderThread`, de um núcleo | 9,1% | 8,7% | |
| Lista e Feed, quadros por segundo | 60 | 60 | |
| Lista: pegada do app, e com os auxiliares | 342 e 407 MB | 342 e 408 MB | |
| Terminal, com o agente: pegada do app, e com os auxiliares | 539 e 691 MB | 534 e 697 MB | |

- **Na lista, o ganho é todo na thread de interface**, onde o React Native gira cada anel. O desenho e a página são código nativo, e não mudam.
- **A memória não separa os dois** nestes usos de um a dois minutos: a diferença é menor do que a que há entre rodadas iguais. Os 30 MB a mais do [uso longo](../../evidencias/degrau-j/jit/uso-longo.txt) vinham de uma execução de cada, e [não se repetiram](#2026-12-28-uma-hora-de-uso-e-a-memória-com-e-sem-o-jit).
- **A CPU em porcentagem varia com a frequência do núcleo**, que na bateria foi de 1,2 a 2,2 GHz. As instruções são o que se compara.
- **O pacote cresce 3,9 MB**, de 484 para 487 MB. A `libart` vai de 8,1 para 12,2 MB. Vale também com o JIT desligado.

**A decisão.** Com estas medidas e as de 2026-12-24, o dono do projeto decidiu em 2026-12-28 que o JIT vem ligado por padrão (DJ.11, no [Degrau J](../roadmap/degrau-j-java-mais-rapido.md#andamento)).

## 2026-12-28: uma hora de uso, e a memória com e sem o JIT

No pacote final, de `b3485a1`, em que o JIT vem ligado, por `uso_longo.py`: o Orca Mobile 0.0.78 pareado, com o terminal recebendo saída e a janela mudando de largura a cada ciclo, de cerca de um minuto. As medianas são dos 20 primeiros ciclos de cada rodada ([saída](../../evidencias/degrau-j/jit/uso-longo-pacote-final.txt)).

| Rodada, na ordem | Pegada, mediana | Pegada, de e até | Milhões de instruções por segundo | Linhas por ciclo |
|---|---|---|---|---|
| Com o JIT, os 20 primeiros da hora | 444 MB | 392 a 471 MB | 82 | 447, e 761 nos 7 primeiros |
| Sem o JIT | 464 MB | 373 a 496 MB | 105 | 450 |
| Com o JIT, repetida | 462 MB | 424 a 494 MB | 78 | 442 |

- **A hora passou:** 59 ciclos, sem queda e sem processo sobrando. A pegada não cresceu sem parar: a mediana foi de 444 MB nos primeiros 20 ciclos e de 470 nos últimos 29. O código e os dados do JIT chegaram a 1,7 MB.
- **A memória a mais com o JIT não se repetiu.** Em 2026-12-24 foram 462 MB contra 430, uma vez de cada. Agora, com a mesma saída no terminal, foram 462 com ele e 464 sem ele. O que variou de um dia para o outro foi a rodada sem o JIT, e o motivo não foi separado.
- **O gasto cai 25%** com a mesma saída, de 105 para 78 milhões de instruções por segundo.
- **A primeira rodada não serve para comparar.** Nos 7 primeiros ciclos o terminal recebeu quase o dobro de linhas, e outro trabalho usou até 4 núcleos entre 12:13 e 12:27. Por isso ela foi repetida.
- **A janela de teste ficou à vista de quem usava o Mac.** Uma tentativa anterior parou no minuto 16 com um fechamento em ordem do app, como quando alguém fecha a janela. O log não diz quem pediu, e essa rodada não conta como hora de uso.
