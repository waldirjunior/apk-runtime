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
