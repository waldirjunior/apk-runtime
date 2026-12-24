# Medições do Degrau 1

No MacBook do projeto (Apple M4, 10 núcleos, macOS 26), com os limites de uso da máquina (6 núcleos, nice 10, QoS utility). Sem meta neste Degrau; o orçamento de desempenho de [`plano.md`](../plano.md) vale a partir do Degrau 3.

**A abertura medida aqui é a quente:** cinco execuções seguidas, com os arquivos do Runtime já na memória do sistema. A abertura a frio, como [`qualidade.md`](../qualidade.md#medições) a define (a primeira execução depois de reiniciar a máquina), começa a ser medida no Degrau 3.

## 2026-12-21, primeira parte (D1.2 a D1.5)

Medido por `tests/degrau-1-app-kotlin-em-janela/medir-degrau-1.sh` ([`evidencias/degrau-1/medicoes-primeira-parte.txt`](../../evidencias/degrau-1/medicoes-primeira-parte.txt)), pelo lançador do pacote do Runtime com o `processo-do-app`, a prioridade de `limitado` e o `/usr/bin/time -l`, cinco execuções em cada modo, numa Instalação nova, mediana, no commit `e05ecc4`. O programa é `services/src/testeNoRuntime/.../MedicaoDaJanela.kt`: uma thread olha a contagem de quadros entregues a cada milissegundo e imprime o marcador do primeiro, e as métricas de quadro do framework (`FrameMetrics`) separam o desenho no Skia (a emissão dos comandos de desenho no `RenderThread`, do tirar o buffer ao fim do desenho) da entrega à janela (do fim do desenho ao fim da entrega do buffer). A memória e a CPU parado são medidas 20 s depois de a Activity ficar ociosa, a CPU pelo `proc_pid_rusage` em 10 s. A tela principal deste MacBook tem escala 1: a janela nativa tem 360 x 640 pixels a 160 dpi; o hospedeiro sem janela, 720 x 1280 a 320 dpi (o tamanho de uma tela de escala 2).

| Medida | Janela nativa de teste | Sem janela |
|---|---|---|
| Linha de comando até o primeiro quadro entregue à janela | 0,92 s (0,80 a 1,10) | 0,82 s (0,75 a 0,94) |
| Primeiro quadro: desenho no Skia | 0,6 ms | 0,7 ms |
| Primeiro quadro: entrega à janela | 0,1 ms | 0,1 ms |
| Redesenho da janela inteira: desenho no Skia | 0,2 ms | 1,1 ms |
| Redesenho da janela inteira: entrega à janela | 0,0 ms | 0,0 ms |
| Pico da pegada física (medida à parte, abaixo) | 67,7 MB | 59,8 MB |
| Memória residente no pico (`time -l`) | 207,4 MB | 171,8 MB |
| Parado: memória residente (`ps`) | 140,3 MB (124,2 a 177,3) | 115,8 MB (110,4 a 153,5) |
| Parado: CPU em 10 s | 0,00% (0,00% a 0,03%) | 0,00% |
| Pacote do Runtime (`du`) | 195 MB (200.060 KB) | |

**Contra o Degrau B** (B.6: 0,89 s até a Activity ociosa com o layout feito, 0,71 s até o `onResume`, pico de 163,4 MB, parada com 163,1 MB e 0,00% de CPU, pacote de 199.840 KB, [`degrau-b.md`](degrau-b.md)). O primeiro quadro sai logo depois do primeiro traversal, o ponto que a B.6 media como ociosa com o layout feito: 0,92 s com a janela nativa, 0,03 s acima, e 0,82 s sem janela. Nenhum tempo subiu mais de 100 ms. O desenho no Skia custa menos de 1 ms por quadro numa janela de 360 x 640 e cerca de 1 ms em 720 x 1280; a entrega à janela, que só destrava o `IOSurface` e põe o pedido na fila principal, fica abaixo de 0,1 ms. O pacote cresce 220 KB: o `processo-do-app` (57 KB) e a `libhost` com os crates `objc2` e a camada de hospedeiro.

**A memória do projeto é a pegada física**, por decisão do coordenador em 2026-12-22: o que o processo ocupa de verdade, parado e no pico; a memória residente fica como informação. A residente conta também páginas limpas, que o sistema descarta e relê quando quer, e por isso variou de 124 a 177 MB parada nas cinco execuções acima.

### De onde vem a memória, e o que acorda o processo parado (2026-12-22)

Medido por `tests/degrau-1-app-kotlin-em-janela/medir-memoria-e-repouso.sh` ([`evidencias/degrau-1/memoria-e-repouso-primeira-parte.txt`](../../evidencias/degrau-1/memoria-e-repouso-primeira-parte.txt)), no commit `4f4cbac`: três execuções por caso, mediana, com a memória do `proc_pid_rusage` quando o programa para no `Looper` e depois de 60 s de repouso, e a CPU de cada thread a cada segundo pelo `proc_pidinfo`.

| Caso | Pegada física ao parar | Pegada depois de 60 s | Pico da pegada | Residente ao parar | Residente depois de 60 s |
|---|---|---|---|---|---|
| Degrau B (`dalvikvm`, `TestesDaAtividade`) | 51,4 MB | 45,7 MB | 51,4 MB | 163,1 MB | 112,4 MB |
| Sem janela | 59,8 MB | 57,0 MB | 59,8 MB | 171,8 MB | 132,6 MB |
| Janela nativa de teste | 65,4 MB | 62,0 MB | 67,7 MB | 205,9 MB | 141,1 MB |

- **O desenho custa 8,4 MB de pegada no pico** (Degrau B para sem janela), e a memória residente sobe o mesmo tanto (8,7 MB). Os buffers da superfície, 3,5 MB cada em 720 x 1280, são a parte conhecida; o resto não foi separado.
- **A janela custa mais 7,9 MB de pegada no pico** (sem janela para janela nativa), dos quais 2,9 MB são os três `IOSurface` da superfície (360 x 640 x 4 bytes cada, mais o arredondamento, vistos no `vmmap`).
- **A memória residente sobe 34 MB com a janela, e só 7,9 MB são pegada.** Dos 26 MB que sobram, 7,4 MB são arquivos que o AppKit mapeia (o cadastro do LaunchServices, 4,3 MB; a fonte do sistema e os catálogos de aparência). Os outros 19 MB não aparecem como arquivo mapeado nem como pegada; por eliminação, são páginas das bibliotecas do sistema que a janela carrega, compartilhadas com os outros processos. O `vmmap` não separa essas páginas por processo, e isso não foi medido direto.
- **Arquivos mapeados residentes, iguais nos três casos:** `framework.jar`, 85,2 MB; `framework-res.apk`, 3,6 MB; o APK, 2,3 MB; os dados do ICU, 1,2 MB; a Roboto, 0,4 MB. São páginas limpas.

**O que acorda o processo parado: só trabalho de uma vez só.** Em 60 s, a CPU somada foi de 0,7 a 2,3 ms no Degrau B, de 0,9 a 1,7 ms sem janela e de 57 ms com a janela nativa, com cada thread identificada:

- a thread de reserva do `AsyncTask` do framework, que sai 3 s depois do último trabalho (o tempo de espera dela);
- a limpeza do heap do ART, no `HeapTaskDaemon`, 4 a 5 s depois;
- a thread de interface aos 3 s e, no programa da B.6, aos 30 s, que é o prazo do próprio teste;
- com a janela nativa, a thread principal e as do libdispatch por 11 s, cerca de 5 ms por segundo: a medição de abertura de app do macOS (`libapp_launch_measurement`), enquanto o app não fica ativo; depois, um despertar de menos de 1 ms aos 32 s.

Fora isso, nenhuma thread rodou. A versão anterior deste documento falava em despertares esparsos de origem não identificada e atribuía ao `framework.jar` toda a linha de arquivos mapeados do `vmmap`; as duas coisas estão corrigidas acima.

**Verificação local** desta rodada: completa, verde em 5 min 10 s, com 206 testes de scripts (o teste da janela, sem janela e com a janela nativa, leva cerca de 48 s).

### Tempo da verificação local (2026-12-22)

Os testes de `scripts/`, um a um, em série: 203,1 s de parede e 194 s de CPU, 1,0 núcleo. Os maiores: `teste_subconjunto_art`, 48 s; os dois da janela, 23 e 25 s, quase só espera do repouso; `teste_nativos_do_framework`, 38 s; `teste_pacote`, 16 s; `teste_atividade`, 10 s; `teste_inventario_de_servicos`, 9 s. Desde então `scripts/rodar_testes.py` os roda em paralelo dentro do limite de 6 núcleos, com o teste do subconjunto do ART contando os 4 que usa, os da janela sem contar núcleo e um só com janela nativa por vez.

| | Antes | Depois |
|---|---|---|
| Testes de `scripts/` | 203,1 s, média de 1,0 núcleo | 88,0 s, média de 2,9 núcleos (218 testes) |
| Verificação completa, incremental | 5 min 10 s a 6 min 2 s | 3 min 35 s |

Nenhum teste saiu e nenhuma medida encurtou. O repouso com a janela nativa passou de 20 para 25 s: com os outros testes ao lado, a medição de abertura de app do macOS ainda entrava nos últimos 10 s (0,08% de CPU, com o limite em 0,1%); com 25 s, 0,00%. Sem janela, 0,04%. Evidência: [`tempo-da-verificacao-verificacao-local.log`](../../evidencias/degrau-1/tempo-da-verificacao-verificacao-local.log).

## 2026-12-22, segunda parte (D1.6 a D1.10, fontes e janelas por cima da Activity)

Medido por `tests/degrau-1-app-kotlin-em-janela/medir-degrau-1.sh` ([`evidencias/degrau-1/medicoes-segunda-parte.txt`](../../evidencias/degrau-1/medicoes-segunda-parte.txt)), cinco execuções em cada modo, mediana, com a máquina sem outro trabalho pesado. O código é o do commit `dc8669c` com o que entra no do preparo do fechamento (os programas de medição e o nativo que devolve memória ao sistema).

### Resposta ao usuário

O programa é `services/src/testeNoRuntime/.../MedicaoDaInteracao.kt`. O tempo vai do momento em que a entrada chega à janela até a entrega do quadro com o efeito; cada execução faz 20 cliques e 20 teclas e dá a mediana deles. No arrasto, a borda da janela muda de tamanho 60 vezes por segundo durante 2 s. Esta parte roda com a prioridade normal, a do app que o usuário abre: a de `limitado` atrasa justamente o que se quer medir.

| Medida | Janela nativa de teste | Sem janela |
|---|---|---|
| Do clique no botão ao quadro com o contador novo | 30,5 ms (29,4 a 31,5) | 34,6 ms (34,1 a 34,9) |
| Da tecla ao quadro com a letra no campo | 14,6 ms (14,2 a 15,0) | 14,3 ms (14,1 a 14,4) |
| Quadros por segundo com a borda arrastada | 59,5 (59,5 a 60,0) | 59,5 (59,5 a 60,0) |

- **O arrasto acompanha a tela**, um quadro para cada tamanho, com o layout refeito no interpretador. Com a prioridade reduzida e outros testes ao lado, os testes da D1.8 viram de 12 a 31 quadros em 0,96 s.
- **O clique demora o dobro da tecla.** A causa provável, não medida: o Android trata o clique numa mensagem à parte, depois da soltura, enquanto o aperto já pediu um quadro, e o contador só sai no seguinte. O limite combinado para parar e perguntar era de 100 ms.

### Abertura, desenho e memória

| Medida | Janela nativa, 1ª parte | Janela nativa agora | Sem janela, 1ª parte | Sem janela agora |
|---|---|---|---|---|
| Linha de comando até o primeiro quadro | 0,92 s | 0,77 s (0,76 a 0,80) | 0,82 s | 0,75 s (0,73 a 0,79) |
| Redesenho da janela inteira no Skia | 0,2 ms | 0,2 ms | 1,1 ms | 1,7 ms |
| Pico da pegada física | 67,7 MB | 71,0 MB | 59,8 MB | 63,6 MB |
| Pegada física parada | 62,0 MB (depois de 60 s) | 70,7 MB (depois de 20 s) | 57,0 MB (depois de 60 s) | 63,3 MB (depois de 20 s) |
| CPU parado, em 10 s | 0,00% | 0,00% | 0,00% | 0,00% |
| Memória residente no pico | 207,4 MB | 244,3 MB | 171,8 MB | 186,4 MB |
| Pacote do Runtime | 200.060 KB | 201.780 KB | | |

- **A abertura não ficou mais lenta** com a entrada, as fontes e as janelas. A diferença para menos não é ganho nosso: a primeira parte foi medida com a máquina mais ocupada.
- **O pico da pegada subiu 3,3 MB com janela e 3,8 MB sem.** As fontes de reserva sozinhas custam 3,5 MB, medidos à parte quando entraram.
- **A pegada parada não se compara direto:** a da primeira parte é de 60 s depois, quando o ART já devolveu parte do heap.
- **A memória residente subiu 37 MB com a janela.** Os arquivos mapeados somam 110,7 MB (`vmmap`): 85,2 MB do `framework.jar`, como antes, e menos de 1 MB por fonte. O resto da diferença não foi separado; residente conta páginas limpas, que o sistema descarta quando quer.
- **O pacote cresceu 1.720 KB**, com os serviços falsos e o comando do Instalador, que antes ficavam fora dele.

### Verificação local

A completa e incremental levou 3 min 47 s na meta das fontes, com 7 min de CPU, e a que recompila o ART do zero, 18 min 30 s. O limite combinado é de 6 min para a incremental, com média de até 6 núcleos.
