# Medições finais da Primeira entrega

O que a meta D6.12 do [Degrau 6](../roadmap/degrau-6-primeira-entrega.md) pede: o orçamento de [`plano.md`](../plano.md#5-orçamento-de-desempenho), medido com o Orca Mobile oficial, sem modificação. Num MacBook com Apple M4, 10 núcleos, 16 GB e macOS 26.7.5, na tomada, no pacote final, de `b3485a1` (versão `b3485a1321c6-f23a2a1fe792`), com o JIT, em 2026-12-28. O que é de outra data está dito no lugar.

## O orçamento

| Medida | Meta | Medido | Bate | Onde |
|---|---|---|---|---|
| Memória com um terminal aberto, somando o app e os auxiliares | até 700 MB | 524 e 509 MB, 30 s depois de dez minutos de uso intenso, em duas rodadas | Sim | [abaixo](#o-app-em-uso) |
| CPU parado na tela inicial, janela à vista | até 25 milhões de instruções por segundo | 8,7 milhões | Sim | [Degrau 5](degrau-5.md#2026-12-28-com-o-jit) |
| Abertura a frio, depois de reiniciar o Mac | até 3 s | 2,26 s, numa medida só, em 2026-12-29 | Sim | [abaixo](#a-abertura-a-frio) |
| Rolagem | 60 quadros por segundo | 60,0 | Sim | [Degrau 5](degrau-5.md#2026-12-28-com-o-jit) |
| Trocas de página | 60 quadros por segundo | 59,3 | **Não**, e o desvio foi aceito em 2026-12-29 | [Degrau 5](degrau-5.md#2026-12-28-com-o-jit) |
| Processos com o app fechado | zero | 0 | Sim | [abaixo](#os-passos-do-aceite) |

**O que falta:** os dez minutos de uso de verdade, medidos no Mac do dono do projeto, e o aceite, que ele deixou em aberto enquanto usa o app. Em 2026-12-29 ele aceitou que valha uma medida só da abertura a frio, e os 59,3 quadros por segundo nas trocas de página e 59,4 na rolagem do `rn-template`.

## A abertura a frio

Por [`medir-abertura-a-frio.sh`](../../tests/degrau-3-react-native/medir-abertura-a-frio.sh), em 2026-12-29, no mesmo pacote `b3485a1` ([saída](../../evidencias/degrau-6/abertura-a-frio.txt)). **O Orca Mobile levou 2,26 s até a tela inicial completa.** Mais da metade, 1,39 s, passa antes de a máquina virtual ficar pronta.

O que a medida não tem:

- **É uma só.** O roteiro pede três, e a variação entre elas não se conhece.
- **O Mac não estava quieto.** O Orca de computador já estava aberto, e a carga vinha caindo, de 11 para 3. O script começou 14 minutos depois de iniciar a máquina. Isso pode ter pesado para os dois lados: a carga atrasa, e parte do que o app lê do sistema já podia estar na memória.

O `rn-template`, aberto em seguida com o Runtime já carregado, levou 0,64 s até o primeiro quadro. Esse tempo não é a frio.

## O app em uso

Por `aceite.py uso`, com a 0.0.82 pareada com o servidor de teste isolado: digita, enche o terminal com 400 linhas de cor e muda a largura da janela entre 360 e 1.000 pontos, sem parar, por dez minutos ([saída](../../evidencias/degrau-6/aceite-pacote-final-b3485a1.txt)).

| Rodada | Memória durante o uso | Mediana | 30 s depois | Instruções por segundo | CPU, de um núcleo |
|---|---|---|---|---|---|
| **Com o JIT, no `aceite.sh 10`** | 564 a 754 MB | 681 MB | **524 MB** | 779 milhões | 21,8% |
| Com o JIT, no par | 581 a 726 MB | 667 MB | 509 MB | 801 milhões | 18,1% |
| Sem o JIT, no par | 601 a 742 MB | 674 MB | 532 MB | 888 milhões | 20,4% |
| Sem o JIT, em 2026-12-24, no pacote de `b697bb9` | 583 a 737 MB | 668 MB | 496 MB | 964 milhões | 18,2% |

- **Durante o uso há picos acima de 700 MB,** e a mediana fica perto disso. No mais alto, o processo do app tinha 505 MB, e o da página, 229. A meta é a do app estabilizado, e trinta segundos depois do uso ela é cumprida com folga.
- **O JIT não explica os 681 MB contra os 668 de antes.** No par, feito em seguida no mesmo pacote, a mediana foi de 667 MB com ele e de 674 sem ele. As duas rodadas com o JIT diferem entre si em 14 MB, mais do que isso.
- **É um uso mais duro que o de uma pessoa,** e não o substitui. Quem mede o uso de verdade é `acompanhar_uso.py`, no [roteiro](../roadmap/aceite-da-primeira-entrega.md#2-o-que-precisa-de-alguém-no-mac).

**Uma hora de uso.** Com a 0.0.78 pareada, o terminal recebendo saída sem parar e a janela mudando de largura a cada minuto, o app passou uma hora sem queda e sem deixar processo. A memória não cresceu sem parar: a mediana foi de 444 MB nos primeiros 20 minutos e de 470 nos últimos 30, com 494 no máximo. A comparação com e sem o JIT está no [Degrau J](degrau-j.md#2026-12-28-uma-hora-de-uso-e-a-memória-com-e-sem-o-jit).

## O terminal e as listas

| Uso, com a 0.0.78 | Milhões de instruções por segundo no app |
|---|---|
| Parado na tela inicial, sem parear | 8,7 |
| Terminal aberto e parado | 22 |
| Terminal com um agente que atualiza uma linha 8 vezes por segundo | 84, e 80 na página |
| Feed com 3 agentes trabalhando | 231 |
| Lista com 10 agentes trabalhando | 492 |

A primeira linha é do pacote final. As outras são do mesmo dia, numa janela de 1200 x 800 pontos em 2x, com o JIT ligado por opção no pacote de antes, em que ele ainda vinha desligado ([Degrau J](degrau-j.md#2026-12-28-a-lista-com-agentes-o-feed-e-o-terminal-com-e-sem-o-jit)). A lista é o uso mais caro do app, e a maior parte do gasto é do React Native.

## Os passos do aceite

Os quatro passos, rodados um de cada vez no pacote final, passaram duas vezes cada, 8 de 8 ([saída](../../evidencias/degrau-6/aceite-pacote-final-b3485a1.txt)). Cada um usa uma Instalação temporária e o servidor de teste isolado.

**Juntos, como o `aceite.sh` os roda, passaram em 40 execuções seguidas,** em dez rodadas, com os testes consertados em 2026-12-28 ([saída](../../evidencias/degrau-6/aceite-juntos-40-execucoes.txt)). Antes, 18 de 68 execuções tinham falhado:

| Como os quatro rodaram juntos, antes do conserto | Falharam |
|---|---|
| `aceite.sh 10`, no pacote final | 1 de 4, o `atualizar` |
| Repetidos, com o JIT | 8 de 32 |
| Repetidos, sem o JIT | 7 de 16 |
| Repetidos, com o JIT e a cópia do Runtime já conferida pelo macOS | 2 de 16 |

Nenhuma das causas era do Runtime, e o pacote final continua o mesmo:

- **A cópia nova do Runtime que cada passo faz,** nas 16 primeiras. O macOS confere cada arquivo de código novo na primeira carga, e com quatro cópias ao mesmo tempo o app passava mais de dez segundos parado nisso. Agora o teste pede essa conferência antes de abrir o app, com o mesmo programa do `runtime instalar`.
- **A lista de projetos, que se move,** nas outras duas. A página do Orca mostra os projetos antes de o servidor dizer que não há bots, e a resposta põe a seção "Bots" em cima. O teste lia a posição, a lista descia, e o toque caía em "projeto", que recolhe, ou em "No bots yet.", que não faz nada. Uma gravação de dentro da página pegou o primeiro caso ([prova](../../evidencias/degrau-6/toque-na-lista-que-se-move.txt)). O segundo não foi gravado: é o que o mesmo movimento explica. Agora o teste espera a lista inteira.
- **O menu de aba nova, que cresce depois de aberto,** apareceu na sexta rodada com os dois primeiros consertos. O servidor de teste enxergava os agentes instalados neste Mac, e um deles entrava no menu enquanto o teste lia a posição. Agora o sandbox dele esconde `/opt` e `/usr/local`. E duas posições iguais só valem se a página desenhou um quadro entre elas: ocupada, ela para no meio da animação.

O teste passou a conferir em que o toque caiu, e falha com o nome do que ele acertou.

Os tempos da rede são das duas rodadas um a um. Os quadros por segundo da saída contínua são de 2026-12-24, sem o JIT, por `medir-saida-continua.sh`, três vezes seguidas.

| Passo | Resultado |
|---|---|
| A rede cai e volta | O terminal responde em 0,3 e 1,7 s, na mesma sessão |
| A rede dá lugar a outra, com outro endereço | 1,8 e 3,1 s, na mesma sessão |
| Fechar e abrir, duas vezes | Nenhum processo fica; abre pareado, na mesma sessão |
| APK de outro app | Recusado: "é o APK de apkruntime.hello, e não de dev.orca.app" |
| Atualizar da 0.0.78 para a 0.0.82, e voltar | Pareado, na mesma sessão, nas duas direções |
| Saída contínua no terminal, cerca de 1.400 linhas por segundo | 58,5 a 58,7 quadros por segundo, para um mínimo de 30 |
| Remover | Sem Instalação, Lançador, credencial, processo nem sobra na Biblioteca do usuário |

## O que estes números não cobrem

- A queda do Wi-Fi de verdade, o sono do Mac e uma VPN. Os testes mudam a rede por dentro do app.
- Uma tela Retina nas medidas de fluidez, que são em escala 1, e telas acima de 60 Hz.
- Outro Mac.
- A saída contínua no terminal com o JIT, e uma lista de agentes no pacote final.

## Como repetir

```sh
tests/degrau-5-orca-tela-inicial/medir-degrau-5.sh ROTULO     # cerca de 5 minutos
tests/degrau-6-primeira-entrega/aceite.sh                     # cerca de 4 minutos; com 10, os dez de uso
tests/degrau-6-primeira-entrega/aceite.py PASSO               # um passo só, cerca de 1 minuto
tests/degrau-6-primeira-entrega/medir_terminal.py             # cerca de 2 minutos
tests/degrau-6-primeira-entrega/medir-saida-continua.sh       # menos de 1 minuto
tests/degrau-j-java-mais-rapido/uso_longo.py 60               # uma hora; com -Xusejit:false no fim, sem o JIT
tests/degrau-3-react-native/medir-abertura-a-frio.sh          # uma vez antes, e depois de cada reinicialização
```
