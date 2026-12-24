# Medições do Degrau B

No MacBook do projeto (Apple M4, 10 núcleos, macOS 26), com os limites de uso da máquina (6 núcleos, nice 10, QoS utility). Sem meta neste Degrau; o orçamento de desempenho de [`plano.md`](../plano.md) vale a partir do Degrau 3.

## 2026-12-19, meta B.1

Medido por `tests/degrau-b-framework-sem-janela/medir-b1.sh` ([`evidencias/degrau-b/b1-medicoes.txt`](../../evidencias/degrau-b/b1-medicoes.txt)), sobre o commit `b8a8213` com as mudanças da B.1. ART só em interpretador, sem imagem de boot.

**Conversão do framework** (`scripts/compilar-framework`, com o boot classpath já compilado): 68 s de parede, 276 s de CPU, média de 4,06 núcleos, p95 das amostras de CPU em 604% e pico de 631%. Sem mudança no `android-all`, no boot classpath ou nas ferramentas, não roda.

**Disco.** `framework.jar`: 98 MB, dos quais 84 MB são os 11 DEX sem compressão e o resto são 4.313 recursos Java. `saida/art/framework/` inteira: 191 MB, com o jar de classes que vai para o `d8` (100 MB). O boot classpath do libcore em DEX soma 5,3 MB (jars comprimidos pelo `d8`).

**Início da VM**, `dalvikvm` chamado direto com `/usr/bin/time -l`, `-Xmx64m`, cinco execuções de cada caso. Memória residente é o pico do processo; pegada é a do `time` ("peak memory footprint"), que não conta páginas limpas mapeadas de arquivo.

| Caso | Parede | Memória residente | Pegada |
|---|---|---|---|
| Programa da D0.5, sem o framework | 0,13 a 0,21 s | 72,2 MB | 69,2 MB |
| Programa da D0.5, com o framework | 0,25 a 0,27 s | 144,6 MB | 69,2 MB |
| Programa da D0.5, com uma cópia comprimida do `framework.jar` | 0,46 a 0,47 s | 144,5 MB | 130,5 MB |
| Programa da B.1 (resolve `ActivityThread`), com o framework | 0,27 s | 145,5 MB | 69,3 MB |

Na D0.5 o mesmo programa levou de 0,10 a 0,16 s, com 72 MB de memória residente e 69 MB de pegada. O framework acrescenta cerca de 0,12 s ao início e 72 MB de memória residente em páginas limpas do DEX mapeado, sem mudar a pegada. Com o jar comprimido, o ART extrai os DEX para memória anônima: 0,2 s e 61 MB de pegada a mais que sem compressão.

O programa que carrega as 54.863 classes do framework sem inicializar (teste da B.1) leva de 1,0 a 1,5 s e chega a 228 MB de memória residente com `-Xmx64m`.

## 2026-12-19, meta B.2 (núcleo sem gráficos)

Medido à mão neste MacBook, com os limites de uso da máquina.

- **Build.** `scripts/compilar-art` do zero, com a árvore refeita (o `frameworks/base` do r1, o `frameworks/native` e o `system/incremental_delivery` entraram nela), levou 7 min 3 s de parede e 25 min 30 s de CPU (média de 3,6 núcleos), contra 408 s da D0.7 sem a preparação da árvore. Produtos novos: `libandroid_runtime.dylib` (1,1 MB), `libutils.dylib` (137 KB) e a `libhost.dylib` com o `Parcel` e a fila (442 KB). O build nativo inteiro ocupa 1,1 GB e a árvore preparada 1,6 GB pelo `du` (clones APFS); `fontes/` ficou em 2,2 GB.
- **O programa da B.2** (`b2.NativosDoFramework`, por `scripts/executar-art --framework`, `/usr/bin/time -l`, `-Xmx64m`, três execuções): 0,46 a 1,11 s de parede (a primeira com o disco frio) e 147 MB de memória residente, contra 145,5 MB do programa da B.1.

## 2026-12-19, memória residente e o `-Xmx` (patch `art/0030`)

Programa de uma linha da D0.5 (que só imprime e sai), `dalvikvm` chamado direto, `/usr/bin/time -l`, sem o framework.

| `-Xmx` | Antes: residente | Antes: pegada | Depois: residente | Depois: pegada |
|---|---|---|---|---|
| 64m | 72 MB | 69 MB | 34 MB | 20 MB |
| 512m | 542 MB | 539 MB | 34 MB | 20 MB |
| 1g | 1,08 GB | | 34 MB | |

Antes do patch, o construtor do RosAlloc zerava com `memset` a capacidade inteira do espaço principal (detalhe no arquivo do Degrau B).

O programa da B.2 (`b2.NativosDoFramework`, `scripts/executar-art --framework`, `-Xmx64m`, três execuções), com o patch: 0,42 a 0,70 s de parede e 130 MB de memória residente, contra 147 MB antes.

Verificação local deste commit (`./verificar --indice`, que refez o ART do zero com o patch): 12 min 20 s de parede, 40 min 53 s de CPU de usuário; 162 testes de scripts em 135 s, incluindo o subconjunto do ART.

## 2026-12-19, B.5 até a pilha gráfica

- **O teste da B.5** (`apkruntime.servicos.TestesDoProcessoDoApp`, por `scripts/executar-art --framework`, `/usr/bin/time -l`, `-Xmx128m`, três execuções, com o patch `art/0030`): do início da VM ao ponto de parada em `handleBindApplication`, 0,54 a 0,58 s de parede e 151 MB de memória residente.

## 2026-12-19, base da pilha gráfica

- **Build nativo do zero** (`cmake --build` do `saida/art/build` depois da árvore refeita, `/usr/bin/time -l`, 6 núcleos por `limitado`): 523 s de parede, 2.185 s de CPU de usuário (média de 4,2 núcleos), 1 GB de memória residente no pico. Sem a pilha gráfica, na B.2: 423 s.
- **Só a pilha gráfica e as dependências dela no build** (alvos limpos com `ninja -t clean`, que limpa também o libbase, o ICU, o libziparchive e o libandroidfw que eles pedem): 234 s de parede, 918 s de CPU (3,9 núcleos), 1 GB no pico.
- **Disco:** objetos e bibliotecas estáticas da pilha gráfica, 687 MB (`libskia.a` 123 MB, `libhwui.a` 81 MB, `libharfbuzz_ng.a` 57 MB); o build nativo inteiro, 1,8 GB; os projetos novos em `fontes/`, 90 MB.

## 2026-12-19, B.7 (fachada de sistema de arquivos)

- **`scripts/compilar-art --medir` do zero**, com a árvore refeita pelo patch `libcore/0011`: 41 s para preparar os fontes, 37 s para configurar, 567 s para compilar; 10 min 47 s de parede no total, 40 min de CPU de usuário. A árvore preparada ocupa 1,7 GB e o build 1,8 GB (`du`, clones do APFS contados inteiros).
- **O teste da B.7** (`scripts/teste_fachada.py`): 0,67 s.

## 2026-12-19, libc de fachada (ADR 0012)

Mediana, mínimo e máximo de cinco execuções por `scripts/executar-art` (`limitado`), com tudo já em cache, antes (commit `b66a9f7`) e depois:

| Caso | Antes | Depois |
|---|---|---|
| Início da VM (programa da D0.5, `-Xmx64m`) | 0,205 s (0,189 a 0,340) | 0,228 s (0,225 a 0,304) |
| Início com o framework (programa da B.1) | 0,374 s (0,372 a 0,508) | 0,422 s (0,413 a 0,434) |
| Conjunto DEX (`scripts/teste_conjunto_dex_art.py`, uma execução) | 3,81 s | 4,20 s |
| Teste da B.5 (`scripts/teste_processo_do_app.py`, uma execução) | 0,66 s | 0,70 s |

Onde está o custo: o script do lançador sozinho (carregar o ambiente, montar a tabela, criar as pastas temporárias) foi de 0,08 s para 0,10 a 0,11 s, pelas subshells que montam a tabela; o processo da VM sozinho, com a mesma prioridade, leva 0,13 s (D0.5) e 0,26 a 0,29 s (B.1), o mesmo de antes descontado o lançador; a fachada faz menos de 50 traduções no início da VM (contadas com uma `libhost` instrumentada, fora do projeto). A primeira execução depois de um build leva mais (0,38 s na D0.5, 2,2 s no teste da B.5), pelo cache de disco frio.

## 2026-12-19, pacote do Runtime (ADR 0012, `scripts/empacotar`)

Mediana, mínimo e máximo de cinco execuções (depois de uma de aquecimento), com tudo já em cache:

| Caso | Libc de fachada, `scripts/lib/fachada.sh` | Pacote, por `scripts/executar-art` | Pacote, pelo `executar` dele, sem `limitado` |
|---|---|---|---|
| Início da VM (programa da D0.5, `-Xmx64m`) | 0,228 s | 0,245 s (0,240 a 0,253) | 0,160 s (0,159 a 0,164) |
| Início com o framework (programa da B.1) | 0,422 s | 0,437 s (0,433 a 0,445) | |
| Conjunto DEX (`scripts/teste_conjunto_dex_art.py`, uma execução) | 4,20 s | 4,26 s | |
| Teste da B.5 (`scripts/teste_processo_do_app.py`, uma execução) | 0,70 s | 0,62 s | |

O `dalvikvm` do pacote sozinho, com o ambiente e a tabela já prontos, leva 0,10 s no programa da D0.5. O resto é criação de processo nos scripts: o lançador do pacote cria a pasta temporária (`mktemp`, `mkdir`, `rm` no fim) e passa por `env -i`; o `scripts/executar-art` carrega `scripts/lib/ambiente.sh`, passa por `nice` e `taskpolicy` (`limitado`, cerca de 40 ms) e inicia um segundo bash, o do lançador. O lançador do pacote monta a tabela e o boot classpath sem subshell.

Tamanho do pacote: 185 MB (`du`): o framework, 129 MB (`framework.jar`, 98 MB, com o DEX sem compressão, como o d8 o deixa; `framework-res.apk`, 37 MB); os dados do ICU, 28 MB; as bibliotecas de `system/lib64`, 22 MB, sem o mapa de depuração; os jars do libcore, do i18n e do conscrypt, 5 MB; os dados de fuso horário, 0,7 MB.

## 2026-12-19, pilha gráfica ligada e B.5 até `Application.onCreate`

Medido por `tests/degrau-b-framework-sem-janela/medir-b5.sh`, pelo lançador do pacote do Runtime, com a prioridade de `limitado` e `/usr/bin/time -l` (parede e pico de memória residente do processo da VM), cinco execuções de cada caso, mediana: antes, no commit `b6ecc53` (a B.5 parando no nativo do `Canvas`, sem a pilha gráfica; [`evidencias/degrau-b/b5-medicoes-antes.txt`](../../evidencias/degrau-b/b5-medicoes-antes.txt)), e depois, no commit `43e873d` ([`evidencias/degrau-b/b5-medicoes-depois.txt`](../../evidencias/degrau-b/b5-medicoes-depois.txt)).

| Caso | Antes | Depois |
|---|---|---|
| Início da VM (programa da D0.5, `-Xmx64m`) | 0,21 s; 32,6 MB | 0,22 s; 32,7 MB |
| Início com o framework (programa da B.1, `-Xmx64m`) | 0,37 s; 123,0 MB | 0,38 s; 122,9 MB |
| Processo do app, da linha de comando ao fim do teste da B.5 (`-Xmx128m`) | 0,59 s; 144,9 MB, parando no `Canvas` | 0,66 s; 153,4 MB, até `Application.onCreate` e o `finishAttachApplication` |

O tempo novo que importa, da linha de comando até o marcador de `Application.onCreate` do `hello-kotlin`, é o do último caso: 0,66 s de parede (0,63 a 0,79 s), com 153,4 MB de memória residente no pico; o processo sai logo depois do bind, e o tempo inclui os contratos dos serviços que o teste confere antes.

**O custo da pilha gráfica no início**, à parte (programa `tests/degrau-b-framework-sem-janela/b5/CustoDoInicio.java`, `-Xmx128m`): carregar o `libandroid_runtime` com o `libhwui` e registrar os nativos de `android.graphics` leva 10 ms (9,7 a 10,2) e deixa o processo em 125,6 MB, 2,7 MB acima do início com o framework; montar o mapa de fontes do sistema (`Typeface.setSystemFontMap` sem mapa serializado, o que `handleBindApplication` faz) leva mais 69 ms (68 a 72) e 5,2 MB (130,8 MB). Os dois ficam abaixo dos limites de atenção desta rodada (100 ms, 30 MB). Onde estão os 69 ms (leitura de código): o inicializador estático do `Typeface` lê o `fonts.xml` legado e pré-carrega a Roboto (`nativeWarmUpCache`, que mapeia o arquivo de 2,3 MB), e o `loadPreinstalledSystemFontMap` lê o `font_fallback.xml` e monta os `Font` e `FontFamily` nativos da Roboto variável (o minikin lê as tabelas da fonte e o HarfBuzz monta a face) e os 13 `Typeface` do mapa, tudo no interpretador. No Android, um app não paga isso: o zygote pré-carrega a Roboto uma vez, e o `system_server` monta o mapa uma vez e o entrega a todo app numa memória compartilhada, que o app só mapeia. No Runtime, com um app por processo e sem zygote, o equivalente seria uma imagem de boot ou um estado salvo do processo depois do pré-carregamento, que o plano põe antes do Degrau 5 se a abertura a frio passar de 3 s.

**Pacote do Runtime:** de 185 MB (189.208 KB pelo `du`) para 195 MB (199.744 KB): o `libandroid_runtime.dylib` de 1,0 MB para 9,4 MB (sem o mapa de depuração), a Roboto, 2,3 MB, e os dois XML do mapa de fontes.

**Verificação local:** incremental, 3 min 43 s a 4 min 38 s nos commits desta rodada (196 testes de scripts); com a árvore do AOSP refeita por patch novo, 21 min 23 s (o ART inteiro do zero). Gancho de commit: 16 a 17 s.

## 2026-12-19, B.6: a Activity pelo caminho da janela

Medido por `tests/degrau-b-framework-sem-janela/medir-b6.sh`, pelo lançador do pacote do Runtime, com a prioridade de `limitado` e `/usr/bin/time -l`, cinco execuções na mesma Instalação nova, mediana, no commit `9509ceb` com o `flush` do teste deste commit ([`evidencias/degrau-b/b6-medicoes-depois.txt`](../../evidencias/degrau-b/b6-medicoes-depois.txt)). Os tempos são da linha de comando até o marcador aparecer na saída lida pelo script (`medir_b6.py`); a memória parada e a CPU parada, do grupo de processos em 5 s depois da Activity pronta.

| Medida | Valor |
|---|---|
| Linha de comando até `HelloKotlin: Application.onCreate` | 0,66 s (0,65 a 0,84) |
| Linha de comando até `HelloKotlin: Activity.onResume` | 0,71 s (0,70 a 0,91) |
| Linha de comando até a Activity ociosa com o layout feito | 0,89 s (0,84 a 1,01) |
| Memória residente no pico | 163,4 MB (163,3 a 163,5) |
| Parada no `Looper` depois do `onResume`: memória residente | 163,1 MB |
| Parada no `Looper` depois do `onResume`: CPU | 0,00% (0,00% a 0,20%) |
| Pacote do Runtime (`du`) | 195 MB (199.840 KB) |

Contra a B.5 (0,66 s e 153,4 MB até `Application.onCreate`, [acima](#2026-12-19-pilha-gráfica-ligada-e-b5-até-applicationoncreate)): o início até o `Application.onCreate` não mudou; a Activity custa 0,05 s até o `onResume` e 0,18 s do `onResume` até ociosa com o layout feito, e o pico sobe 10,0 MB. O pacote cresce 0,1 MB (o `libandroid_runtime.dylib` com a cola nova, 9,4 MB, e o `Virtual.kcm`, 15 KB).

**Etapa acima do limite de atenção (100 ms): do `onResume` à Activity ociosa, 0,18 s.** Visto rodando, com uma sonda temporária no teste (marcas de quadro do `Choreographer` no log) e a mesma prioridade da medição: dentro do processo, do `onResume` à Activity pronta vão de 166 a 198 ms em quatro execuções, em dois quadros: o primeiro traversal, de 100 a 130 ms, mede e põe no display a árvore inteira (o `DecorView`, a barra de ação e o texto, moldado pelo minikin), e um segundo, de 50 a 95 ms, refaz o layout antes da fila esvaziar; o `println` e o `flush` do teste levam menos de 1 ms. Sem a prioridade baixa (`nice` e QoS *utility*), a mesma etapa leva de 34 a 57 ms. A causa é o framework rodando no interpretador (`-Xint`, sem JIT nem código compilado) nos dois traversals; o que o Android faz com o JIT e o código compilado do boot classpath fica para quando o Runtime ligar a compilação. Nada acima de 30 MB.

**Verificação local:** incremental, 203 testes de scripts nos commits da B.6; com a árvore do AOSP refeita por patch novo (commits `6dfd653` e `9509ceb`), o ART compilou do zero em 13 min 21 s e 11 min 12 s.
