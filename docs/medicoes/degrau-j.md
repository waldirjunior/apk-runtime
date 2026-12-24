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
