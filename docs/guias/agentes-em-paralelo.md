# Como o projeto foi construído com agentes em paralelo

Este guia responde como uma pessoa e vários agentes de programação construíram o Runtime numa máquina só: como o trabalho foi dividido, o que impede um agente de atrapalhar o outro, quem confere, e o que deu errado.

Estado: o método abaixo é o que vale em `main`; parte das regras é conferida por programa e parte depende de revisão.

## O problema

Um agente de programação é um modelo de linguagem que lê e escreve arquivos e roda comandos. Ele trabalha rápido e escreve com a mesma confiança quando acerta e quando erra. Três riscos aparecem quando vários trabalham juntos:

- Um agente declara pronto o que não está.
- Dois agentes mexem no mesmo lugar, ou disputam a mesma máquina.
- Uma decisão que só uma pessoa pode tomar passa sem ela ver.

Aqui havia mais uma condição. A máquina é um notebook de 10 núcleos em uso pelo dono do projeto, que pediu para não a deixar lenta ([plano](../plano.md#2-premissas-e-como-cada-uma-é-cobrada)).

## O trabalho é uma escada de apps

O plano não é uma lista de componentes. É uma sequência de apps, cada um mais difícil que o anterior, chamada **Escada**. Cada app é um **Degrau** ([roadmap](../roadmap/README.md)).

| Degrau | App | O que ele prova |
|---|---|---|
| 0 | Programas Java soltos | A máquina virtual do Android roda no macOS |
| B | App Kotlin mínimo, sem janela | O framework sobe sem o sistema Android |
| 1 | O mesmo app, em janela | Desenho e entrada |
| 2 | App com biblioteca nativa | O carregador e as funções de sistema |
| 3 | Template do React Native | Um framework grande por cima de tudo |
| 4 | App com WebView | O motor de páginas |
| 5 e 6 | Orca Mobile, o App âncora | Um app público real, até parear e usar o terminal |

Isso ajuda agentes de um jeito prático. "Implemente o Binder" não tem fim claro. "O app imprime `onResume`" tem. Cada Degrau se divide em metas, e cada meta tem um resultado e a verificação que o prova.

Todo Degrau tem um prazo e um **Critério de parada**: ao passar do dobro do prazo, o trabalho para e o dono do projeto decide. Nenhum Degrau chegou perto. O porte do ART tinha 12 semanas e fechou no dia seguinte ao do começo ([registro](../roadmap/degrau-0-art-macos.md)). As estimativas serviram para ordenar o trabalho, e erraram o tamanho.

## Quem decide o quê

| Papel | O que faz | O que não faz |
|---|---|---|
| Dono do projeto | Aceita decisões de arquitetura, licenças, gastos e os portões | |
| Coordenador, um agente | Divide o trabalho, roda a conferência final, escreve os documentos de governança | Não aceita licença nem gasto |
| Frente, um agente por assunto | Implementa as metas do assunto dela | Não declara um Degrau concluído nem altera regra |
| Revisor, um agente sem o contexto de quem fez | Tenta derrubar o resultado | Não corrige |

Um **portão** é um ponto em que o trabalho só segue com a decisão do dono do projeto, como aceitar a origem do framework ou escolher o tipo de sandbox ([lista](../roadmap/README.md#portões)). As decisões difíceis de reverter viram um ADR, um documento curto com as opções recusadas e o motivo. A pergunta ao dono do projeto precisa falar do efeito, e não do mecanismo. A da janela de 4 GiB do ART teve de ser refeita, porque ele leu ali um gasto de memória ([ADR 0009](../adr/0009-janela-de-referencias-do-heap-alinhada-a-4-gib.md)).

As regras que nenhum agente pode quebrar estão num arquivo só ([guardrails](../guardrails.md)). Cada uma diz se é conferida por programa ou por revisão. As que são conferidas por programa rodam antes de cada commit.

## Frentes ao mesmo tempo, numa máquina só

Até o Degrau 1, um agente trabalhou por vez. Depois, o trabalho foi dividido em **frentes**: bibliotecas nativas, WebView, produto, React Native, Orca Mobile e rede ([regras das frentes](../roadmap/README.md#frentes-em-paralelo)).

```mermaid
flowchart LR
    A["Frente A: árvore e branch próprios"] --> T["Trava de trabalho pesado"]
    B["Frente B: árvore e branch próprios"] --> T
    T --> V["Verificação completa"]
    V --> I["Trava de integração"]
    I --> M["main, só em linha reta"]
```

O que faz isso funcionar:

- **Uma árvore do git por frente** (`git worktree`), com a saída de build própria. As fontes do Android são clonadas pelo sistema de arquivos, o que quase não ocupa disco a mais ([`preparar-arvore`](../../scripts/preparar-arvore)).
- **Uma trava comum para trabalho pesado.** Compilar e testar com mais de dois núcleos espera a vez. Quem espera vê quem está com a trava ([`trava.sh`](../../scripts/lib/trava.sh)). A verificação solta a trava entre as etapas.
- **Prioridade baixa e limite de núcleos** em todo build e teste. Um programa falha se um script de build não passar por esses limites ([`ambiente.sh`](../../scripts/lib/ambiente.sh)).
- **Números reservados.** Cada frente tem a sua faixa de ADRs e de patches. Dois agentes nunca criam o mesmo `0042`.
- **Integração por um comando só** ([`integrar`](../../scripts/integrar)). Ele faz o rebase, roda a verificação, envia o branch e abre o pull request com o resultado. Se algo falha, nada sai da máquina.
- **Cópia de segurança** do trabalho sem commit, no git, no máximo a cada 30 minutos.

Uma verificação completa por meta ficou cara quando as frentes cresceram. Numa árvore nova, com tudo por compilar, ela levou 88 minutos, uns 30 deles esperando a trava ([relatório](../../evidencias/degrau-6/relatorio-produto.md#árvore-nova-do-zero)). A saída foi empilhar os commits prontos de várias frentes e verificar a pilha uma vez.

## Revisores que tentam derrubar o resultado

A parte que mais rendeu foi pedir a outro agente que provasse que o trabalho estava errado. O revisor recebe o código, e não a conclusão de quem fez. Cada achado vira um teste que falha **antes** da correção.

| O que foi revisto | O que apareceu |
|---|---|
| Janela e entrada | Tecla presa depois de um atalho, diálogo atrás da janela, e um teste que passava com a janela em branco ([correções](../roadmap/degrau-1-app-kotlin-em-janela.md#correções-da-revisão)) |
| Loader e shims | Doze pontos: nove eram defeitos e três não se sustentaram. Os testes escritos para conferi-los acharam mais quatro, um deles grave ([relatório](../../evidencias/degrau-2/revisao-loader-e-shims.md)) |
| WebView | Onze pontos, dos quais dois não se sustentaram ([relatório](../../evidencias/degrau-4/relatorio-webview.md#revisão-independente)) |
| Cofre de chaves | Sete defeitos na primeira versão. No pior, o cofre não abriria no uso real, e os testes não viam ([relatório](../../evidencias/degrau-6/relatorio-produto.md#o-que-deu-errado)) |
| Rede | Um certificado de servidor virava autoridade, e conexões mortas ficavam abertas ([relatório](../../evidencias/degrau-6/relatorio-da-rede.md#revisão-da-rede-2026-12-23)) |

Duas lições saem da tabela. Revisor também erra: parte dos pontos caiu quando alguém escreveu o teste. E o teste escrito para conferir um ponto costuma achar outro defeito ao lado.

A regra que sustenta isso é simples: **quem faz não declara pronto**. O coordenador roda a conferência e mostra a saída ao dono do projeto ([qualidade](../qualidade.md#definição-de-concluído-comum-a-todos-os-degraus)).

## O que deu errado

**O trabalho sem commit sumiu.** O computador reiniciou no meio de uma divisão em commits. A única cópia completa estava em `/tmp`, que o macOS limpa ao ligar. Parte foi recuperada do registro da conversa do agente. Daí veio a regra da cópia de segurança dentro do próprio git ([regra 6](../roadmap/README.md#frentes-em-paralelo)).

**Duas frentes fizeram a mesma coisa.** A do React Native e a do WebView escreveram a rolagem ao mesmo tempo, e uma foi descartada ([relatório](../../evidencias/degrau-4/relatorio-webview.md#decisões-em-adrs-propostos)). Duas também corrigiram o mesmo [defeito de sinal](../../patches/art/0055-sinal-ignorado-no-fim-da-vm.patch), com patches que não se aplicavam juntos.

**Uma decisão entrou por baixo de quem trabalhava.** O sandbox chegou a `main` enquanto a frente do WebView avançava, e o WebView deixou de abrir dentro dele. Integrar mais vezes mostra isso cedo.

**Os testes incomodaram quem usa a máquina.** Um diagnóstico pode ter mostrado um pedido de senha na tela por uns dois segundos. Um servidor de teste deixou um relatório de falha na pasta do usuário. Hoje os testes usam chaveiro, área de transferência e pastas próprias ([testar um runtime](testar-um-runtime.md)).

**Um teste falou com a internet.** O App âncora procura versão nova ao abrir, e a regra era nenhum teste sair da máquina ([relatório](../../evidencias/degrau-5/relatorio-orca.md#regras-quebradas)). A correção não foi pedir cuidado: os testes passaram a rodar sem rede de fora por construção ([rede e certificados](rede-e-certificados.md)).

**O computador dormiu no meio da verificação**, e ninguém sabia se as falhas eram reais. A verificação passou a medir o sono ([relatório](../../evidencias/degrau-6/relatorio-produto.md#o-que-deu-errado)).

**Uma conclusão veio de uma rodada só**, em mais de um estudo. O caso do JIT está em [desempenho](desempenho.md#os-erros-de-medição-que-cometemos), e o do Windows, em [Windows e Linux](windows-e-linux.md#armadilhas).

## O que copiar deste método

1. Defina cada meta pela verificação que a prova.
2. Ponha a regra num programa sempre que der. A de nenhum teste sair da máquina só valeu de fato quando virou código.
3. Dê a cada agente uma árvore própria e uma trava comum para o que pesa.
4. Peça a outro agente que derrube o resultado, e exija um teste que falhe antes da correção.
5. Guarde a saída bruta. Várias conclusões foram corrigidas relendo a saída.
6. Peça que o relato diga o que não foi verificado. Todos os relatórios das frentes têm essa seção.
7. Deixe com uma pessoa o que é licença, dinheiro, publicação e aceite.

## Armadilhas

| Sintoma | Causa | Solução |
|---|---|---|
| Uma verificação lançada em segundo plano nunca termina | Com `&`, o script nasce com um sinal ignorado, e a VM esperava por ele | [Patch `art/0055`](../../patches/art/0055-sinal-ignorado-no-fim-da-vm.patch) |
| O gancho de commit falha numa árvore secundária | O git passa `GIT_DIR` ao gancho, e os comandos em outras pastas o obedecem | Tirar as variáveis `GIT_*` ([`guardrails.py`](../../scripts/guardrails.py)) |
| O mesmo app dá 16 ou 61 quadros por segundo | O teste rodava com prioridade baixa e com outro app aberto ao lado | Medir na prioridade normal ([relatório](../../evidencias/degrau-5/relatorio-orca.md#para-o-degrau-6)) |
| Um teste passa sozinho e falha com os outros | Dois testes abriam janela ao mesmo tempo, e um tirava o foco do outro | Fila única para a tela ([`rodar_testes.py`](../../scripts/rodar_testes.py)) |
| Trocar a pasta do build derruba os apps instalados | Os apps abriam o Runtime da pasta do build | Runtime instalado à parte ([ADR 0047](../adr/0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md)) |

## Números medidos

| O que | Valor | Onde |
|---|---|---|
| Degraus 0, B, 1 e 2: do começo à conclusão | 1, menos de 1, 3 e 1 dia, contra prazos de 12, 4, 3 e 4 semanas | [Roadmap](../roadmap/README.md), 2026-12-18 a 23 |
| Preparar uma árvore nova | 178 s | [Relatório](../../evidencias/degrau-6/relatorio-produto.md#árvore-nova-do-zero) |
| Verificação completa, com o build pronto | 5 min, com 259 testes de scripts | Idem |
| Verificação completa, tudo por compilar | 88 min, uns 30 esperando a trava | Idem |

Os dias são de calendário, com um ou mais agentes trabalhando.

## Sem resposta ainda

- **O custo em tokens e dinheiro** não está medido nos documentos do projeto.
- **Quanto a divisão em frentes acelerou.** Não houve comparação com o mesmo trabalho feito em sequência.
- **Se o código se sustenta sem os agentes que o escreveram.** Os ADRs, os relatórios e estes guias existem para isso, e ninguém de fora os testou ainda.
- **Colaboração externa.** O método supõe uma máquina só e git local. Um projeto aberto precisaria de outra forma de verificar.

## Onde ler mais

- [Roadmap](../roadmap/README.md), a Escada, os portões e as regras das frentes.
- [Guardrails](../guardrails.md) e [qualidade](../qualidade.md).
- [Testar um runtime](testar-um-runtime.md).
- Relatórios das frentes: [loader](../../evidencias/degrau-2/relatorio-loader.md), [shims](../../evidencias/degrau-2/relatorio-shims.md), [WebView](../../evidencias/degrau-4/relatorio-webview.md), [Orca Mobile](../../evidencias/degrau-5/relatorio-orca.md), [rede](../../evidencias/degrau-6/relatorio-da-rede.md) e [produto](../../evidencias/degrau-6/relatorio-produto.md).
