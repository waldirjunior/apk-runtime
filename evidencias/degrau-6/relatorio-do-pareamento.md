# Relatório do pareamento e do terminal, Degrau 6 (D6.3 a D6.6)

2026-12-23. O Orca Mobile oficial (`android-v0.0.78`), no Runtime, pareia colando o código, abre um terminal, aceita digitação, teclas de controle e colagem, desenha a saída e muda o número de colunas com a janela. **Contra um servidor de teste; com o Orca de verdade falta o aceite do dono do projeto.**

## Commits

- 0382d30, em `main` por 5089e9f: matriz grande nova vem zerada depois de uma coleta (`patches/art/0086`).
- c1a68ef, em `main` por e260058: `Os.mmap`, `Os.msync` e `Os.madvise` com os números do Android, a auditoria do `madvise` e o custo do conserto.
- 7b5195f, em `main` por 999bb95: o servidor de teste isolado, o teste do pareamento, `getMemoryInfo` e os documentos.
- 153b0cd, ainda fora de `main`: a revisão da rede ([relatório](relatorio-da-rede.md#revisão-da-rede-2026-12-23)). O teste do pareamento passa a cortar a rede do app, em vez de derrubar o servidor junto, e a trocá-la por outra. O terminal volta em 1,8 s nos dois casos.
- Antes, na pilha da frente Shims: `getAppActiveNotifications` e `getMyMemoryState` (bfb84b3), e o Cmd+V na página, da frente WebView.

## O isolamento do servidor

`orca serve --mobile-pairing` recusa o loopback. O caminho oficial que serve é o servidor em `127.0.0.1` e, depois, `orca pair --mobile --address`. O teste roda o orcad do Orca instalado, clonado para uma pasta temporária, com HOME e dados próprios e sob um perfil de sandbox. O kernel recusa ler `/Users`, o chaveiro, o launchd, outros programas de `/Applications`, sinalizar outros processos e conectar a qualquer porta que não a dele. Antes de parear, o teste confere cada recusa, confere que a mesma sonda funciona fora do sandbox e lista o que os processos têm aberto.

Um limite: o filtro de rede do sandbox não distingue `127.0.0.1` de todas as interfaces na hora de escutar. Quem garante o loopback é o `--bind`, e o `lsof` confere.

O código de pareamento passa por um arquivo que só o usuário lê e é apagado depois de usado. O teste confere que a credencial não está no log nem em claro na Instalação.

## O que se achou

1. **Matriz Java com lixo.** Em 5 de 72 pareamentos repetidos, cerca de 1 em 14, o app recusava a página do servidor (a mensagem do commit 0382d30 diz 1 em 6, que era de uma rodada curta). A causa era do ART no macOS, valia para qualquer app desde o Degrau 0 e está consertada. O que prova o conserto é o teste direto: de 199 a 240 matrizes sujas em cada 240, e nenhuma depois; as 21 repetições sem falha do pareamento, sozinhas, não bastariam.
2. **`MS_SYNC` descartava as páginas** em vez de as gravar no arquivo, para quem chamasse `Os.msync`. Consertado.
3. **Cmd+V chegava ao terminal como Ctrl+V.** Consertado pela frente WebView.

## O que fica em aberto

- **Uma abertura de terminal voltou para a lista de projetos**, e a causa não é conhecida: [o que se mediu](#o-terminal-que-voltou-à-lista).
- **A CPU parada depende da frequência do núcleo**, e o que sobra é do app: [a conta](#a-cpu-parada).
- **Cmd+V de várias linhas** as junta com espaço: o campo do app é de uma linha. O botão de colar do app mantém as linhas.

## O terminal que voltou à lista

Aconteceu uma vez, às 19:33 de 2026-12-23, com a máquina muito carregada. Em **281 aberturas** seguidas, em quatro condições, não houve outra:

| Condição | Aberturas | Falhas |
|---|---|---|
| Três sessões ao mesmo tempo, cada abertura num workspace novo | 137 | 0 |
| Duas sessões, com a verificação de outra frente ao lado | 36 | 0 |
| Servidor congelado de 0,5 a 12 s logo antes do toque em "Terminal" | 10 | 0 |
| Pausas aleatórias de 0,2 a 7 s no servidor, no app e nos processos da página, desde o pareamento | 98 | 0 |

Das 281, 47 foram a primeira depois de parear, o caso da falha.

A captura da falha diz duas coisas: o workspace estava "Sleeping", ou seja, nenhum terminal foi criado; e a lista não tinha o aviso "That workspace no longer exists", com que o app volta quando o workspace some.

| Hipótese | Por que saiu |
|---|---|
| O servidor demorou a criar o terminal | O app espera, mesmo com 12 s |
| O processo da página caiu | O macOS guarda um relatório de cada queda, e não há nenhum da página nesse horário |
| O teste tocou no botão de voltar, ou o Enter o acionou | Em 259 aberturas, com cada toque, tecla e navegação da página registrados, nenhum foi parar nele, e a página nunca voltou sozinha |
| O pacote era outro | O teste copia sempre o pacote do dia, na falha e nas repetições |

**A hipótese que sobra** é o app ter remontado a página, que renasce na lista. O código dele faz isso uma vez quando a página acusa um erro ou não carrega no prazo. Ele anota cada remontagem num diário, que não foi guardado naquela vez. O teste agora o guarda, em `falha-pagina.txt`: a próxima falha diz se foi isso, e por quê.

## A CPU parada

Os 3,9% de antes somavam três coisas. Medido de novo com a máquina quieta, por processo e por thread, com as instruções executadas, que não mudam com o relógio do núcleo:

| Estado | Instruções por segundo | CPU |
|---|---|---|
| Tela inicial do Orca Mobile | 43 milhões | 4,2% |
| Lista de projetos, na página | 44 milhões, mais 24 da página | 4,6% |
| Terminal aberto, com o cursor piscando | 47 milhões, mais 2,5 da página | 2,2% |
| Terminal sem foco | 46 milhões, mais 8 da página | 1,0% |
| Janela coberta | 8 milhões | 0,2% |
| `rn-template`, à vista | 35 milhões | 0,9% |
| `hello-kotlin`, um app comum, à vista | nenhuma | 0,0% |

1. **A thread que dirige o app no teste** relia um arquivo a cada 20 ms e gastava, sozinha, de 5% a 7% com o núcleo devagar. Era do teste, não do app, e agora ela espera sem acordar.
2. **A frequência do núcleo.** O trabalho é o mesmo em todos os estados à vista, e a CPU foi de 4,2% a 1,0%: com a máquina quieta, o macOS põe o app num núcleo a cerca de 1,3 GHz. A comparação de 1,1% do React Native com 3,9% do Orca Mobile misturava as duas coisas.
3. **O app pede um quadro a cada batida da tela, sem desenhar nada.** É toda a CPU que sobra, na thread de interface: 60 voltas por segundo. Do tempo dela, 28% são do Reanimated, 22% do React Native, 13% dos temporizadores do JavaScript e do resto do app, e 37% do framework, que entrega a batida. A diferença para o `rn-template` é o Reanimated: 10 milhões de instruções por segundo.

O cursor piscando, a página, o WebSocket e os auxiliares do CEF, juntos, ficam abaixo de 1%.

**Num Android seria igual, e mais barato.** O pedido de quadro é do código do app, e lá acontece do mesmo jeito. A diferença é que aqui o ART só interpreta. Estimativa, não medida: se o código compilado gastar de 15 a 30 vezes menos instruções que o interpretador, são de 1,5 a 3 milhões por segundo, cerca de 0,1% de um núcleo de celular.

**O que o Runtime pode fazer** é uma decisão, e não um defeito a corrigir: espaçar as batidas também com a janela à vista, quando nada é desenhado nem tocado há algum tempo, como já faz com ela coberta ([ADR 0032](../../docs/adr/0032-relogio-de-quadros-lento-com-a-janela-coberta.md)). A 20 batidas por segundo, o gasto cairia a cerca de um terço. O preço é um temporizador do JavaScript poder atrasar até 50 ms, inclusive o que entrega a saída do terminal.

**Com a tela bloqueada não foi medido**, porque bloquear a tela do Mac em uso não cabe num teste. Se o macOS disser que a janela está coberta, como diz com a tela apagada, vale o número da janela coberta. Falta conferir.

## Visto de passagem

Com o app inteiro em prioridade de fundo (`taskpolicy -b`), ele não abriu: o macOS respondeu com o erro -36, de leitura, à pergunta sobre as autoridades certificadoras. Só aconteceu nessa condição, que ninguém usa.

## O que não foi provado

O Orca em uso, o endereço da rede local e o aviso do macOS, o relay da Orca, a queda real da rede, o sono do Mac (o teste congela o app e o servidor por 20 s, o que não é o mesmo) e o `top`, barrado pelo isolamento. O roteiro está em [`degrau-6-conferencia-manual-do-pareamento.md`](../../docs/roadmap/degrau-6-conferencia-manual-do-pareamento.md).
