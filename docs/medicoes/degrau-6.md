# Medições do Degrau 6

No MacBook do projeto (Apple M4, 10 núcleos, macOS 26). As medições finais da Primeira entrega (D6.12) estão em [`primeira-entrega.md`](primeira-entrega.md).

## 2026-12-23, a rede (D6.1 e D6.2)

Medido por `tests/degrau-6-primeira-entrega/medir_rede.py` ([`evidencias/degrau-6/medicoes-da-rede.txt`](../../evidencias/degrau-6/medicoes-da-rede.txt)), com outras frentes trabalhando na máquina: os tempos servem para comparar entre si.

| Medida | Resultado |
|---|---|
| CPU do `hello-rede` parado por 60 s, com um WebSocket com TLS aberto | 4 ms (0,01%) |
| Abertura de um programa curto com a confiança do Mac | 0,69 s (mediana de 9) |
| A mesma, sem ler a confiança do Mac | 0,56 s |

**A leitura da confiança custa de 0,12 a 0,14 s por abertura**, quase tudo a resposta do macOS; escrever as autoridades acontece só quando elas mudam. Uma das aberturas levou 18 s: era a primeira execução do pacote recém-compilado, e não se repetiu nas 14 seguintes.

A espera por rede não gasta CPU: a thread que acompanha a conectividade dorme até o macOS avisar uma mudança, e cada conexão do OkHttp dorme na leitura do socket.

Os avisos do kernel sobre endereços (`AF_ROUTE`), contados por 23 minutos com o Mac em uso: menos de 50, e nenhum era de endereço. É o que acorda a thread da rede além das mudanças de verdade.

## 2026-12-23, o pareamento e o terminal (D6.3 a D6.6)

O Orca Mobile oficial pareado com o servidor de teste, na janela de teste, com outras frentes trabalhando (carga de 15 a 30). As quatro primeiras linhas são de `tests/degrau-6-primeira-entrega/pareamento.py`, que as repete a cada execução; a memória e a CPU foram medidas à parte, uma vez.

| Medida | Resultado |
|---|---|
| Quadros por segundo da página, com cerca de 1.450 linhas de saída por segundo | 60 a 61 |
| Colunas do terminal com a janela de 360, 1000 e 1200 pontos | 43, 82 e 107 |
| Terminal de volta depois de a rede cair e voltar, com as conexões encerradas | 1,8 s |
| Terminal de volta depois de a rede dar lugar a outra, com outro endereço | 1,8 s |
| Terminal de volta depois de o servidor reiniciar | 1,6 s |
| Terminal de volta depois de 20 s com o servidor ou o app parado | 0,3 a 0,6 s |
| Memória com o terminal aberto, somando o app e os auxiliares | 451 MB (meta: 700 MB) |
| CPU com o terminal aberto e parado, em 25 s | de 1,0% a 4,6% de um núcleo, com o mesmo trabalho: 47 milhões de instruções por segundo no app (**meta: 1%**) |
| A mesma, com a janela coberta | 0,2% |

A CPU parada foi remedida no mesmo dia, com a máquina quieta. A porcentagem muda com a frequência do núcleo, e por isso valem as instruções. O valor anterior, 3,9%, incluía a thread que dirige o app no teste. A conta por processo e por thread está no [relatório do pareamento](../../evidencias/degrau-6/relatorio-do-pareamento.md#a-cpu-parada).

A meta de 1% desta tabela era a de então. A de hoje, de até 25 milhões de instruções por segundo, vale para o app parado na tela inicial ([plano](../plano.md#5-orçamento-de-desempenho)).

## 2026-12-24, no Mac do dono do projeto, com o Orca dele

Medido pelo coordenador no app instalado e em uso, no Runtime do commit `f9dd045`, com o interpretador de antes do nterp. É uma leitura avulsa, sem roteiro.

| Medida | Resultado |
|---|---|
| Memória logo depois de parear, somando o app e os auxiliares | 547 MB (meta: 700 MB) |
| Só o app, logo depois de parear | 391 MB |
| Só o app, mais tarde | 342 MB |
| CPU só do app, com o terminal aberto | de 15% a 17% de um núcleo |

A amostra do processo mostra essa CPU repartida entre a composição da página, a GPU do CEF, a thread principal, o JavaScript do React Native e a thread de interface. Os testes de então mediam o terminal parado e a saída contínua, e não esse uso.

### O mesmo uso, medido nos testes

`tests/degrau-6-primeira-entrega/medir_terminal.py` ([`terminal-com-agente.txt`](../../evidencias/degrau-6/terminal-com-agente.txt)), com o servidor de teste: um programa no terminal gira um indicador e muda um contador na mesma linha, 8 vezes por segundo. Orca Mobile 0.0.78, janela de 1200 x 800 pontos em 2x, tela de 60 Hz, interpretador de antes do nterp, 15 s por medida, com outras frentes trabalhando.

| Medida | Terminal parado | Com o agente |
|---|---|---|
| Quadros pedidos pela página, por segundo | 0 | 23,0 |
| Quadros entregues à janela, por segundo | 2,0, do cursor que pisca no campo de texto | 9,4 |
| Desenhos das Views do app, por segundo | 0 | 0 |
| Área que muda em cada quadro da página, de 2400 x 1600 pixels | 2 x 38 pixels, o cursor | 517 x 30 pixels, a linha |
| Processo do app | 52 milhões de instruções/s | 134 milhões de instruções/s |
| Processo da página | 2 milhões de instruções/s | 48 milhões de instruções/s |
| CPU do app, e a frequência média do núcleo | 2,1%, a 1,8 GHz | 5,0%, a 2,4 GHz |

A 0.0.82 gasta o mesmo: 136 milhões no app e 46 milhões na página, com o agente.

- **Uma mudança pequena não redesenha a página nem a janela.** Cada atualização vira um quadro da página, e ela só redesenha a linha que mudou. As Views do app não se desenham: a página é uma camada própria da janela.
- **Nada na página anda a 60 quadros por segundo.** Ela pede três `requestAnimationFrame` por atualização, do emulador de terminal, e não há animação de CSS em curso.
- **A thread de interface anda, parada ou não.** O React Native pede um callback a cada batida da tela, para o Fabric, o `NativeAnimated` e o gesture-handler, sem desenhar nada. São cerca de 43 milhões de instruções por segundo, os mesmos do app parado ([Degrau 5](degrau-5.md#cpu-parado)). É do app, e num telefone também acontece. O que o Runtime pode mudar é o preço de cada callback, que é o do interpretador.
- **O que uma atualização custa:** cerca de 10 milhões de instruções no app e 6 milhões na página. No app, a CPU se reparte entre o JavaScript do React Native, que recebe a mensagem e a repassa à página, o Chromium, que compõe o quadro, a GPU e a conexão.
- **Um desperdício era do Runtime, e saiu.** A cópia do quadro levava o retângulo que envolve todas as mudanças que o buffer perdeu. Com o cursor piscando no fundo e o agente escrevendo no topo, eram 517 x 1438 pixels em vez de duas áreas pequenas, e um buffer que ficou mais de três quadros fora era copiado inteiro. Agora cada mudança é copiada em separado, e a página lembra as 32 últimas. Na amostra de 12 s, a cópia caiu de 38 para 5 aparições, e a thread principal, de 0,69% para 0,34% de um núcleo.

**Com o nterp** ([`terminal-com-o-nterp.txt`](../../evidencias/degrau-6/terminal-com-o-nterp.txt)), a mesma medida no pacote de `b697bb9`, igual ao `main` de `2e619ff`, com outras frentes trabalhando (carga de 9,4 a 8,3). Com o agente vale a mediana segundo a segundo: os dois processos têm surtos isolados, de até 500 milhões num segundo, cuja causa não foi separada.

| Milhões de instruções por segundo | Terminal parado: antes | agora | Com o agente: antes | agora |
|---|---|---|---|---|
| Processo do app | 52 | **34** | 134 | **89** |
| Processo da página | 2 | 2 | 48 | 43 |

Nos primeiros 30 s, a página ainda gasta até 600 milhões de uma vez, uma ou duas vezes, numa thread de fundo do Chromium. A medida espera isso passar.

**Os 15% a 17% do Mac do dono do projeto não foram reproduzidos.** Duas diferenças explicariam boa parte, e nenhuma foi conferida naquele Mac:

- **A frequência do núcleo.** O mesmo trabalho deu 4,2% de um núcleo a 3,7 GHz e 5,0% a 2,4 GHz. Com a máquina quieta, o Degrau 5 mediu o app a 1,5 GHz. Pela conta, o trabalho desta tabela daria ali de 8% a 10%.
- **O que o agente escreve.** Um agente de verdade pode redesenhar mais de uma linha e mais de 8 vezes por segundo.

A medida seguinte naquele Mac, em instruções e sem terminal aberto, mostrou um gasto bem maior, de outra origem: [a lista com agentes trabalhando](#2026-12-24-a-lista-com-agentes-trabalhando).

## 2026-12-24, a primeira abertura depois de instalar um Runtime

O macOS confere cada arquivo com código na primeira vez que ele é carregado (`XprotectService`), e guarda o resultado por arquivo. Um Runtime novo tem dezenas de bibliotecas, e quem esperava por isso era o usuário, na primeira abertura. O `runtime instalar` passou a fazer o macOS conferir tudo antes, sem executar nada do Runtime ([ADR 0047](../adr/0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md#nota-de-2026-12-24-depois-do-aceite)).

Medido com o comando de verdade, em pastas temporárias, com o Orca Mobile 0.0.78 sem janela, do comando até o React Native começar. A máquina estava ocupada por outras frentes (carga de 30 a 38), uma rodada de cada:

| Medida | Antes | Depois |
|---|---|---|
| `runtime instalar` | 1,7 s | 18,2 s |
| **Primeira abertura** | **17,5 s** | **1,07 s** |
| Segunda abertura | 1,04 s | 1,15 s |
| Primeira carga do motor das páginas | 2,1 s | 0,04 s |

Numa rodada anterior, com menos carga, a primeira abertura sem preparo levou 9,8 s e 5,1 s, e o preparo, de 6,6 s a 9,8 s.

- **O que não explica o tempo:** ler os arquivos antes. Com todos já na memória, a primeira abertura ainda levou 5,0 s.
- **O que explica:** com cada arquivo mapeado como código antes, ela levou de 1,1 s a 1,8 s. Na primeira carga das bibliotecas, o `XprotectService` gastou 2,35 s de CPU em 2,58 s; na segunda, nada.

## 2026-12-24, a lista com agentes trabalhando

No Mac do dono do projeto, em uso, com vários agentes trabalhando e sem terminal aberto, o processo do app gastava de 1.150 a 1.270 milhões de instruções por segundo (medida do coordenador, no commit `f9dd045`). A thread de interface e a `RenderThread` não paravam.

`tests/degrau-6-primeira-entrega/medir_agentes.py` ([`lista-com-agentes.txt`](../../evidencias/degrau-6/lista-com-agentes.txt)) reproduz isso com o servidor de teste: dez terminais que se declaram trabalhando, sem agente de verdade, e o app parado na lista. Orca Mobile 0.0.78, janela de 1200 x 800 pontos em 2x, tela de 60 Hz, 8 s por medida.

| Orca Mobile 0.0.78, com o nterp | Antes | Com os patches |
|---|---|---|
| Feed (3 indicadores), milhões de instruções por segundo no app | 682 | **331** |
| Agents (10 indicadores), milhões de instruções por segundo no app | 1.329 | **832** |
| Pixels repintados por quadro, no Feed | 3,2 milhões | 11 mil |
| Pixels repintados por quadro, em Agents | 3,2 milhões | 69 mil |
| `RenderThread`, de um núcleo | de 15% a 18% | de 2% a 4% |
| Quadros por segundo | 59 a 60 | 59 a 60 |

Os pixels são os que o hwui repinta de verdade: a área que mudou, unida ao que o buffer perdeu enquanto estava fora da tela, num retângulo só. Sem agentes, o app gasta de 24 a 39 milhões. A 0.0.82 gasta o mesmo: 345 no Feed e 816 na lista.

O nterp entrou na `main` durante este trabalho. Antes dele e dos patches, os mesmos usos gastavam 1.020 e 2.002 milhões, perto do que se viu no Mac do dono do projeto.

**De onde vem.** Cada agente trabalhando tem um anel que gira uma vez por segundo, animado pelo driver nativo do React Native. A cada batida da tela, a thread de interface muda a rotação de cada anel, e a janela se redesenha.

**O que é do app.** Os 60 quadros por segundo e o trabalho de cada um na thread de interface. De 703 amostras dela em uso, 53% são o `NativeAnimated` aplicando a rotação, uma View de cada vez, e 11% são avisos de antes do desenho. O código nosso é 1%. Num telefone é igual, com o código compilado. Aqui ele é interpretado pelo nterp, que já corta metade.

**O que era nosso, e saiu:**

- **A área redesenhada.** O hwui não sabia onde desenha uma View que não recorta os filhos, e todas as do React Native são assim. Na dúvida, redesenhava até o primeiro ancestral que recorta: a lista inteira, por causa de anéis de 20 pontos. É do AOSP, e num telefone a GPU absorve. Aqui o desenho é em CPU. A lista de desenho passou a medir onde desenha ([patch 0080](../../patches/frameworks/base/0080-area-redesenhada-pelo-conteudo.patch)), e o que não dá para medir continua como era. `scripts/teste_area_redesenhada.py` compara cada quadro com o mesmo redesenhado por inteiro, pixel a pixel, em 25 tipos de mudança.
- **A fila de camadas.** O pipeline de CPU nunca a esvaziava: cada quadro redesenhava de novo todas as camadas que já tinham mudado alguma vez, e a fila mantinha vivas as Views que já saíram da tela ([patch 0081](../../patches/frameworks/base/0081-fila-de-camadas-esvaziada-no-pipeline-de-cpu.patch)).

**O que a segunda revisão achou nas camadas, e saiu no mesmo dia.** Cada passo novo do teste foi rodado antes sem a correção dele:

- **A camada que encolhe parava a fila** ([patch 0083](../../patches/frameworks/base/0083-camada-sem-desenho-nao-descarta-as-outras.patch)). Com uma mudança por desenhar fora do tamanho novo, as camadas seguintes ficavam velhas, e ela mesma nunca mais se redesenhava. Uma View que muda de tamanho se grava de novo e não cai nisso. O teste chega ao caso pela API pública de `RenderNode`.
- **`View.buildLayer()` escondia que um nó mudou de pai,** e o lugar antigo ficava na tela. A correção está no patch 0080. Um item de lista animado com `withLayer()` que recebe uma View de outro passa por ali.
- **O desenho parado com camadas por desenhar** volta certo, sem mudança no código. Com a fila apagada de propósito a cada quadro, o passo falha.
- **A janela que muda de tamanho com uma camada por desenhar** também sai certa. Ali todas as Views visíveis se gravam de novo e a camada é refeita inteira. Por isso esse passo não percebe a fila apagada: quem prova o dano pendente com outro tamanho é o da camada que encolhe.

**O que foi tentado e não entrou.** No Android, a thread de interface só espera o desenho quando há imagem que ela pode mudar. O pipeline de CPU a faz esperar em todo quadro. Um patch que tirava a espera deu 60,4 quadros por segundo nas trocas de página, contra 60,4 sem ele, e 60,0 contra 60,0 na rolagem ([`espera-pelo-desenho.txt`](../../evidencias/degrau-6/espera-pelo-desenho.txt)). Sem ganho, ficou de fora: ele ainda teria de tratar as imagens que um shader ou um efeito guarda e que o app pode mudar durante o desenho.

**O custo do percurso.** Numa árvore de 2.000 Views em dez grupos aninhados, todos girando em todo quadro, medir a área custa 0,8 milhão de instruções por quadro a mais, em 50; numa de 50 Views, 0,5 milhão, em 3. Esse é o pior caso: nada fica de fora do que se repinta. O limite de 64 nós por mudança segura a conta: sem ele, seriam 20 milhões. Em troca, um grupo com mais nós do que isso continua a redesenhar até o ancestral que recorta.

**O que resta** é quase todo o trabalho do React Native por anel e por quadro. Dez anéis ainda gastam 832 milhões de instruções por segundo, e cada anel a mais custa cerca de 70 milhões. Baixar daí depende do JIT.

**Os ícones cortados na troca de escala são do app, e não do desenho.** Num pacote sem estes patches, com o app aberto em 1x e a janela levada para 2x, os textos já montados ficam com metade do tamanho. Ao trocar de aba, os ícones que mudam de estado saem com o dobro do tamanho, e só o primeiro quarto deles aparece. De volta a 1x, e com outra troca de aba, tudo se conserta. Aberto já em 2x, o app sai inteiro: o jeito de contornar é fechar e abrir de novo no monitor em que ele vai ficar. O app declara que trata a mudança de densidade sozinho (`density` em `configChanges`), e por isso o Android não recria a Activity. Mas o React Native não remonta os textos, e cada nó do `react-native-svg` guarda a densidade de quando foi criado. Num Android com mudança de densidade, o código é o mesmo. Aqui aparece mais, porque basta levar a janela para um monitor de outra escala.

## 2026-12-29, o Orca Mobile ao fechar

Orca Mobile 0.0.82 pareado com o servidor de teste, 20 fechamentos em cada pacote ([`medir_fechamento.py`](../../tests/degrau-6-primeira-entrega/medir_fechamento.py), [saída](../../evidencias/degrau-6/fechamento-do-orca.txt)).

**O Orca não perdia nada que ele use.** O app abre a página dele sem `localStorage` (`domStorageEnabled` desligado), e num endereço sorteado a cada abertura. O que ela gravasse não voltaria na abertura seguinte. A página não tinha cookie nenhum. A sessão e o pareamento ficam no banco do app, que não passa pelo motor das páginas.

Para medir o motor dentro dele, o teste gravou um cookie e um valor no IndexedDB por aquela página e os procurou no disco depois de fechar, a 0, 1, 3 e 10 s da gravação:

| | Antes | Com o [ADR 0046](../adr/0046-motor-das-paginas-desliga-depois-de-a-janela-sumir.md) |
|---|---|---|
| Cookie no disco | 0 de 20 | 20 de 20 |
| IndexedDB no disco | 20 de 20 | 20 de 20 |
| Fim de todos os processos, mediana | 0,03 s | 0,12 s |
| Fim de todos os processos, pior | 0,08 s | 1,58 s |

O prazo do fechamento era de 3,8 s nesta medida, e hoje é de 3,3 s.
