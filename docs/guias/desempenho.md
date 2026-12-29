# Desempenho: o que se mediu, com que ferramenta e com que erros

Este guia responde quanto custa rodar um app Android neste Runtime, como cada número foi medido, para onde vai o tempo e que erros de medição o projeto cometeu.

Estado: em `main`, o Java começa no nterp, o interpretador rápido do ART, e o JIT compila os métodos mais usados; memória, processos residuais e a CPU com o Orca Mobile parado batem a meta.

## O problema

O Runtime roda o ART, a máquina virtual Java do Android, num processo comum do macOS. No Android, o ART compila o código do sistema na fábrica e o do app no aparelho. Aqui, tudo o que é Java começa num interpretador, o nterp ([como](art-no-macos.md#o-nterp-e-o-interpretador-em-c-de-reserva)), e o que mais roda é compilado durante a execução, pelo [JIT](art-no-macos.md#o-jit). O código C++ do app, do React Native e do motor de JavaScript roda direto no processador.

O dono do projeto pôs duas condições no começo: não deixar o computador lento e poder crescer com desempenho. Elas viraram um orçamento, com uma meta por medida ([plano](../plano.md#5-orçamento-de-desempenho)):

| Medida | Meta |
|---|---|
| Memória, somando o app e os auxiliares, com um terminal aberto | até 700 MB |
| CPU com o app parado na tela inicial e a janela à vista | até 25 milhões de instruções por segundo |
| Abertura a frio, depois de reiniciar o Mac | até 3 s |
| Rolagem e animação | 60 quadros por segundo |
| Processos com o app fechado | zero |

O **Orca Mobile**, um app React Native público, é o App âncora: o app cujo funcionamento define a primeira entrega. Os números abaixo são dele, salvo onde o texto diz outra coisa.

## Os números de hoje

Todos são de um MacBook com Apple M4 e macOS 26.7.5. Todos são com o JIT, no pacote de `b3485a1`, e os que o texto dá com o nterp são de 2026-12-24.

| O que | Valor | Bate a meta? | Onde foi medido |
|---|---|---|---|
| Memória com um terminal aberto | 524 e 509 MB, 30 s depois de dez minutos de uso intenso, em duas rodadas; durante ele, picos de até 754 MB | Sim | [Primeira entrega](../medicoes/primeira-entrega.md#o-app-em-uso), 2026-12-28 |
| Memória na tela inicial, sem parear | 181 MB | Sim | [Degrau 5](../medicoes/degrau-5.md), 2026-12-28 |
| Parado na tela inicial | 8,7 milhões de instruções por segundo; com o nterp, 16,9 | Sim | [Degrau 5](../medicoes/degrau-5.md), 2026-12-28 |
| Abertura, com os arquivos já na memória | 0,85 s; com o nterp, 0,97 | Não é a medida da meta | [Degrau 5](../medicoes/degrau-5.md), 2026-12-28 |
| Abertura a frio | 2,26 s, numa medida só | Sim | [Primeira entrega](../medicoes/primeira-entrega.md#a-abertura-a-frio), 2026-12-29 |
| Rolagem | 60,0 quadros por segundo | Sim | [Degrau 5](../medicoes/degrau-5.md), 2026-12-28 |
| Trocas de página | 59,3 quadros por segundo; com o nterp, 59,2 | **Não** | [Degrau 5](../medicoes/degrau-5.md), 2026-12-28 |
| Processos 5 s depois de fechar | 0 | Sim | [Degrau 5](../medicoes/degrau-5.md), 2026-12-28 |

Um app Kotlin mínimo, sem React Native, gasta bem menos: 0,77 s da linha de comando ao primeiro quadro, 71 MB parado e 0,00% de CPU ([Degrau 1](../medicoes/degrau-1.md)). O custo do Orca Mobile parado vem do que o app pede, como a seção seguinte mostra.

## Para onde vai o tempo

### O app parado trabalha 60 vezes por segundo

O React Native pede um aviso a cada batida da tela enquanto o app está na frente, haja ou não o que desenhar. O Orca Mobile soma a isso uma biblioteca de animação que faz o mesmo. São 60 voltas por segundo, sem um pixel novo. A conta por dono: 28% da biblioteca de animação, 22% do React Native, 13% dos temporizadores e do resto do app, e 37% do framework, que entrega a batida ([relatório](../../evidencias/degrau-6/relatorio-do-pareamento.md#a-cpu-parada)).

Num Android acontece o mesmo. A diferença é o preço de cada volta, que depende de quem executa o Java:

| Operação, em instruções da máquina | `switch`, até 2026-12-24 | nterp | JIT |
|---|---|---|---|
| Chamar um método virtual | 1.095 | 216 | 62 |
| Chamada de Java para código nativo (JNI comum) | 2.079 | 786 | 809 |
| Uma mensagem na fila do Android | 94.351 | 44.632 | 7.529 |
| Um quadro com um aviso vazio | 391.761 | 149.960 | 84.483 |

Os valores do `switch` são do [estudo](../pesquisa/desempenho-do-java.md#para-onde-vão-as-700-mil-instruções), e os do nterp e do JIT, do [Degrau J](../medicoes/degrau-j.md#custo-de-cada-operação). O quadro do `switch` foi medido antes da retirada do rastreamento, descrita abaixo.

### O desenho não é o gargalo

O Skia, a biblioteca de desenho do Android, roda na CPU. Numa janela em escala 2 de quase a tela toda, com 4,9 milhões de pixels, a mediana foi de 2,9 ms por quadro, num período de 16,7 ms ([medida](../pesquisa/desempenho-do-java.md#os-quadros-que-faltam)). O plano previa trocar para a GPU se faltassem quadros. A medição mostrou que a troca não os traria.

## O que deixou o Runtime mais rápido

Cada linha é uma mudança em `main`. Sem outra fonte na linha, o antes e o depois são do [mesmo estudo](../pesquisa/desempenho-do-java.md#o-que-já-foi-corrigido).

| Mudança | Antes | Depois |
|---|---|---|
| O relógio de quadros pede ao macOS um temporizador preciso ([`quadros.rs`](../../crates/host/src/quadros.rs)) | 55,8 quadros por segundo na rolagem | 59,9 |
| A thread de desenho espera pelo mesmo temporizador ([patch](../../patches/frameworks/base/0066-espera-precisa-no-renderthread.patch)) | 30 a 44 quadros por segundo no toque de um botão | 60 |
| Consultar a fila de mensagens sem esperar não passa mais por um temporizador ([`fila.rs`](../../crates/host/src/fila.rs)) | 10.000 instruções | 1.716 |
| O rastreamento do Android 16, desligado mas ainda chamado, sai da fila de mensagens ([registro](../../patches/frameworks/rastreamento-fora-da-fila-de-mensagens.md)) | 154.850 instruções por mensagem | 94.351 |
| As classes do sistema não são verificadas de novo a cada abertura ([patch](../../patches/art/0066-verificar-so-as-classes-do-app.patch)) | 1,42 s de abertura | 1,32 s |
| O Java roda no nterp, no lugar do `switch` ([ADR 0033](../adr/0033-nterp-com-a-base-da-janela-no-x20.md), [medida](../medicoes/degrau-j.md)) | 37,7 milhões de instruções por segundo com o app parado | 17,5 milhões |
| O JIT compila os métodos mais usados ([ADR 0034](../adr/0034-codigo-compilado-com-a-referencia-inteira-no-registrador.md), [medida](../medicoes/degrau-j.md#2026-12-28-a-lista-com-agentes-o-feed-e-o-terminal-com-e-sem-o-jit)) | 832 milhões de instruções por segundo na lista com 10 agentes trabalhando | 492 milhões |
| Com a janela coberta, o relógio bate a cada 250 ms ([ADR 0032](../adr/0032-relogio-de-quadros-lento-com-a-janela-coberta.md)) | 1,1% a 1,4% de um núcleo, no template do React Native | 0,10% |

Uma mudança de memória também conta. O macOS não devolvia a memória que o ART liberava, e o heap inteiro ficava residente. O conserto levou o pico do conjunto de testes de 261 para 124 MB ([Degrau 0](../medicoes/degrau-0.md), [patch](../../patches/art/0030-zerar-e-devolver-memoria-no-macos.patch)).

## O JIT

O ART tem três modos. O `switch` é o interpretador em C++, o mais lento. O **nterp** é um interpretador em montagem, que não gera código. O **JIT** compila os métodos mais usados durante a execução, e vem ligado desde 2026-12-28. O Orca Mobile pareado, no mesmo pacote, sem o JIT e com ele ([medida](../medicoes/degrau-j.md#2026-12-28-a-lista-com-agentes-o-feed-e-o-terminal-com-e-sem-o-jit)):

| Instruções por segundo no app | nterp | JIT |
|---|---|---|
| Lista, com 10 agentes trabalhando | 832 milhões | 492 milhões |
| Feed, com 3 agentes trabalhando | 332 milhões | 231 milhões |
| Terminal, com um agente escrevendo | 108 milhões | 84 milhões |

A memória não mudou nesses usos, nem em [20 minutos de terminal](../medicoes/degrau-j.md#2026-12-28-uma-hora-de-uso-e-a-memória-com-e-sem-o-jit). O pacote cresceu 3,9 MB. Um protótipo mediu os três com o Orca Mobile, antes da entrada do nterp ([estudo](../pesquisa/desempenho-do-java.md#recomendação)):

| | `switch` | nterp, protótipo | nterp e JIT, protótipo |
|---|---|---|---|
| Abertura, arquivos na memória | 1,34 s | 0,99 s | 0,88 s |
| Parado, instruções por segundo | 42 milhões | 19 milhões | 13 milhões |
| Trocas de página, quadros por segundo | 57,4 | 58,7 | 59,0 |

O nterp entregou perto de três quartos do ganho. O JIT traz um risco maior: um erro do compilador dá resultado errado, e não só lentidão. No protótipo, compilando tudo, um dos 90 testes do ART falhou em quatro de cinco rodadas ([detalhe](../pesquisa/desempenho-do-java.md#o-nterp-e-o-jit-no-macos)). O dono do projeto decidiu fazer os dois. A falha vinha de quem chama o código compilado, e não do compilador ([prova](../../evidencias/degrau-j/jit/queda-conhecida.txt)). Hoje a verificação completa roda os testes do compilador, e fica vermelha com um defeito plantado nele ([prova](../../evidencias/degrau-j/jit/defeitos-plantados.txt)).

## Como medir

| O que | Ferramenta | Por quê |
|---|---|---|
| Trabalho de CPU | Instruções executadas, pelo `proc_pid_rusage` do macOS ([`comparar.py`](../../tests/desempenho-do-java/comparar.py)) | Não muda com a frequência do processador. Entre rodadas iguais varia menos de 1% |
| Custo de uma operação do Java | A mesma leitura em volta de um laço ([`medir_custo_do_java.py`](../../tests/desempenho-do-java/medir_custo_do_java.py)) | Separa o interpretador do resto do app |
| Memória | Pegada física (`Physical footprint` do `vmmap`) | A memória residente conta páginas de arquivo que o sistema descarta quando quer |
| Tempo por quadro | `FrameMetrics`, do próprio framework ([Degrau 1](../medicoes/degrau-1.md)) | Separa a thread de interface do desenho e da entrega |
| Abertura | Do comando ao quadro que mostra a tela, conferido por imagem ([Degrau 3](../medicoes/degrau-3.md#abertura)) | O aviso de "conteúdo na tela" do React Native sai antes de haver conteúdo |
| Duas versões do Runtime | Rodadas alternadas entre elas, na mesma máquina ([`comparar.py`](../../tests/desempenho-do-java/comparar.py)) | A carga da máquina pesa igual nas duas |

Duas regras ajudaram. A primeira é registrar a carga da máquina junto do número. A segunda é não medir resposta com prioridade baixa: os testes do projeto rodam com prioridade reduzida, e nela o mesmo app deu 16 a 17 quadros por segundo, contra 61 na prioridade normal ([relatório](../../evidencias/degrau-5/relatorio-orca.md)).

## Os erros de medição que cometemos

**A porcentagem de CPU media o processador.** O mesmo app, parado, deu 3,13%, 1,99% e 0,76% em três trechos seguidos, com o mesmo número de instruções ([medida](../medicoes/degrau-5.md#cpu-parado)). Com a máquina quieta, o macOS põe o app num núcleo lento, e o mesmo trabalho aparece como mais CPU. A meta de 1% foi trocada por um teto de instruções.

**A memória residente variou sem mudança no app.** Foi de 124 a 177 MB em cinco execuções iguais ([Degrau 1](../medicoes/degrau-1.md)). O projeto passou a usar a pegada física.

**O teste entrou na conta.** A thread que dirigia o app no teste relia um arquivo a cada 20 ms e gastava sozinha de 5% a 7% de um núcleo ([relatório](../../evidencias/degrau-6/relatorio-do-pareamento.md#a-cpu-parada)). Agora ela dorme até receber um comando.

**O roteiro da rolagem não rolava o tempo todo.** Ele batia no fim da página e parava, e sem mudança na tela não há quadro novo. A animação do template tinha outro teto: a cada volta, 360 graus e 0 grau dão a mesma imagem, e o máximo possível era 59,5 ([Degrau 3](../medicoes/degrau-3.md#fluidez)).

**A culpa foi posta na carga da máquina.** As primeiras medidas de fluidez não bateram a meta com a máquina ocupada, e a suspeita registrada foi essa. Havia também um defeito do Runtime: o temporizador comum do macOS atrasava cada quadro em até meio período. Só apareceu quando alguém mediu o atraso, em vez de esperar uma máquina livre.

**Uma rodada boa virou conclusão.** A primeira versão do estudo do JIT dizia que os 90 testes passavam no modo "compila tudo". Era a única rodada boa de cinco ([detalhe](../pesquisa/desempenho-do-java.md#o-nterp-e-o-jit-no-macos)).

**A energia parecia uma boa meta.** Saiu de duas rodadas de 15 segundos. Em cinco rodadas de 60 segundos, variou demais ([medida](../pesquisa/desempenho-do-java.md#a-meta-de-cpu-parada)).

**A primeira execução de uma cópia nova foi confundida com abertura a frio.** Ela leva 5,38 s, contra 1,48 s na mesma medição com os arquivos na memória. Dos 3,9 s a mais, 3,7 s passam antes de o app começar ([Degrau 5](../medicoes/degrau-5.md#abertura)). A causa provável é o macOS conferir cada arquivo que nunca viu. Isso acontece uma vez por instalação do Runtime.

**Uma fase da abertura saiu com tempo negativo.** O app passou a escrever o log no fuso dele, e o medidor comparava com a hora do Mac ([Degrau 5](../medicoes/degrau-5.md#abertura)).

## Armadilhas

| Sintoma | Causa | Solução |
|---|---|---|
| A CPU parada muda de uma medida para outra sem mudança no app | A porcentagem depende da frequência do núcleo | Contar instruções |
| Quadros perdidos com a CPU quase parada | Temporizador comum, que o macOS junta a outros e atrasa | `NOTE_CRITICAL` no `kqueue`, só com a janela à vista |
| Memória que cresce com o `-Xmx`, sem o app usar | No macOS o ART zerava com `memset` em vez de devolver as páginas | [Patch `art/0030`](../../patches/art/0030-zerar-e-devolver-memoria-no-macos.patch) |
| Um terço das chamadas de cada mensagem não faz nada | Rastreamento desligado do Android 16, que ainda monta os objetos | [Retirada na montagem do framework](../../patches/frameworks/rastreamento-fora-da-fila-de-mensagens.md) |
| CPU ocupada depois da primeira tecla num campo | O AppKit tentava oferecer senhas e o sandbox recusava, sem parar | Preferência que desliga a oferta ([janela e quadros](janela-e-quadros.md#armadilhas)) |
| Uma abertura isolada de 18 s | Primeira execução de um pacote recém-compilado | Descartar a primeira e dizer isso ([Degrau 6](../medicoes/degrau-6.md)) |

## Sem resposta ainda

- **A variação da abertura a frio.** Ela foi medida uma vez só, com o JIT e com outro app já aberto. Quanto ela varia de uma vez para outra não se sabe.
- **O uso contínuo.** Com o terminal aberto e em uso, uma leitura avulsa deu de 15% a 17% de um núcleo só no app ([Degrau 6](../medicoes/degrau-6.md)). Nenhum teste cobre esse caso com roteiro.
- **A máquina livre de verdade.** Várias medidas foram feitas com outros trabalhos em andamento, e os documentos dizem quais.
- **Por que a thread de desenho fica mais lenta** nas trocas de página, com o nterp e de novo com o JIT.
- **Compilar na instalação.** Só foi estudado no papel. O macOS não executa código de arquivo sem assinatura, e isso muda o desenho ([estudo](../pesquisa/desempenho-do-java.md#compilar-na-instalação-aot)).
- **Outros Macs.** Todas as medidas são de uma máquina só.

## Onde ler mais

- [O desempenho do Java no Runtime](../pesquisa/desempenho-do-java.md), o estudo completo.
- Medições por Degrau: [0](../medicoes/degrau-0.md), [B](../medicoes/degrau-b.md), [1](../medicoes/degrau-1.md), [3](../medicoes/degrau-3.md), [4](../medicoes/degrau-4.md), [5](../medicoes/degrau-5.md) e [6](../medicoes/degrau-6.md).
- [Orçamento de desempenho](../plano.md#5-orçamento-de-desempenho), com o porquê de cada meta.
- [Janela, desenho e Quadros](janela-e-quadros.md), sobre os 60 quadros por segundo.
- [Saídas brutas do estudo](../../evidencias/desempenho/medicoes.txt).
