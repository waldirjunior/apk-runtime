# Medições do Degrau 3

O `rn-template` (React Native 0.88.1, New Architecture, Hermes, release arm64) na janela nativa de teste, 360 x 640 pontos em escala 1, num MacBook com Apple M4 e macOS 26.7.5. As metas são as de [`plano.md`](../plano.md), e as definições, as de [`qualidade.md`](../qualidade.md#medições).

## 2026-12-23, antes do sandbox

Medido no commit "Medição do Degrau 3 com o custo de cada quadro e o atraso dos temporizadores, e a escolha dos 250 ms", ainda sem o sandbox da [ADR 0029](../adr/0029-sandbox-por-perfil-proprio-na-inicializacao.md), por `tests/degrau-3-react-native/medir-degrau-3.sh` ([`medicoes-d39.txt`](../../evidencias/degrau-3/medicoes-d39.txt)), sob a trava de trabalho pesado e com a prioridade normal. **A máquina não estava quieta:** a trava só segura os trabalhos pesados do projeto, e a carga era de 13,8 no começo e 9,0 no fim. A medição que decide o portão P4 deve ser repetida com a máquina livre.

| Campo | Medido | Meta | Bate |
|---|---|---|---|
| Memória (pegada física, 30 s depois de abrir) | 139 MB | até 700 MB | Sim |
| CPU parado, janela à vista, 60 s | 1,22% de um núcleo | abaixo de 1% | **Não** |
| Abertura a frio, depois de reiniciar o Mac | **não medida** | até 3 s | |
| Fluidez, rolagem de 10 s | 58,5 quadros por segundo | 60 | **Não** |
| Fluidez, animação de 10 s | 59,5 quadros por segundo | 60 | Sim: o teto dela é 59,5 ([abaixo](#fluidez)) |
| Processos residuais, 5 s depois de fechar | 0 | 0 | Sim |

A meta de CPU parado desta tabela é a de então. Em 2026-12-24 ela passou a ser de até 25 milhões de instruções por segundo ([plano](../plano.md#5-orçamento-de-desempenho)). O `rn-template` ainda não foi medido por ela.

### Abertura

O fim da abertura é o quadro que mostra a tela do React Native, conferido por imagem ([o que é o primeiro quadro](../roadmap/degrau-3-react-native.md#o-que-é-o-primeiro-quadro)). Medianas:

| Fim da fase | Arquivos já na memória, 5 execuções | Primeira execução de uma cópia nova, 3 execuções |
|---|---|---|
| Lançador e opções da VM | 0,18 s | 2,40 s |
| VM criada | 0,47 s | 3,77 s |
| Serviços falsos e leitura do APK | 0,70 s | 4,59 s |
| `Application`, SoLoader e bibliotecas do React Native | 0,82 s | 4,80 s |
| Activity, Hermes e bundle | 0,87 s | 4,86 s |
| **Primeiro quadro com o React Native** | **1,00 s** (0,82 a 1,26) | **4,99 s** (4,40 a 10,23) |

- **A cópia nova não é a abertura a frio.** É a primeira execução de arquivos que o macOS nunca viu, o que acontece uma vez, depois de instalar o Runtime. Depois de reiniciar, os arquivos já são conhecidos, mas não estão na memória. Essa medida é do `medir-abertura-a-frio.sh`, que pede três reinicializações.
- **O tempo a mais da cópia nova vem antes do app.** Dos 4,0 s de diferença, 3,9 s são até o fim da leitura do APK. A causa provável é o macOS e os agentes de segurança lerem e conferirem cada arquivo novo; isso não foi separado.

### Fluidez

| Por quadro | Rolagem (585 quadros) | Animação (596 quadros) |
|---|---|---|
| Thread de interface: mediana e percentil 95 | 1,1 ms e 6,6 ms | 0,5 ms e 1,4 ms |
| RenderThread, com o desenho no Skia: mediana e percentil 95 | 0,2 ms e 0,3 ms | 0,2 ms e 0,5 ms |
| Quadros em que uma das duas passou dos 16,7 ms | 0 | 0 |
| Intervalos entre quadros acima de 25 ms | 25, o maior de 37 ms | 9, o maior de 35 ms |

**O desenho não é o gargalo.** O Skia na CPU usa pouco mais de 1% do período, e nenhum quadro medido estourou o tempo. Por estes números, Skia sobre Metal não traria os quadros que faltam. A janela é pequena e em escala 1: numa tela Retina o desenho cresce com os pixels, e isso também não foi medido.

**De onde vêm os quadros que faltam**, pelos instantes de uma rodada à parte, com 59,5 e 57,7 quadros por segundo ([`instantes-dos-quadros.txt`](../../evidencias/degrau-3/instantes-dos-quadros.txt)):

- **Animação:** cinco dos seis intervalos longos vêm a cada 2.017 ms, uma volta do quadrado. No recomeço, 360° e 0° dão a mesma imagem, e não há quadro novo a entregar. É da animação do app, não do Runtime.
- **Rolagem:** quatro dos 29 caem em 2, 4, 6 e 8 s, quando o roteiro inverte o sentido e a lista fica parada por um instante. Os outros 25 são irregulares, com o trabalho do quadro sempre dentro do período. A suspeita é a carga da máquina, que era de 22 nessa rodada; só uma medição com ela livre confirma. **Nota de 2026-12-24:** a carga não explicava tudo. O relógio de quadros usava um temporizador que o macOS atrasa, e a correção levou a rolagem deste app a 59,1 ([estudo](../pesquisa/desempenho-do-java.md#o-que-já-foi-corrigido)).

### CPU parado

| Janela | CPU em 60 s |
|---|---|
| À vista | 1,22% de um núcleo, toda na thread de interface |
| Coberta ou minimizada | 0,10% de um núcleo |

À vista, é o React Native pedindo um callback por quadro ([CPU parado](../roadmap/degrau-3-react-native.md#cpu-parado)). Coberta, o relógio de quadros bate a cada 250 ms, e um `setTimeout` de 1 s atrasou de 55 a 71 ms em 12 vezes ([ADR 0032](../adr/0032-relogio-de-quadros-lento-com-a-janela-coberta.md)).

## Como repetir

```sh
tests/degrau-3-react-native/medir-degrau-3.sh ROTULO          # cerca de 5 minutos, sem tomar o foco
tests/degrau-3-react-native/medir-abertura-a-frio.sh          # depois de reiniciar o Mac, três vezes
```
