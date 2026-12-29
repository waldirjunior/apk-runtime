# O desempenho do Java no Runtime

2026-12-24, revisto no mesmo dia. Estudo para o portão P4, com o Orca Mobile oficial (`android-v0.0.78`) e o `rn-template`, num MacBook com Apple M4 e macOS 26.7.5. A decisão é do dono do projeto, e nada do porte começou: o que compila Java é um protótipo, fora do produto.

**Depois do estudo:** o nterp entrou no Runtime em 2026-12-24, e o app parado foi medido de novo no produto ([Degrau J](../roadmap/degrau-j-java-mais-rapido.md), [medições](../medicoes/degrau-j.md)). O texto abaixo é o que se sabia antes.

## Recomendação

**Aprovar agora a troca do interpretador de hoje pelo nterp, e decidir o JIT depois, com medida nova.** O nterp é o interpretador rápido do próprio ART, em assembly. Ele não gera código, e já entrega a maior parte do ganho:

| Orca Mobile | Hoje | nterp | nterp e JIT | Parte do ganho que o nterp entrega |
|---|---|---|---|---|
| Abertura, arquivos na memória | 1,34 s | 0,99 s | 0,88 s | 76% |
| Parado, instruções por segundo | 42 milhões | 19 milhões | 13 milhões | 78% |
| Trocas de página, quadros por segundo | 57,4 | 58,7 | 59,0 | 78% |

O que sobra para o JIT é 0,11 s na abertura, 6 milhões de instruções por segundo com o app parado e a thread de interface mais folgada: 1,1 ms por quadro na rolagem, contra 1,5 ms com o nterp. Em troca, ele traz o [risco alto](#riscos-do-jit) de um compilador que o protótipo mal testou.

- **O que não fazer agora:** o JIT, Skia sobre Metal, compilar na instalação (AOT) e espaçar as batidas da tela.
- **A meta de CPU parada, de 1%, continua fora com qualquer caminho.** Proponho trocá-la por um teto de instruções por segundo ([abaixo](#a-meta-de-cpu-parada)).

**A rolagem do Orca Mobile já bate a meta**, sem compilar nada: o que faltava era um defeito do nosso relógio de quadros, corrigido neste estudo.

## Comparação

"Hoje" é o Runtime com as correções deste estudo, menos a retirada do rastreamento, que veio depois. Orca Mobile, salvo onde dito. Os números são medianas ([`medicoes.txt`](../../evidencias/desempenho/medicoes.txt)).

| | Hoje | **nterp** | nterp e JIT | AOT na instalação | 20 batidas por segundo, sem compilar |
|---|---|---|---|---|---|
| Abertura, arquivos na memória | 1,34 s | **0,99 s** | 0,88 s | 0,64 s ou menos (1) | não muda |
| Abertura do `rn-template` | 0,83 s | **0,69 s** | 0,66 s | não medida | não muda |
| Parado: instruções por segundo | 42 milhões | **19 milhões** | 13 milhões | como o JIT (2) | 16 milhões |
| Parado: CPU | 3,8% | **3,1%** | 2,7% | como o JIT (2) | 1,6% |
| Rolagem, quadros por segundo (3) | 60,0 | **59,7** | 60,0 | como o JIT (2) | não muda |
| Rolagem do `rn-template`, quadros por segundo (3) | 58,95 | **59,30** | 58,95 | como o JIT (2) | não muda |
| Rolagem do `rn-template`: thread de interface, percentil 95 | 13,2 ms | **9,9 ms** | 7,5 ms | como o JIT (2) | não muda |
| Trocas de página, quadros por segundo | 57,4 | **58,7** | 59,0 | como o JIT (2) | não muda |
| Trocas de página: RenderThread, percentil 95 (4) | 2,2 ms | **3,2 ms** | 3,8 ms | não medida | não muda |
| Memória, 35 s depois de abrir (3) | 179 MB | **167 MB** | 178 MB | não medida | 179 MB |
| Tamanho do trabalho | feito | **1 meta** | não fechado | não fechado | 1 meta |
| Risco | | **baixo** | alto | alto | baixo, com atraso nos temporizadores |

1. Medido no JIT, com a verificação de classes desligada: é o que se ganha só por verificar o app na instalação. O código já pronto na abertura tiraria mais, e isso não foi medido.
2. Estimativa: parado e na rolagem, o código que importa já está compilado nos dois casos.
3. **Dentro do ruído.** Os quadros da rolagem variam meio quadro por segundo entre rodadas iguais, e a memória, com o nterp, foi de 178 MB numa rodada e 156 MB na outra. Nenhum dos três modos se separa por estas linhas. O `rn-template` fica em 59 nos três: o que falta ali não é velocidade do Java.
4. A RenderThread, que é código nativo, fica mais lenta nos dois modos rápidos. A causa não foi investigada. Cabe com folga nos 16,7 ms do quadro.

## Para onde vão as 700 mil instruções

O Orca Mobile parado pede um quadro a cada batida da tela e não desenha nada. São 42 milhões de instruções por segundo, ou 700 mil por batida, só no processo do app. A [separação por dono](../../evidencias/degrau-6/relatorio-do-pareamento.md#a-cpu-parada), da frente Rede: 28% do Reanimated, 22% do React Native, 13% dos temporizadores do JavaScript e do resto do app, e 37% do framework.

**Quase tudo é o preço de interpretar.** O interpretador de hoje é o `switch`, o mais lento dos três modos do ART. Cada operação do Java, em instruções da máquina, com o app parado:

| Operação | Hoje | nterp | JIT |
|---|---|---|---|
| Uma volta de laço com contas | 266 | 60 | 8 |
| Ler e escrever campos | 1.191 | 215 | 12 |
| Chamar um método virtual | 1.095 | 216 | 47 |
| Criar um objeto | 1.271 | 274 | 180 |
| Chamada JNI comum | 2.079 | 784 | 785 |
| Chamada JNI rápida (`@FastNative`) | 2.039 | 380 | 105 |
| **Uma mensagem na fila** (`Handler`) | 154.850 | 61.791 | 32.299 |
| **Um quadro com um callback vazio** (`Choreographer`) | 391.761 | 169.508 | 120.898 |

- **A fila de mensagens** faz cerca de 150 chamadas de Java por mensagem. Perto de um terço são chamadas de rastreamento do Android 16 (`PerfettoTrace`), que não fazem nada e só custam porque são interpretadas. Elas já saíram do Runtime, depois da tabela acima ([o ganho](#o-que-já-foi-corrigido)).
- **O JNI** é pequeno: 2 mil instruções por chamada, contra 155 mil de uma mensagem.
- **O nosso** é pequeno, com um desperdício só, já corrigido: olhar a fila sem esperar custava 10.000 instruções por vez.

### O que já foi corrigido

| Correção | Antes | Depois |
|---|---|---|
| O relógio de quadros pedia ao macOS um temporizador comum, que o sistema atrasa em até meio quadro. Agora pede o preciso, só com a janela à vista | Orca Mobile a 55,8 quadros por segundo; `rn-template` a 53,2 | 59,9 e 59,1 |
| Olhar a fila sem esperar | 10.000 instruções | 1.716 |
| As chamadas de rastreamento em cada mensagem da fila, que não faziam nada | Mensagem: 154.850 instruções. Orca Mobile parado: 41,9 milhões por segundo | 94.351 e 37,8 milhões |
| A RenderThread esperava o quadro num temporizador comum ([detalhe](#os-quadros-que-faltam)) | Toque num botão animado a 30 a 44 quadros por segundo | 60 |
| As classes do sistema eram verificadas a cada abertura. Elas vêm da pasta do Runtime, em que o sandbox não deixa o app escrever ([`art/0066`](../../patches/art/0066-verificar-so-as-classes-do-app.patch)). As de qualquer outro DEX continuam sendo | Orca Mobile em 1,42 s; `rn-template` em 0,89 s | 1,32 e 0,81 s |

Os 50,8 quadros por segundo da medição do Degrau 5 tinham também uma parte do teste: a rolagem batia no fim da página e parava. O teste foi ajustado.

### O app parado, medido de novo

Cinco rodadas alternadas de 60 s, com a carga da máquina abaixo de 2 no começo de cada uma, somando todos os processos do app. Mediana e, entre parênteses, a menor e a maior:

| Orca Mobile parado | Hoje | nterp | Hoje, sem o rastreamento | nterp, sem o rastreamento |
|---|---|---|---|---|
| Milhões de instruções por segundo | 41,9 (41,6 a 41,9) | 18,5 (18,4 a 18,6) | 37,8 (37,8 a 38,0) | 16,9 (16,8 a 16,9) |
| Energia, em mW | 2,1 (1,9 a 2,3) | 1,1 (1,1 a 1,3) | 1,9 (1,7 a 2,0) | 1,6 (1,0 a 2,3) |
| Despertares por segundo | 60,2 (60,2 a 60,2) | 60,2 (60,2 a 60,2) | 60,2 (60,1 a 60,2) | 60,2 (60,2 a 60,2) |
| CPU, em % de um núcleo | 2,0 (1,9 a 2,4) | 1,3 (1,2 a 1,8) | 1,9 (1,8 a 2,2) | 1,7 (1,2 a 2,0) |

- **As instruções separam os casos:** entre rodadas iguais elas variam menos de 1%. A energia e a CPU variam mais: a CPU deu 2,0% aqui e 3,8% na tabela de cima, com o mesmo trabalho.
- **Os despertares são 60 por segundo em todos**, um por batida da tela. O nterp faz cada um custar menos, e não os reduz.
- **Tirar o rastreamento poupa 10%** das instruções hoje e 9% com o nterp. O comportamento do app não muda: no `framework.jar` do Android 16 a opção do rastreamento é a constante `false`, e as chamadas passam por um construtor que não faz nada. Depois desta medida, a retirada entrou na montagem do framework, para todos os apps ([registro](../../patches/frameworks/rastreamento-fora-da-fila-de-mensagens.md)).

## Os quadros que faltam

**Na rolagem do Orca Mobile, não falta mais nenhum.** O `rn-template` fica em 59 nos três modos. Nas trocas de página do Orca Mobile faltam 2,6 por segundo, e o nterp devolve 1,2. Sobra um intervalo longo por troca.

**Skia sobre Metal não ajudaria.** O período é de 16,7 ms, e o desenho na CPU, na RenderThread, usa:

| Janela, em escala 2 | Pixels | Mediana | Percentil 95 |
|---|---|---|---|
| Orca Mobile, 360 x 640 pontos | 0,9 milhão | 2,7 ms | 3,2 ms |
| `rn-template`, 360 x 640 pontos | 0,9 milhão | 1,1 ms | 1,7 ms |
| `rn-template`, 1440 x 850 pontos, quase a tela toda | 4,9 milhões | 2,9 ms | 5,1 ms |

O pior percentil 95, com o JIT e a janela grande, foi de 6,2 ms. Um app que desenhe muito mais por quadro, como um jogo ou um mapa, mudaria a resposta.

**A animação que anda só na RenderThread perdia quadros, e não perde mais.** O toque num botão ou um indicador de progresso anima sem a thread de interface. A RenderThread esperava a hora do quadro num temporizador comum, que o macOS adia: fora do Runtime, a mesma espera atrasou 8,2 ms na mediana, meio quadro. Com o temporizador preciso, o mesmo do relógio de quadros ([`frameworks/base/0066`](../../patches/frameworks/base/0066-espera-precisa-no-renderthread.patch)), a animação do botão do `hello-kotlin` foi de 30 a 44 para 60 quadros por segundo.

## O nterp e o JIT no macOS

**O protótipo.** São cerca de 320 linhas mudadas em 24 arquivos do ART ([`art.patch`](../../evidencias/desempenho/prototipo/art.patch)), mais a conversão do nterp para o formato do macOS ([`gerar-nterp.txt`](../../evidencias/desempenho/prototipo/gerar-nterp.txt)).

| O que faltava | Como ficou | Para quem |
|---|---|---|
| **As referências.** O código usa 32 bits como endereço, e no macOS os objetos ficam numa janela alta ([ADR 0009](../adr/0009-janela-de-referencias-do-heap-alinhada-a-4-gib.md)) | O registrador `x20`, que o nosso coletor de lixo não usa, guarda a base da janela, e toda referência lida é completada com ela | nterp e JIT |
| **A memória executável** | Uma região `MAP_JIT`, com a permissão que o pacote já tem ([ADR 0016](../adr/0016-memoria-do-codigo-carregado.md)). Nenhuma permissão nova | JIT |
| **A convenção de chamada da Apple** | Pesa nas chamadas JNI. Elas seguem pelo caminho genérico que já funciona, e por isso o JNI comum não melhora com o JIT | JIT |
| **As exceções** | Exceção, referência nula e estouro de pilha passam nos testes do ART | nterp e JIT |
| **O tamanho** | A `libart` cresce de 8,1 para 12,2 MB. A `vixl`, que entra junto, tem licença BSD | JIT |

**O que foi provado:** nos dois modos, o Orca Mobile abre, rola e troca de página, e o `rn-template` passa no roteiro inteiro, com as mesmas imagens. Dos 90 testes do ART que o Runtime já usa, passam os 90 com o nterp e com o JIT ([`testes-do-art.txt`](../../evidencias/desempenho/testes-do-art.txt)).

**O JIT ainda tem defeito.** Compilando cada método na primeira chamada, os 90 passaram numa rodada, e nas quatro seguintes um falhou: `017-float` ou `027-arithmetic`. O processo cai ao juntar um número de ponto flutuante a um texto, quando o C++ recebe de um método compilado uma referência incompleta. O mesmo caminho existe no modo normal do JIT. A primeira versão deste estudo dizia que os 90 passavam nesse modo, com base na única rodada boa.

**O que esses 90 testes não cobrem.** Eles são os do runtime, de número até 175. O ART tem 850 testes numerados até 999, e as séries de 4xx a 9xx, que exercitam o compilador, ficaram de fora. Entre elas, trocar um método em execução pelo compilado (OSR, 570) e voltar do compilado para o interpretador (deoptimização, 597).

### A meta do nterp

**O nterp no produto:** a conversão no build, os 90 testes do ART nos dois interpretadores e uma opção da VM para voltar ao de hoje, que continua no pacote.

Uma exigência do porte, que o protótipo não cumpre: as macros que completam referências (`DECODE_HEAP_REF` e `NORMALIZE_HEAP_REF`) **não emitem nada**, em silêncio, para um registrador fora da lista delas. No produto isso tem de ser erro de compilação.

### Os riscos das referências, no nterp e no JIT

- **Ler um objeto por uma referência incompleta** derruba o app na hora, porque o macOS não deixa nada mapeado naquela faixa. Ainda assim o defeito pode passar despercebido: o do parágrafo acima só aparece em algumas rodadas.
- **Marcar o cartão do objeto errado não falha na hora.** O cartão diz ao coletor de lixo quais objetos mudaram. Se a conta usa a referência incompleta, a marca vai para outro lugar, e o coletor pode liberar um objeto ainda em uso. O erro aparece depois, longe da causa. O porte precisa conferir cada ponto que marca cartão e testar com o coletor rodando a todo momento.
- **Cada versão nova do Android** traz mudanças nesse código, e os patches precisam ser refeitos.

### Riscos do JIT

**O risco é alto, e o tamanho do trabalho não está fechado.** Um erro do compilador dá resultado errado, e não só lentidão.

| O que o protótipo desligou | Precisa voltar? |
|---|---|
| As versões em assembly de métodos comuns (`String`, `Math`, `Unsafe`, `VarHandle`) | Sim, para valer o ganho em código que as usa. Sem elas o resultado é certo, só mais lento |
| O código direto para chamadas JNI | Decide-se com medida. Pede a convenção de chamada da Apple |
| A vetorização de laços | Não, até um app mostrar que precisa |
| O compilador rápido, que tem gerador próprio | Não |
| Os atalhos para métodos triviais | Não |
| O desmontador, que mostra o código gerado | Sim, para investigar defeitos. Não vai no produto |

- **A escrita no código fica aberta demais.** Para gravar um método, a thread chama `pthread_jit_write_protect_np(0)`, e isso abre a escrita em **toda** região `MAP_JIT` para ela, inclusive nas bibliotecas nativas do APK. Dura a gravação, e só naquela thread, que por esse tempo não executa nada dali.
- **A pilha do Java não aparece** nos relatórios de queda do macOS.

**O critério para decidir o JIT**, além da medida nova sobre o nterp já no produto. Os testes do ART, nos modos JIT e "compila tudo":

| O que prova | Testes |
|---|---|
| Troca do método em execução (OSR) | `570-checker-osr`, `570-checker-osr-locals` |
| Volta ao interpretador | `471-deopt-environment`, `513-array-deopt`, `597-deopt-busy-loop`, `597-deopt-invoke-stub`, `597-deopt-new-string`, `602-deoptimizeable`, `652-deopt-intrinsic`, `656-loop-deopt`, `680-checker-deopt-dex-pc-0` |
| Suposição sobre classes que deixa de valer | a série `616-cha` |
| Marcação de cartões | `2247-checker-write-barrier-elimination`, `2272-checker-codegen-honor-write-barrier-kind` |
| Referência completada em todo ponto | `2231-checker-heap-poisoning`, que passa pelos mesmos pontos do código |
| Memória do código | `667-jit-jni-stub`, `708-jit-cache-churn` |
| O resto do compilador | as séries 4xx a 7xx |

E uso longo do Orca Mobile pareado, com o terminal aberto e a memória do código medida.

## Compilar na instalação (AOT)

Não foi prototipado. **Só verificar o app na instalação não gera código**, e por isso não depende do porte do compilador. Compilar depende: o gerador é o mesmo do JIT.

O macOS só executa código de arquivo se ele for assinado ([ADR 0016](../adr/0016-memoria-do-codigo-carregado.md)). Isso separa três casos:

| O que compilar | Onde | O que o macOS permite |
|---|---|---|
| O framework e a imagem de boot | No nosso build | Vai no pacote dentro de uma biblioteca assinada por nós, e a memória é compartilhada entre os apps |
| O app | No Instalador, com o `dex2oat` | O arquivo não tem assinatura nossa: o código seria copiado para memória `MAP_JIT` a cada abertura, e ela é de cada processo |
| Só a verificação do app | No Instalador, com o `dex2oat` | Não é código: nada impede |

O último dá o melhor retorno sem carregar código: no máximo, de 1,34 para 1,09 s com o interpretador de hoje, e de 0,88 para 0,64 s com o JIT. É o passo que faz sentido depois do nterp, se a abertura importar. O Instalador passaria a rodar o `dex2oat` ao instalar o app e de novo a cada versão do Runtime ([ADR 0047](../adr/0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md)).

Seriam o `dex2oat` no macOS, a verificação na instalação, a imagem de boot assinada e o código do app. **Os dois últimos só valem se a abertura a frio passar dos 3 s**, e ela não tinha sido medida quando este estudo foi escrito. Em 2026-12-29 ela deu [2,26 s, numa medida só](../medicoes/primeira-entrega.md#a-abertura-a-frio).

## Espaçar as batidas para 20 por segundo

A proposta da frente Rede: com nada desenhado nem tocado por algum tempo, o relógio bate a cada 50 ms. Medida com o relógio sempre nesse ritmo:

| Orca Mobile parado | 60 batidas | 20 batidas |
|---|---|---|
| Sem compilar | 42 milhões de instruções por segundo, 3,8% | 16 milhões, 1,6% |
| Com o JIT | 13 milhões, 2,7% | 7 milhões, 1,5% |

**Não recomendo, e menos ainda com o Java mais rápido:** o ganho cai de 27 para 6 milhões de instruções por segundo. O preço continua inteiro. Um temporizador do JavaScript atrasa até 50 ms, inclusive o que entrega a saída do terminal, que é o uso principal do Orca Mobile. Se a CPU em porcentagem for o critério, este é o caminho mais barato, e ainda assim não chega a 1%.

## A meta de CPU parada

**A porcentagem mede a frequência do processador tanto quanto o app.** Com a máquina quieta, o macOS põe o app num núcleo devagar, e o mesmo trabalho aparece como mais CPU: o [Degrau 5](../medicoes/degrau-5.md#cpu-parado) mediu de 0,8% a 3,1% com as mesmas instruções.

**As instruções não têm esse defeito**, e separam os casos com folga. A primeira versão deste estudo propunha um teto de energia, de 2 mW, tirado de duas rodadas de 15 s. Medida de novo, a energia varia demais para servir de meta.

**Proposta: até 25 milhões de instruções por segundo, com o Orca Mobile parado na tela inicial e a janela à vista, somando os processos do app.** Já sem o rastreamento, hoje ele faz 37,8 milhões e não bate. Com o nterp faz 16,9 milhões e bate, com folga para uma versão nova do app. A decisão é do dono do projeto.

## No Windows e no Linux

Lido no código, não provado.

- **Linux:** o nterp, o JIT e o AOT para x86_64 já existem no AOSP e rodam em computador. O heap fica nos 4 GiB baixos, e o trabalho das referências não se aplica.
- **Windows:** o gerador x86_64 serve, e o heap também pode ficar nos 4 GiB baixos. Faltam a convenção de chamada entre o código gerado e o C++, a detecção de referência nula pelo mecanismo de exceções do Windows e o nterp no formato do sistema. É parte do porte do ART, que ainda não existe para Windows.
- **O que se reaproveita do macOS:** os testes, o modo que compila tudo e a escolha das opções. O ajuste das referências é só do macOS.

## O que não foi verificado

- O nterp e o JIT em uso longo, com o Orca Mobile pareado e o terminal aberto, e o crescimento da memória do código.
- A abertura a frio com o nterp. Com o JIT, há [uma medida só](../medicoes/primeira-entrega.md#a-abertura-a-frio), de 2026-12-29.
- O AOT, em qualquer parte.
- Os testes do ART fora dos 90 do subconjunto da D0.7, entre eles os do compilador.
- Por que a RenderThread fica mais lenta com o nterp e com o JIT.

## Como repetir

```sh
python3 tests/desempenho-do-java/medir_custo_do_java.py                                # custo por operação
python3 tests/desempenho-do-java/comparar.py orca parado 2 hoje=saida/pacote          # ou abertura, rolagem, trocas
```

As duas aceitam outro pacote e outras opções da VM, que é como o protótipo foi medido. O que falta para refazê-lo está em [`evidencias/desempenho/prototipo`](../../evidencias/desempenho/prototipo/LEIA.md).
