# Medições do Degrau 4

No MacBook do projeto (Apple M4, 10 núcleos, macOS 26), com os limites de uso da máquina (nice 10, QoS utility). A memória é a pegada física, a medida do projeto; a residente fica como informação.

## 2026-12-23, o hello-webview com a página aberta (D4.10)

Medido por `tests/degrau-4-webview/medir-webview.sh` ([`evidencias/degrau-4/medicoes-janela-de-teste.txt`](../../evidencias/degrau-4/medicoes-janela-de-teste.txt)), sobre o commit `708ee5f`: três execuções numa Instalação nova, com a janela nativa de teste de 360 x 640 em escala 1. O roteiro abre o app, digita na página, espera 5 s, mede 60 s parado e fecha a janela. Os valores são as medianas.

| Processo | Pegada parado | Pico da pegada | Residente parado |
|---|---|---|---|
| Processo do app, com a GPU e a rede do Chromium | 122,0 MB | 233,7 MB | 266,1 MB |
| Auxiliar da página (`renderer`) | 30,8 MB | 31,6 MB | 103,1 MB |
| Auxiliar do armazenamento (`StorageService`) | 19,1 MB | 19,3 MB | 55,6 MB |
| **Soma** | **171,9 MB** | 284,7 MB | |

- **Contra a meta de 700 MB:** a soma parada usa 25% dela, e a dos picos, 41%. O `hello-kotlin` tem 62,0 MB de pegada depois de 60 s parado, com a janela de teste ([Degrau 1](degrau-1.md)): o app com WebView ocupa 110 MB a mais. Somados ao app do Degrau 3, que tem [139 MB](degrau-3.md), dariam 249 MB, ou 36% da meta. Medido depois, com os dois no mesmo app, o Orca Mobile com um terminal aberto ocupa [451 MB](degrau-6.md), ou 64%.
- **CPU parado:** 0,36% de um núcleo (0,35% a 0,39%), somando os três processos, com o campo da página focado e o cursor piscando. Sem foco na página, 0,16% a 0,32% (`scripts/teste_cef.py`). O número sobe com a máquina ocupada: a mesma medida deu 0,61% logo depois de 60 aberturas seguidas do app.
- **Fim:** todos os processos fora em 0,11 s depois de a janela fechar (0,10 a 0,21 s). O limite é 5 s.
- **Pacote do Runtime:** 480 MB, dos quais 280 MB são da pasta do CEF.

O pico do processo do app é da abertura: o Chromium carrega e compila os shaders, e devolve a memória em segundos.

**O que estes números não cobrem.** A página do app do Degrau é pequena, a janela também, e a tela tem escala 1. Uma tela de escala 2 tem quatro vezes os pixels, em três buffers por superfície. A página do Orca Mobile ainda não foi medida.

## 2026-12-29, o que a página guarda ao fechar

O `hello-webview` instalado, com uma página que grava no `localStorage`, num cookie e no IndexedDB, fechado pela janela e aberto de novo ([`medir-fechamento.sh`](../../tests/degrau-4-webview/medir-fechamento.sh), [saída](../../evidencias/degrau-4/fechamento-com-pagina.txt)). "Antes" é o `main` em `a091a66`, que saía com o motor ligado.

| Gravado antes de fechar | `localStorage`, antes | Cookie, antes | Os dois, com o [ADR 0046](../adr/0046-motor-das-paginas-desliga-depois-de-a-janela-sumir.md) |
|---|---|---|---|
| 0 s | 0 de 15 | 0 de 15 | 100 de 100 |
| 1 s | 0 de 5 | 0 de 5 | 10 de 10 |
| 3 s | 1 de 15 | 0 de 15 | 20 de 20 |
| 10 s | 5 de 5 | 0 de 5 | 10 de 10 |

O IndexedDB ficou em todas, antes e depois.

**Quanto o processo vive depois do pedido,** até não haver mais nenhum:

| Situação | Mediana | Pior |
|---|---|---|
| Antes, um app por vez | 0,53 s | 0,56 s |
| Agora, um app por vez | 0,71 s | 0,74 s |
| Agora, seis apps por vez, em 60 | 0,83 s | 2,48 s |
| Agora, com o app parado, que gasta os 3 s dele | | 4,14 s |
| Agora, com o motor parado, no fim do prazo de 3,3 s | 3,95 s | 4,16 s |

- **O Mac não estava parado.** Com um app por vez, a carga média era de 6 no pacote antigo e de 14 no novo, com outros programas do usuário. Com seis, chegou a 38.
- **O prazo começou em 3,8 s** e caiu para 3,3 s, para o processo sair em cerca de 4 s no pior caso. As pausas de 1 e 10 s, parte das de 0 e 3 s, a abertura e a memória foram medidas com o prazo antigo. Nenhum fechamento dessas medidas chegou a ele.
- **Perto de meio segundo é do macOS,** que desfaz o processo. Já era assim antes.
- **Fechar assim que a página carrega demora mais.** O motor espera a GPU terminar o primeiro desenho: 1,34 s na mediana e 2,66 s no pior, em 24, com seis apps por vez.
- **A janela** sumiu 0,12 s depois do pedido com a thread de interface do app presa e o Mac ocupado. Antes, pelo código, ela só saía com o processo, 3 s depois.
- **A abertura e a memória não mudaram:** 1,25 s até a página lida e 190 MB, nos dois pacotes.

## 2026-12-29, o app preso ao fechar

A página grava, e o app não termina: a thread de interface está parada, ou a thread principal, que é a do motor das páginas ([saída](../../evidencias/degrau-4/fechamento-com-o-app-preso.txt)). "Antes" é o commit `ad361f7`. De um a três apps por vez.

| `localStorage` guardado | Antes | Com a [nota do ADR 0046](../adr/0046-motor-das-paginas-desliga-depois-de-a-janela-sumir.md#nota-de-2026-12-29-depois-do-aceite) |
|---|---|---|
| Interface parada, sem carga nossa | 76 de 81 | 53 de 53 |
| Interface parada, com 6 núcleos ocupados em prioridade baixa | 83 de 84 | 108 de 108 |
| Thread principal parada, sem carga nossa | 0 de 11 | 53 de 53 |
| Thread principal parada, com 6 núcleos ocupados | não medido | 60 de 60 |

**Onde o tempo vai, com a interface parada.** O motor só é chamado aos 3 s, ou aos 3,1 a 3,2 s em prioridade baixa. Dali até as páginas fecharem passam de 2 ms a cerca de 0,45 s, e o `localStorage` chega ao disco no mesmo instante. Os cookies são pedidos primeiro e chegam em poucos milissegundos. Na perda medida passo a passo, o motor teve 197 ms, e as páginas não tinham fechado. Nas outras cinco, o prazo acabou e o arquivo do `localStorage` não mudou.

**Quanto o serviço de armazenamento leva** depois de o processo da página ser encerrado: de 1 a 4 ms na mediana, e 22 ms no pior de 60.

**Fim de todos os processos,** com um app por vez e prioridade normal: 3,72 s na mediana e 3,84 s no pior com a interface parada (antes, 3,87 e 3,96 s), e 4,25 e 4,42 s com a principal parada (antes, 4,05 e 4,37 s). Com 6 núcleos ocupados, a mediana foi de 4,2 s, e uma vez em 108 o fim levou 5,26 s, com a carga do Mac acima de 20.
