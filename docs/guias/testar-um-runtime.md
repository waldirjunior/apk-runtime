# Testar um runtime

Este guia responde como se testa um programa que roda apps de outros: como saber que a máquina virtual, as traduções e a janela fazem o que o Android faria, numa máquina de trabalho, sem roubar o teclado de quem a usa.

Estado: em `main`, um comando único roda formatação, testes unitários, testes do próprio ART, testes com janela real e a integração dos Degraus concluídos, num MacBook.

## O problema

O Runtime executa um APK (o pacote de um app Android) como processo do macOS, com o ART (a máquina virtual do Android) e o framework reais. Não há um Android ao lado para comparar. Um erro de tradução costuma não derrubar nada: ele devolve um número errado, uma matriz com lixo ou um quadro com as cores trocadas. Um Quadro é uma imagem inteira de uma janela do app.

Os testes também disputam a máquina: abrem janela, usam o chaveiro e rodam ao lado de outras tarefas. Uma falha pode ser do Runtime, do teste ou de uma máquina lenta.

## A Verificação local é um comando

A integração contínua do projeto roda em Linux e não compila nem roda o Runtime. Quem confere isso é o script [`verificar`](../../verificar), num Mac, e sai na primeira falha ([regras](../qualidade.md)). Este guia chama esse comando de Verificação local.

```mermaid
flowchart LR
  A["Formatação e lint"] --> B["Testes unitários: cargo, ctest, Gradle, scripts"]
  B --> C["Guardrails e busca de segredos"]
  C --> D["Integração dos Degraus concluídos"]
  D --> E["Disco e processos que sobraram"]
```

Um Degrau é um app de uma sequência de dificuldade crescente. A integração dele instala o app e o usa de ponta a ponta, em geral três vezes seguidas, e só entra na Verificação local quando o Degrau está marcado como concluído. Guardrails são regras do projeto conferidas por script, como "nenhum APK versionado". Eles também têm testes: [`violacoes.sh`](../../tests/preparacao/violacoes.sh) cria cópias com uma violação de propósito e exige que a verificação recuse.

A última etapa procura processos que ficaram vivos depois de tudo. Um runtime cria filhos, e um teste que passa e deixa um filho rodando está errado. O prazo de um teste mata o grupo de processos inteiro. No começo o prazo matava só o script que chamava a VM, e um programa travado deixava a VM viva ([Degrau 0, D0.6](../roadmap/degrau-0-art-macos.md#d06)).

A parte lenta toma uma trava, para haver um trabalho pesado por vez na máquina ([agentes em paralelo](agentes-em-paralelo.md)).

## Os testes do próprio ART rodam fora do build do AOSP

O AOSP (o código aberto do Android) traz milhares de testes, mas o sistema de build dele não funciona no macOS. O projeto escolheu uma lista fechada de 28 gtests (testes em C++) e 92 run-tests (programas Java com saída esperada), com os critérios de exclusão escritos ([lista](../../tests/degrau-0-art-macos/subconjunto-d0.7.txt), [critérios](../pesquisa/inventario-art-darwin.md#subconjunto-de-testes-do-art-para-d07)).

O executor [`subconjunto_art.py`](../../scripts/subconjunto_art.py) repete o que os scripts do AOSP fazem no caso padrão: compila com `javac` e `d8` (o conversor para DEX, o bytecode do Android), roda a classe `Main` e compara a saída padrão e a de erro. Para os gtests, ele monta uma árvore de pastas que imita a do AOSP.

Duas lições saíram daí:

- **A saída de erro faz parte do teste.** Todos os run-tests falhavam com a saída padrão certa, por duas linhas na de erro: o ICU (a biblioteca de Unicode) era inicializado duas vezes e não havia base de fusos horários ([D0.7](../roadmap/degrau-0-art-macos.md#d07)). As duas eram defeitos do porte.
- **Afirmação adaptada precisa manter a intenção.** Quatro casos de um gtest exigem endereço abaixo de 4 GiB, que o macOS não permite. Eles passaram a exigir "dentro da janela de referências", só no macOS, sem desligar nenhum caso ([patch 0027](../../patches/art/0027-mem-map-test-na-janela.patch)). Ver [o ART no macOS](art-no-macos.md).

A lista tem um limite conhecido. Ela não exercitava matriz grande reaproveitada depois de coleta, e o defeito que daí saiu ficou invisível desde o começo do porte. Também não tinha chamada nativa com muitos argumentos ([patches 0086](../../patches/art/0086-objeto-grande-liberado-zerado-no-macos.patch) e [0031](../../patches/art/0031-argumentos-de-pilha-na-abi-da-apple.patch)).

## As traduções são testadas por tabela

As bibliotecas nativas de um app foram compiladas para o bionic, a biblioteca C do Android. No Runtime, os shims (funções próprias com o mesmo nome e comportamento) respondem por ela. A regra é um caso por tipo, constante ou função traduzida, incluindo limites como ponteiro nulo e buffer menor que o necessário ([regras](../qualidade.md#regras-de-teste)).

São duas camadas de teste:

- **A tabela contra a origem.** [`teste_tabela_de_constantes.py`](../../scripts/teste_tabela_de_constantes.py) confere cada número do Android da tabela de constantes contra o código Java do Android e os cabeçalhos do NDK (o kit de compilação nativa). Um teste que só compara a tabela com ela mesma não acha um valor digitado errado.
- **Uma biblioteca de verdade.** A [biblioteca de conformidade](../../tests/degrau-2-biblioteca-nativa/conformidade/casos.h) é C compilado com o NDK, como o de um app. Ela chama cada função que o App âncora (o Orca Mobile) importa e compara com o que o Android devolve. O [executor](../../crates/shims/tests/conformidade.rs) também exige prova de que cada função listada foi mesmo chamada.

Para os defeitos do porte, o hábito é ver o teste falhar sem a correção, tirando e repondo o patch ([D0.3](../roadmap/degrau-0-art-macos.md#d03)).

## A janela de teste não aparece nem toma o foco

A camada de hospedeiro (a única parte que fala com o macOS) tem três modos: janela do usuário, janela de teste e sem janela ([`hospedeiro.rs`](../../crates/host/src/hospedeiro.rs)). Sem janela, os Quadros vão para memória comum, o que basta para muita coisa. A janela de teste existe para exercitar o caminho real do AppKit, a biblioteca de interface do macOS. Ela se comporta assim ([`macos.rs`](../../crates/host/src/hospedeiro/macos.rs)):

- o processo entra como acessório, e a janela é posta atrás das outras;
- a janela é transparente, não recebe o mouse do usuário e tem "Teste do APK Runtime" no título, porque ela já apareceu na mesa de quem usava o Mac, e uma medida parou no meio com o app fechado em ordem;
- a área de transferência é uma própria do processo, para não tocar na do usuário;
- a aparência é fixada em clara, para a imagem não depender do tema do Mac;
- quem avisa que a janela foi coberta é o teste, e não o sistema.

Os testes perguntam ao macOS qual app está na frente e falham se for um processo deles ([`teste_janela.py`](../../scripts/teste_janela.py)). Os que abrem janela nativa rodam um de cada vez. Um deles escapou dessa fila por rodar por módulo, e um tirava o foco do outro. O executor passou a ler o código dos testes e a falhar se isso acontecer de novo ([`rodar_testes.py`](../../scripts/rodar_testes.py)).

### Entrada sintética

Entrada sintética é o clique, a tecla ou a mudança de janela que o próprio processo do app faz no teste. O teste cria o evento e o entrega direto à vista da janela. Não pede permissão de acessibilidade e não mexe no mouse do usuário. Até a tecla morta foi testada assim: um evento criado e nunca enviado ao sistema passa pela composição do macOS, e `´` seguido de `a` dá `á` ([Degrau 1](../roadmap/degrau-1-app-kotlin-em-janela.md)).

O preço é uma parte sem teste automático. Uma janela sem foco guarda o primeiro clique para se ativar, então o evento vai direto à vista. O caminho entre o servidor de janelas e a vista só é exercitado num roteiro manual ([Degrau 4](../roadmap/degrau-4-conferencia-manual.md)). Os detalhes da janela estão em [janela e quadros](janela-e-quadros.md).

Numa página, o alvo pode se mover entre a leitura da posição e o toque. O teste só aceita uma posição que se repetiu com um quadro desenhado no meio, e depois confere em que elemento o clique caiu ([`AppPorComandos.kt`](../../services/src/testeNoRuntime/kotlin/apkruntime/servicos/AppPorComandos.kt)). Antes disso, um toque na linha errada aparecia como "o terminal não respondeu" ([prova](../../evidencias/degrau-6/toque-na-lista-que-se-move.txt)).

A escala da tela também é sintética. Os testes de WebView só rodavam num monitor de escala 1, e numa tela Retina o app via a página rolada em dobro. Agora rodam nas escalas 1 e 2, qualquer que seja o monitor ([Degrau 4](../roadmap/degrau-4-webview.md)).

## Servidor de teste isolado

Um teste de rede não deve depender da internet nem mudar a confiança do Mac. [`servidor_de_teste.py`](../../scripts/servidor_de_teste.py) gera na hora as autoridades certificadoras e os certificados (um certo, um vencido, um com outro nome e outros) e sobe um servidor local. O Runtime recebe essa pasta no lugar da confiança do sistema, e nada vai para o chaveiro ([rede e certificados](rede-e-certificados.md)).

O teste de ponta a ponta precisa de um programa real do outro lado: o Orca, com que o app público Orca Mobile se pareia. Quem desenvolve usa o Orca no mesmo Mac. Por isso o teste clona o servidor instalado para uma pasta temporária, com `HOME` e dados próprios, sob um perfil de sandbox que nega os arquivos do usuário, o que ele instalou em `/opt` e `/usr/local`, o chaveiro, os outros processos e qualquer porta que não seja a dele ([`servidor.py`](../../tests/degrau-6-primeira-entrega/orca/servidor.py), [perfil](../../tests/degrau-6-primeira-entrega/orca/isolamento.sb)). Sem o Orca instalado, o teste é pulado com aviso. Ele pertence a um Degrau ainda não concluído, e por isso a Verificação local não o roda.

Com o chaveiro, o mesmo cuidado. O chaveiro de teste trancava em 5 minutos ou quando o Mac dormia, e o comando seguinte abriria um diálogo na tela. Agora ele nasce sem tranca, e um chaveiro trancado faz o teste falhar antes do comando ([`chaveiro_de_teste.py`](../../scripts/chaveiro_de_teste.py)).

## Compare a tela com tolerância declarada

O teste fotografa a janela a partir das camadas dela, sem permissão de gravação de tela, e compara com uma imagem versionada. A tolerância fica escrita no teste, e trocar a imagem de referência exige justificativa.

| O que é comparado | Diferença por canal que conta como igual | Pixels que podem passar disso |
|---|---|---|
| Views desenhadas na CPU ([teste](../../services/src/testeNoRuntime/kotlin/apkruntime/servicos/TestesDaJanelaNativa.kt)) | 2 níveis de 255 | 0,1% |
| Página desenhada pelo Chromium na GPU ([teste](../../scripts/teste_cef.py)) | 3 níveis de 255 | 0,1% |

Na CPU o desenho sai igual byte a byte, e a folga só cobre uma mudança no caminho de rasterização.

A imagem também depende do instante. O `rn-template`, o app React Native de teste, deixa um quadrado no ângulo em que a animação parou. Com a máquina carregada o clique atrasava, o ângulo mudava e a foto divergia. A correção foi fotografar antes da animação, e não aumentar a tolerância.

## Espere um marcador, nunca um tempo

O teste de integração afirma sobre linhas de log que o app emite. O executor comum lê a saída linha a linha e casa cada uma com uma expressão, na ordem ([`app_em_teste.py`](../../scripts/app_em_teste.py)). Esperar "dois segundos" falha na máquina lenta e desperdiça tempo na rápida.

O marcador tem de significar o que o teste pensa. Alguns casos reais:

- O Chromium descarta cliques e teclas até a primeira pintura do documento. O roteiro clicava no fim da carga, e com a máquina ocupada o clique se perdia. Os testes passaram a esperar a página informar a pintura.
- O marcador de "primeiro quadro" do React Native saía com a tela ainda vazia. O teste passou a esperar o quadro com o título e a compará-lo ([Degrau 3](../roadmap/degrau-3-react-native.md)).
- Um teste pedia o fim do app antes de a thread que ele queria travada parar. Agora espera ela parar.

## Uma falha em cada cinco rodadas é um defeito

A regra do projeto: um teste intermitente é defeito do Runtime até prova em contrário, e não se repete até passar ([regras](../qualidade.md#regras-de-teste)). Os casos abaixo mostram por quê: vários eram do produto.

| Frequência vista | O que era | Como foi achado |
|---|---|---|
| 5 em 72 pareamentos | Matriz Java nova com lixo de outra | Repetindo o pareamento; depois um teste direto, com 199 a 240 matrizes sujas em cada 240 ([relatório](../../evidencias/degrau-6/relatorio-do-pareamento.md#o-que-se-achou)) |
| 1 em 4 | A queda de rede não fechava a escrita de uma conexão meio fechada | O teste das conexões em [`teste_rede.py`](../../scripts/teste_rede.py) |
| 5 em 70 aberturas | O Chromium trocava o alocador de memória com a VM rodando | Abrindo o app dezenas de vezes ([relatório](../../evidencias/degrau-4/relatorio-webview.md#defeitos-achados-por-repetição)) |
| 6 em 100 | A página nascia antes de a janela existir | idem |
| 3 em 150 | A página de teste media zero colunas | idem; este era do app de teste |
| 1 em 34 | Uma página de erro atrasada avisava que terminou | Um teste novo o reproduz em 5 de 6 sem a correção e em nenhuma de 6 com ela ([relatório](../../evidencias/degrau-4/relatorio-webview.md)) |
| 2 em 210 | Um teste supunha um número de descritor que outra thread podia liberar | Repetindo a suíte; defeito do teste |

O método que se repete:

1. Repetir até ter uma frequência. Sem ela, não dá para saber se a correção fez algo.
2. Reduzir a um teste que falhe quase sempre. O caso de 1 em 34 virou um de 5 em 6, e o das matrizes virou um que falha sempre.
3. Calcular o que as rodadas verdes provam. Depois do conserto das matrizes, 21 pareamentos sem falha não bastariam sozinhos: a prova foi o teste direto.
4. Quando não se acha a causa, registrar. Uma abertura de terminal voltou para a lista uma vez, e não se repetiu em 281 tentativas. O relatório lista as hipóteses descartadas e o registro que o teste passou a guardar para a próxima vez ([relatório](../../evidencias/degrau-6/relatorio-do-pareamento.md#o-terminal-que-voltou-à-lista)).

Outra armadilha é o resultado de uma rodada só. No protótipo do JIT (o compilador em tempo de execução), os 90 run-tests passaram numa rodada e um falhou em cada uma das quatro seguintes. A primeira versão do estudo dizia que passavam, com base na única boa ([registro](../../evidencias/desempenho/testes-do-art.txt)).

## O Mac dorme no meio do teste

Um notebook fecha a tampa. O processo congela, os prazos vencem e a rodada fica vermelha sem defeito. A Verificação local segura o repouso por inatividade com `caffeinate`, o que não vale para a tampa fechada.

Para saber se houve sono, [`suspensao.py`](../../scripts/suspensao.py) subtrai dois relógios do macOS: o que conta o tempo suspenso e o que não conta. Se um teste falhou depois de atravessar um sono, [`repetir_apos_suspensao.py`](../../scripts/repetir_apos_suspensao.py) o roda uma única vez mais, e as duas execuções ficam no log. A falha sem sono continua vermelha. No `cargo` a unidade repetida é o executável de testes, e no Gradle é o comando inteiro, o que é mais fraco.

## Medir e investigar sem depurador

Sem o modo de desenvolvedor do macOS, o `lldb` não abre o processo. O projeto usa o que funciona sem ele:

- **Pilha nativa impressa pelo próprio ART** na queda ([patch 0024](../../patches/art/0024-pilha-nativa-no-macos.patch)).
- **`sample`**, ferramenta que amostra as pilhas de um processo vivo. Ela mostrou que a VM "travada" no primeiro boot varria memória sem chance de achar lugar ([D0.5](../roadmap/degrau-0-art-macos.md#d05)).
- **Relatórios de queda do macOS**, úteis também para descartar hipóteses: nenhum relatório no horário significa que o processo não caiu.
- **`proc_pid_rusage`** para o tempo de CPU, porque o `ps` arredonda a 10 ms, o que já dava 0,2% num app parado ([`teste_janela.py`](../../scripts/teste_janela.py)).
- **Instruções executadas** no lugar de porcentagem de CPU, que muda com a frequência do núcleo. Ver [desempenho](desempenho.md).

Medição não é teste. O limite de quadros do teste de animação caiu de 40 para 10 em 2 segundos, porque ele só prova que a animação anda e para.

## Armadilhas

| Sintoma | Causa | Solução |
|---|---|---|
| Programa travado deixa a VM viva depois do prazo | O prazo matava só o processo pai | Grupo de processos próprio, morto inteiro ([D0.6](../roadmap/degrau-0-art-macos.md#d06)) |
| Diálogo do chaveiro no meio da rodada | Chaveiro de teste trancou sozinho | [`chaveiro_de_teste.py`](../../scripts/chaveiro_de_teste.py) |
| Erro só em tela Retina | Testes só em escala 1 | Rodar nas duas escalas |
| Teste de patch dá o resultado antigo | A cópia preserva datas e nada é recompilado | Refazer o build quando a árvore é refeita ([D0.3](../roadmap/degrau-0-art-macos.md#d03)) |
| Falha atribuída ao sono quando o Mac dormiu depois dela | O executor lia a linha depois do sono simulado | O sono espera a linha ser lida ([`teste_suspensao.py`](../../scripts/teste_suspensao.py)) |

## Números medidos

| O que | Valor | Onde foi medido |
|---|---|---|
| Testes de scripts na Verificação local (2026-12-24) | 362 testes em 256 s, 2,0 núcleos em média | [MacBook, macOS arm64](../../evidencias/degrau-6/pilha-7-verificacao-local.log) |
| Subconjunto do ART, frio e quente (2026-12-19) | 87 s e 53 s | [MacBook de 10 núcleos](../medicoes/degrau-0.md) |
| Verificação local incremental, só o tempo de parede (2026-12-19) | de 3 min 43 s a 4 min 38 s | [MacBook](../medicoes/degrau-b.md) |
| ART recompilado do zero dentro da Verificação local (2026-12-19) | 11 a 13 min | [MacBook](../medicoes/degrau-b.md) |

Os dois últimos números são anteriores a boa parte dos testes de hoje.

## Sem resposta ainda

- Não há comparação automática com um Android real. O esperado vem da especificação, dos testes do AOSP, dos cabeçalhos e da leitura do framework.
- Dos testes do AOSP, só o subconjunto do ART roda. A tabela de [`qualidade.md`](../qualidade.md) cita testes do `libcore`, e não há executor para eles.
- A repetição por suspensão foi testada com sono simulado. O [relatório](../../evidencias/degrau-6/relatorio-produto.md) registra que faltava um sono real.
- O clique, o teclado e o trackpad que vêm do sistema, a troca de monitor com a janela aberta e a área de transferência real dependem de conferência manual.
- A cobertura de código não é medida.

## Onde ler mais

- [Qualidade](../qualidade.md), os níveis de teste e a definição de concluído.
- [`scripts/testar`](../../scripts/testar), o que a etapa de testes roda.
- [Degrau 1](../roadmap/degrau-1-app-kotlin-em-janela.md), janela e entrada sintética.
- [Relatório do WebView](../../evidencias/degrau-4/relatorio-webview.md), a caça por repetição.
- [Armadilhas](armadilhas.md), os defeitos do projeto inteiro.
