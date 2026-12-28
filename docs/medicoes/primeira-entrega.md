# Medições finais da Primeira entrega

O que a meta D6.12 do [Degrau 6](../roadmap/degrau-6-primeira-entrega.md) pede: o orçamento de [`plano.md`](../plano.md#5-orçamento-de-desempenho), medido com o Orca Mobile oficial, sem modificação. Num MacBook com Apple M4, 10 núcleos, 16 GB e macOS 26.7.5, no pacote de `b697bb9`, que tem o mesmo conteúdo do `main` de `2e619ff`, com o nterp e sem o JIT, em 2026-12-24.

## O orçamento

| Medida | Meta | Medido | Bate | Onde |
|---|---|---|---|---|
| Memória com um terminal aberto, somando o app e os auxiliares | até 700 MB | 496 MB, 30 s depois de dez minutos de uso intenso | Sim | [abaixo](#o-app-em-uso) |
| CPU parado na tela inicial, janela à vista | até 25 milhões de instruções por segundo | 16,9 milhões | Sim | [Degrau 5](degrau-5.md#2026-12-24-com-o-nterp) |
| Abertura a frio, depois de reiniciar o Mac | até 3 s | **não medida**: pede três reinicializações | | [roteiro](../roadmap/aceite-da-primeira-entrega.md#3-o-que-precisa-reiniciar) |
| Rolagem | 60 quadros por segundo | 60,0 | Sim | [Degrau 5](degrau-5.md#2026-12-24-com-o-nterp) |
| Trocas de página | 60 quadros por segundo | 59,2 | **Não** | [Degrau 5](degrau-5.md#2026-12-24-com-o-nterp) |
| Processos com o app fechado | zero | 0 | Sim | [abaixo](#os-passos-do-aceite) |

**O que falta:** a abertura a frio e os dez minutos de uso de verdade, no Mac do dono do projeto. O desvio nas trocas de página espera a decisão dele. O JIT, em andamento no [Degrau J](../roadmap/degrau-j-java-mais-rapido.md), pode mudar os dois.

## O app em uso

Por `aceite.py uso`, com a 0.0.82 pareada com o servidor de teste isolado: digita, enche o terminal com 400 linhas de cor e muda a largura da janela entre 360 e 1.000 pontos, sem parar.

| Duração | Memória durante o uso | Mediana | 30 s depois | Instruções por segundo | CPU, de um núcleo |
|---|---|---|---|---|---|
| 1 minuto, no `aceite.sh` | 563 a 667 MB | 623 MB | 467 MB | 928 milhões | 19,5% |
| **10 minutos** | 583 a 737 MB | 668 MB | **496 MB** | 964 milhões | 18,2% |

- **Durante o uso há picos acima de 700 MB.** Em que momento eles aparecem não foi separado. No mais alto, o processo do app tinha 493 MB, e o da página, 224. A meta é a do app estabilizado, e trinta segundos depois do uso ela é cumprida com folga.
- **A mediana sobe 45 MB de um para dez minutos.** São duas rodadas só: isso não separa crescimento de variação entre rodadas. Um uso de horas não foi medido aqui.
- **É um uso mais duro que o de uma pessoa,** e não o substitui. Quem mede o uso de verdade é `acompanhar_uso.py`, no [roteiro](../roadmap/aceite-da-primeira-entrega.md#2-o-que-precisa-de-alguém-no-mac).

## O terminal e as listas

| Uso, com a 0.0.78 | Milhões de instruções por segundo no app |
|---|---|
| Parado na tela inicial, sem parear | 16,9 |
| Terminal aberto e parado | 34, e 2 na página ([série](../../evidencias/degrau-6/terminal-com-o-nterp.txt)) |
| Terminal com um agente que atualiza uma linha 8 vezes por segundo | 89, e 43 na página |
| Feed com 3 agentes trabalhando | 331 |
| Lista com 10 agentes trabalhando | 832 |

As duas últimas são de antes, já com o nterp e com a área redesenhada corrigida ([Degrau 6](degrau-6.md#2026-12-24-a-lista-com-agentes-trabalhando)). A lista é o uso mais caro do app, e a maior parte do gasto é do React Native.

## Os passos do aceite

Por `aceite.sh` ([`aceite.txt`](../../evidencias/degrau-6/aceite.txt)), cada um numa Instalação temporária e contra o servidor de teste isolado. Os quadros por segundo da saída contínua são do `medir-saida-continua.sh`, três vezes seguidas, no pacote com as correções do desenho que vieram depois do `2e619ff`.

| Passo | Resultado |
|---|---|
| A rede cai e volta | O terminal responde em 2,1 s, na mesma sessão |
| A rede dá lugar a outra, com outro endereço | 0,7 s, na mesma sessão |
| Fechar e abrir, duas vezes | Nenhum processo fica; abre pareado, na mesma sessão |
| APK de outro app | Recusado: "é o APK de apkruntime.hello, e não de dev.orca.app" |
| Atualizar da 0.0.78 para a 0.0.82, e voltar | Pareado, na mesma sessão, nas duas direções |
| Saída contínua no terminal, cerca de 1.400 linhas por segundo | 58,5 a 58,7 quadros por segundo, para um mínimo de 30 |
| Remover | Sem Instalação, Lançador, credencial, processo nem sobra na Biblioteca do usuário |

## O que estes números não cobrem

- A queda do Wi-Fi de verdade, o sono do Mac e uma VPN. Os testes mudam a rede por dentro do app.
- Uma tela Retina nas medidas de fluidez, que são em escala 1, e telas acima de 60 Hz.
- Outro Mac.
- O JIT.

## Como repetir

```sh
tests/degrau-5-orca-tela-inicial/medir-degrau-5.sh ROTULO     # cerca de 5 minutos
tests/degrau-6-primeira-entrega/aceite.sh                     # cerca de 4 minutos; com 10, os dez de uso
tests/degrau-6-primeira-entrega/medir_terminal.py             # cerca de 2 minutos
tests/degrau-6-primeira-entrega/medir-saida-continua.sh       # menos de 1 minuto
tests/degrau-3-react-native/medir-abertura-a-frio.sh          # uma vez antes, e depois de cada reinicialização
```
