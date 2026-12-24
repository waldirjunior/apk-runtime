# Medições do Degrau 5

O Orca Mobile oficial (`android-v0.0.78`), sem modificação e sem pareamento, na janela nativa de teste, 360 x 640 pontos em escala 1 e 60 Hz, num MacBook com Apple M4 e macOS 26.7.5. As metas são as de [`plano.md`](../plano.md), e as definições, as de [`qualidade.md`](../qualidade.md#medições).

## 2026-12-23 (D5.10)

Medido no commit `783da29`, por `tests/degrau-5-orca-tela-inicial/medir-degrau-5.sh` ([`medicoes-d510.txt`](../../evidencias/degrau-5/medicoes-d510.txt)), sob a trava de trabalho pesado e com a prioridade normal. **A máquina não estava quieta:** a trava só segura os trabalhos pesados do projeto, e a carga era de 10,3 no começo e de 5,8 no fim.

| Campo | Medido | Meta | Bate |
|---|---|---|---|
| Memória (pegada física, 30 s depois de abrir) | 185 MB | até 700 MB | Sim |
| CPU parado, janela à vista, 60 s | 3,02% de um núcleo | abaixo de 1% | **Não** |
| Abertura a frio, depois de reiniciar o Mac | **não medida** | até 3 s | |
| Fluidez, rolagem de Settings | 50,8 quadros por segundo | 60 | **Não** |
| Fluidez, 20 trocas de página | 56,8 quadros por segundo | 60 | **Não** |
| Processos residuais, 5 s depois de fechar | 0 | 0 | Sim |

A meta de CPU parado desta tabela é a de então. Em 2026-12-24 ela passou a ser de até 25 milhões de instruções por segundo ([plano](../plano.md#5-orçamento-de-desempenho)). Por ela, este commit também não batia: 42 milhões. A fila de mensagens sem o rastreamento, que veio depois, baixou para [37,8 milhões](../pesquisa/desempenho-do-java.md#o-app-parado-medido-de-novo), e o resto fica com o Degrau de otimização.

### Abertura

O fim da abertura é a tela inicial completa. Medianas:

| Fim da fase | Arquivos já na memória, 5 execuções | Primeira execução de uma cópia nova, 3 execuções |
|---|---|---|
| Lançador e opções da VM | 0,16 s | 2,10 s |
| VM criada | 0,37 s | 3,44 s |
| Serviços falsos e leitura do APK | 0,65 s | 4,35 s |
| Firebase, SoLoader, bibliotecas do React Native e Activity | 0,86 s | 4,76 s |
| Módulos do Expo e Hermes | 0,93 s | 4,83 s |
| Bundle | 1,12 s | 5,01 s |
| **Tela inicial completa** | **1,48 s** (1,45 a 2,06) | **5,38 s** (5,35 a 5,60) |

- **A cópia nova não é a abertura a frio.** Ela é a primeira execução de arquivos que o macOS nunca viu, uma vez por instalação do Runtime ([Degrau 3](degrau-3.md#abertura)). Dos 3,9 s a mais, 3,7 s passam antes de o app começar.
- **A abertura a frio** pede três reinicializações do Mac e fica combinada com o dono do projeto, junto com a do Degrau 3.
- Na evidência, a fase "módulos do Expo e Hermes" aparece com um tempo negativo. A linha dela é do `glog` do app, que desde a [ADR 0041](../adr/0041-fuso-idioma-e-hora-pelo-hospedeiro.md) escreve a hora no fuso do app, GMT nos testes. A tabela já soma as três horas, e o medidor foi corrigido depois.

### CPU parado

| Janela | CPU em 60 s |
|---|---|
| À vista | 3,02% de um núcleo, 97% na thread de interface |
| Coberta | 0,36% de um núcleo |

À vista, é o React Native pedindo um callback por quadro, como no [Degrau 3](../roadmap/degrau-3-react-native.md#cpu-parado).

**A porcentagem mede também a frequência do processador.** No mesmo processo, parado, em três trechos de 15 s ([`cpu-parado.txt`](../../evidencias/degrau-5/cpu-parado.txt)):

| Máquina | CPU | Instruções por segundo | Frequência média |
|---|---|---|---|
| Quieta | 3,13% | 41,7 milhões | 1,51 GHz |
| Ocupada, com quatro laços de CPU | 1,99% | 41,8 milhões | 2,80 GHz |
| Quieta, logo depois | 0,76% | 43,0 milhões | 3,71 GHz |

O trabalho é o mesmo, e só o último trecho bate a meta. Comparar duas medidas de CPU parado pela porcentagem não diz qual gasta mais; as instruções dizem.

**Não é efeito das mudanças do dia.** Os pacotes das 19h (`5089e9f`), da main das 21h (`999bb95`) e do commit medido deram de 2,8% a 4,0% e de 178 a 181 MB, em rodadas alternadas.

### Fluidez

| Por quadro | Rolagem (509 quadros) | Trocas de página (622 quadros) |
|---|---|---|
| Thread de interface: mediana e percentil 95 | 0,8 ms e 2,5 ms | 2,2 ms e 5,7 ms |
| RenderThread, com o desenho no Skia: mediana e percentil 95 | 0,4 ms e 1,9 ms | 0,9 ms e 1,9 ms |
| Quadros em que uma das duas passou dos 16,7 ms | 0 | 10 |
| Intervalos entre quadros acima de 25 ms | 72, o maior de 67 ms | 31, o maior de 251 ms |

Na rolagem, nenhum quadro estourou o tempo: os que faltam não vêm do desenho. De onde vêm não foi separado. No Degrau 3, a suspeita era a carga da máquina, e aqui ela também não estava livre. **Nota de 2026-12-24:** eram duas causas, o temporizador do relógio de quadros, que o macOS atrasa, e o roteiro, que batia no fim da página. Com as duas corrigidas, a rolagem chega a 60,0 ([estudo](../pesquisa/desempenho-do-java.md#o-que-já-foi-corrigido)).

## O que estes números não cobrem

- Uma tela Retina, com quatro vezes os pixels.
- O app pareado e em uso. A memória e a fluidez dele com o terminal aberto estão no [Degrau 6](degrau-6.md).
- A máquina livre de verdade: a trava só segura os trabalhos do projeto.

## Como repetir

```sh
tests/degrau-5-orca-tela-inicial/medir-degrau-5.sh ROTULO     # cerca de 5 minutos, sem tomar o foco
```
