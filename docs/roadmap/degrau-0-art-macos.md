# Degrau 0: ART no macOS

**Estado:** Concluído em 2026-12-19 (iniciado em 2026-12-18) · **Prazo:** 12 semanas, até 2027-03-12 (revisto no portão P2; eram 4) · **Ponto de corte:** D0.5 concluída até 2027-02-12, fim da semana 8 · **Critério de parada:** 24 semanas · **Ordem:** primeiro Degrau

## Objetivo

O ART do Android 16, compilado para macOS arm64, executa código DEX em modo interpretador.

## Depende de

[Preparação](preparacao.md) concluída.

## App do Degrau

Não há app Android. O alvo é um conjunto de programas DEX de linha de comando, compilados localmente a partir de `apps/dex-testes/`, cada um imprimindo um marcador por capacidade: classes e herança, exceções, reflexão, threads e sincronização, coleta de lixo sob pressão, strings e coleções, arquivos, sockets locais, e JNI contra uma biblioteca nativa do hospedeiro.

## Contexto

- O AOSP desativou o ART para hospedeiro macOS em 2020.
- `tiann/art-darwin` (Apache-2.0) porta o ART do Android 13 para macOS arm64, só interpretador, com o heap acima de 4 GiB. Usa CMake e Ninja. O repositório não traz os fontes do AOSP nem os jars que compila, então o build dele não é reproduzível por terceiros; o que se aproveita é a leitura do que foi mudado. O README pede o Xcode completo.
- No Android 16 o sistema de build do AOSP não tem caminho para compilar o ART para macOS. O caminho viável é um build próprio em CMake sobre os fontes clonados por tag.
- O boot classpath do libcore (`core-oj`, `core-libart`) não existe pré-compilado em pacote de uso livre. Compilar esses jars do fonte faz parte deste Degrau.
- O ART de hospedeiro para Linux continua no AOSP. É a referência de leitura para o que o porte precisa fazer; não há máquina Linux no projeto para executá-lo.
- O apksim instalado neste MacBook traz um ART para macOS arm64 do Google, fechado. Serve para comparar comportamento observável, não como fonte de código.

Pontos de atenção conhecidos, a confirmar no inventário: páginas de 16 KB, ausência de `/proc` e de `mremap`, primitivas de espera (futex), tratamento de sinais, relógios e nomes de thread. São itens de conhecimento geral sobre portes para macOS, não resultado de leitura do código. Conferidos no código em D0.2: ver [inventário](../pesquisa/inventario-art-darwin.md), seção "O que falta além das mudanças do `art-darwin`".

## Metas

| Meta | Resultado | Verificação |
|---|---|---|
| D0.0 | Verificação local aplicando as decisões do portão P1: licença Unicode-3.0 aceita; cabeçalho da GPLv2 com Classpath Exception aceito só em patch de `patches/libcore/` sobre arquivo do `ojluni` | Casos de violação novos: crate com Unicode-3.0 passa; patch de `ojluni` em `patches/libcore/` passa; o mesmo cabeçalho em qualquer outro lugar continua barrado |
| D0.1 | Conjunto DEX escrito e compilado, com a saída esperada de cada programa definida no próprio teste | O conjunto compila para DEX; a saída esperada é texto fixo versionado, que não depende de máquina |
| D0.2 | Inventário do porte: cada patch de `art-darwin` classificado contra a árvore do Android 16 (aplica, precisa de adaptação, obsoleto) e lista do que falta além deles | Documento em `docs/pesquisa/inventario-art-darwin.md`, com contagem por classe e estimativa por item; entrada do portão P2 |
| D0.2b | Verificação local aplicando a decisão do portão P2 sobre marcadores: em arquivo de patch, a regra de marcador de trabalho inacabado olha só as linhas que o patch acrescenta | Casos de violação novos: marcador em linha de contexto ou removida de um patch passa; em linha acrescentada continua barrado; fora de patch nada muda |
| D0.3 | Forma de compilar o ART e as dependências dele para macOS arm64 decidida e funcionando para um módulo | ADR com a escolha; ao menos uma biblioteca de base do ART compila neste MacBook, dentro do limite de núcleos |
| D0.3b | Jars do libcore compilados do fonte e convertidos para DEX, sem o sistema de build do AOSP | Os jars carregam no ART do apksim ou, se isso não for possível, passam na verificação de estrutura do DEX; a forma de compilar fica registrada no ADR de D0.3 |
| D0.4 | ART e bibliotecas nativas do libcore compilados para macOS arm64 | O build local produz o executável da VM e as bibliotecas; tempo de build e uso de disco registrados |
| D0.5 | A VM inicia no macOS com o boot classpath do Android 16 e executa um DEX que imprime uma linha | Teste na verificação local: saída igual à esperada, código de saída 0 |
| D0.6 | O conjunto DEX completo passa no macOS | Saída igual à esperada de D0.1 |
| D0.7 | Subconjunto dos testes do próprio ART passa no macOS em interpretador | A lista do subconjunto é fechada em D0.2 e versionada; a verificação local roda a lista inteira |

D0.0 vem primeiro. D0.1 e D0.2 andam juntas. D0.2b vem logo depois do portão P2. D0.3 e D0.3b dependem de D0.2 e podem andar na ordem que o build pedir. O portão P2 fica depois de D0.2.

## Estado das metas

| Meta | Estado | Evidência |
|---|---|---|
| D0.0 | Concluída | `scripts/guardrails.py` e testes em `scripts/teste_guardrails.py`; `evidencias/preparacao/violacoes/resumo.txt`: 34 casos, 32 barrados como antes e 2 aceitos (`d0-unicode-rust`, `d0-patch-ojluni`), com os 4 casos `d0-*` novos de cabeçalho do ojluni fora da exceção barrados; tabela "O que barra cada regra" de [`preparacao.md`](preparacao.md) atualizada; verificação local em `evidencias/degrau-0/d0.0-verificacao-local.log` |
| D0.1 | Concluída | [`apps/dex-testes/`](../../apps/dex-testes/README.md): 9 programas, um por capacidade, com a saída esperada em `esperado/`; `scripts/compilar-dex-testes` gera o DEX e a biblioteca nativa; `scripts/teste_dex_testes.py` confere a árvore de saída e roda os programas na JVM do hospedeiro; verificação local em `evidencias/degrau-0/d0.1-verificacao-local.log` |
| D0.2 | Concluída; portão P2 decidido | [`docs/pesquisa/inventario-art-darwin.md`](../pesquisa/inventario-art-darwin.md): 76 itens de `art-darwin` (34 aplicam, 29 precisam de adaptação, 13 obsoletos), o que falta além deles, Command Line Tools bastam, estimativa de 43 a 65 dias para D0.3 a D0.7; lista de D0.7 em `tests/degrau-0-art-macos/subconjunto-d0.7.txt` (28 gtests, 90 run-tests); evidências em `evidencias/degrau-0/inventario/`; casos de violação refeitos em `evidencias/preparacao/violacoes/` (36 casos); verificação local em `evidencias/degrau-0/d0.2-verificacao-local.log` |
| D0.2b | Concluída | `linhas_proprias` e `classificar_linhas_do_diff` em `scripts/guardrails.py`, com testes; casos `d0-marcador-contexto-patch` (aceito), `d0-marcador-acrescentado-patch` e `d0-marcador-fora-de-patch` (barrados) em `evidencias/preparacao/violacoes/`; verificação local em `evidencias/degrau-0/d0.2b-verificacao-local.log` |
| D0.3 | Concluída; ADR 0007 aceito em 2026-12-19 | [ADR 0007](../adr/0007-build-do-art-fora-do-soong.md); `compilacao/` e `scripts/compilar-art`; `libartbase.dylib` e dependências compilam do zero em 33 s ([`evidencias/degrau-0/d0.3-build-art.txt`](../../evidencias/degrau-0/d0.3-build-art.txt)); testes em `scripts/teste_blueprint.py`, `scripts/teste_aconfig.py` e `scripts/teste_compilacao_art.py`; primeiro patch em `patches/art/`; verificação local em `evidencias/degrau-0/d0.3-verificacao-local.log` |
| D0.3b | Concluída; forma de compilar no ADR 0007, aceito em 2026-12-19 | `scripts/compilar-boot-classpath` e `compilacao/ferramentas/boot_classpath.py`: `core-oj`, `core-libart`, `okhttp`, `bouncycastle`, `apache-xml` e `core-icu4j` compilados do fonte e em DEX em 41 s ([`evidencias/degrau-0/d0.3b-build-boot-classpath.txt`](../../evidencias/degrau-0/d0.3b-build-boot-classpath.txt)); verificação de estrutura do DEX (`dexdump -c`) em `scripts/teste_boot_classpath.py`; o ART do apksim recusa os jars por ser de outra versão ([`evidencias/degrau-0/d0.3b-apksim.txt`](../../evidencias/degrau-0/d0.3b-apksim.txt)); casos de violação refeitos (39: 36 barrados, 3 aceitos); verificação local em `evidencias/degrau-0/d0.3b-verificacao-local.log` |
| D0.4 | Concluída | `scripts/compilar-art` produz o `dalvikvm` e 27 bibliotecas dinâmicas (o `libart` e o que ele liga, as nativas do libcore com ICU4C e expat, BoringSSL e o nativo do Conscrypt); `scripts/compilar-boot-classpath` produz 7 jars, com o `conscrypt`; 22 patches (16 em `patches/art/`, 6 em `patches/libcore/`); build do zero em 540 s com média de 4,19 núcleos e sem mudança em 25 s; disco de 1,4 GB de árvore preparada (clones), 1,2 GB de build nativo e 68 MB de boot classpath ([`evidencias/degrau-0/d0.4-build.txt`](../../evidencias/degrau-0/d0.4-build.txt)); primeira tentativa de iniciar a VM em [`evidencias/degrau-0/d0.4-primeira-execucao.txt`](../../evidencias/degrau-0/d0.4-primeira-execucao.txt); testes em `scripts/teste_compilacao_art.py`, `scripts/teste_montagem_macho.py`, `scripts/teste_blueprint.py` e `scripts/teste_boot_classpath.py`; sete casos de violação `d0-*` refeitos, com o resultado de antes; verificação local em `evidencias/degrau-0/d0.4-verificacao-local.log` |
| D0.5 | Concluída | A VM inicia no macOS com o boot classpath do Android 16 e imprime uma linha: `scripts/teste_vm_art.py` (programa `tests/degrau-0-art-macos/vm/Ola.java`, por `scripts/executar-art`) na verificação local; da linha de comando ao fim, de 0,10 a 0,16 s e 72 MB de memória residente de pico ([`evidencias/degrau-0/d0.5-inicio-da-vm.txt`](../../evidencias/degrau-0/d0.5-inicio-da-vm.txt)); 10 patches novos (8 em `patches/art/`, 1 em `patches/libnativehelper/`, 1 em `patches/external/icu/`); 4 dos 9 programas do conjunto DEX já passam sem correção ([`evidencias/degrau-0/d0.5-conjunto-dex.txt`](../../evidencias/degrau-0/d0.5-conjunto-dex.txt)); [ADR 0008](../adr/0008-constantes-do-sistema-com-valores-do-android.md) proposto; verificação local em `evidencias/degrau-0/d0.5-verificacao-local.log` |
| D0.6 | Concluída | Os 9 programas do conjunto DEX de D0.1 imprimem a saída esperada no macOS: `scripts/teste_conjunto_dex_art.py` na verificação local, com o `-Xmx` de `programas.json` ([`evidencias/degrau-0/d0.6-conjunto-dex.txt`](../../evidencias/degrau-0/d0.6-conjunto-dex.txt)); o conjunto em sequência em 4,45 s, de 0,22 a 1,42 s por programa, 72 MB de memória residente máxima, 274 MB na coleta de lixo com `-Xmx256m` ([`evidencias/degrau-0/d0.6-tempo-e-memoria.txt`](../../evidencias/degrau-0/d0.6-tempo-e-memoria.txt)); tradução de constantes do ADR 0008 no crate `host` (`crates/host`, `libhost.dylib`), com teste de ida e volta por categoria; 4 patches novos (`art/0025`, `libcore/0007` a `0009`) e `libcore/0006` refeito; [ADR 0009](../adr/0009-janela-de-referencias-do-heap-alinhada-a-4-gib.md) proposto; verificação local em `evidencias/degrau-0/d0.6-verificacao-local.log` |
| D0.7 | Concluída | Os 28 gtests e os 90 run-tests de `tests/degrau-0-art-macos/subconjunto-d0.7.txt` passam no macOS em interpretador, por `scripts/subconjunto_art.py`, e `scripts/teste_subconjunto_art.py` roda a lista inteira na verificação local; dos 220 casos de gtest, 215 passam sem mudança, 4 com a afirmação adaptada à janela de referências e 1 é pulado pelo próprio teste em todo hospedeiro; nenhuma saída esperada de run-test mudou; teste da coluna do Android da tabela de constantes em `scripts/teste_tabela_de_constantes.py`; `_SC_*` na tabela; medições em [`docs/medicoes/degrau-0.md`](../medicoes/degrau-0.md) ([`evidencias/degrau-0/d0.7-medicoes.txt`](../../evidencias/degrau-0/d0.7-medicoes.txt)); roteiro de conferência manual em [`degrau-0-conferencia-manual.md`](degrau-0-conferencia-manual.md); 6 patches novos (`art/0026` a `0029`, `system/libbase/0001`, `libcore/0010`) e `libcore/0006` refeito; verificação local em `evidencias/degrau-0/d0.7-verificacao-local.log` |

## Descobertas

### D0.0

- `Unicode-3.0` entrou na lista de licenças de `guardrails.py`, que vale para crates e módulos Maven; o nome "Unicode License v3" de POM também é reconhecido. O nome "Unicode/ICU License" das versões antigas do ICU4J é a licença ICU, outra, e continua não reconhecido.
- A exceção do ojluni é aplicada por arquivo `.patch` em `patches/libcore/`, lendo o diff unificado pelas contagens de linha do cabeçalho `@@`, para que uma linha removida que comece com `--` não pareça início de outro arquivo. Todo texto de GPL precisa estar no diff de um arquivo com caminho `a/ojluni/` e `b/ojluni/` (ou `/dev/null`, para arquivo novo ou apagado). Cada lado do diff com texto de GPL só passa se toda menção for à GPL versão 2, sem SPDX nem `MODULE_LICENSE`, e o arquivo for designado para a Classpath Exception.
- Um diff com 3 linhas de contexto pode mostrar só o fim do cabeçalho de licença, sem a linha da designação. Nesse caso a verificação confere a designação no arquivo original em `fontes/aosp/libcore/`; sem o original baixado, o patch é barrado. Um diff que remove a linha da designação é barrado mesmo com o original designado.
- Os 2.041 arquivos de `libcore/ojluni/src/main` com texto de GPL no Android 16 estão todos designados para a Classpath Exception, inclusive os 11 nativos e de `java.lang.invoke` com cabeçalho da AOSP ("The Android Open Source Project designates this particular file"), em que a designação quebra a linha. Conferido com a própria função da verificação.
- A regra de G9 (marcador de trabalho inacabado) vale também para `patches/`. Patch do ojluni cujo contexto traga um desses marcadores do código original será barrado. Decidido pelo dono do projeto no portão P2: em arquivo de patch a regra olha só as linhas acrescentadas (meta D0.2b).
- A regra de G3 (`limitado`) lê como chamada de `java` uma atribuição sem aspas a um caminho que contenha `/java/`, como `X=ojluni/src/main/java/java/lang/Object.java`. Em `violacoes.sh` o valor foi posto entre aspas.

### D0.1

- Os programas compilam com o `javac` do JDK 17 contra o `android.jar` da API 36 e o `core-lambda-stubs.jar` do build-tools 36.0.0, com linguagem Java 8 (`-source 8 -target 8 -bootclasspath`), e viram DEX pelo `d8` 8.10 com `--min-api 36`: um `classes.dex` versão 039 com 37 classes. Java 8 é o nível em que o `javac` aceita `-bootclasspath`; um nível acima exigiria montar uma imagem de sistema a partir do `core-for-system-modules.jar` com `jlink`, como faz o plugin do Gradle para Android, sem ganho para o que os programas exercitam. O `android.jar` não traz `LambdaMetafactory`, por isso os stubs de lambda.
- A biblioteca do JNI compila com o `clang++` das Command Line Tools contra o `jni.h` de `fontes/aosp/libnativehelper/include_jni`. Por isso a etapa de testes unitários da verificação local depende desse projeto baixado; `violacoes.sh` passou a copiá-lo para cada caso.
- O programa de JNI recebe o caminho absoluto da biblioteca e usa `System.load`, para não depender do nome que cada VM monta em `System.loadLibrary` (`.so` no Android, `.dylib` na JVM do macOS). A thread nativa chama Java por uma referência global à classe, porque `FindClass` numa thread anexada usa o carregador do sistema e não acha a classe do app no ART.
- O programa de coleta de lixo esgota o heap de propósito e depende de `-Xmx256m`, declarado em `programas.json`; sem limite, a VM usaria a memória da máquina até o teto padrão dela. D0.6 precisa passar a mesma opção ao ART.
- A saída esperada foi escrita a partir da especificação. Na JVM do hospedeiro (OpenJDK 17) os 9 programas produziram exatamente essa saída na primeira execução. Isso confere os programas, não define a saída: no ART, divergência é defeito a investigar pela especificação.
- Fora do que a especificação fixa e por isso fora da saída: mensagens de exceção lançadas pela VM (o ART escreve "divide by zero", o HotSpot "/ by zero"), nomes de classes anônimas e de lambdas, ordem de membros devolvidos pela reflexão (a saída ordena), ordem de mapas por hash, portas efêmeras e `toString` de anotações.
- A verificação local passou a conferir a formatação de Java com o `clang-format` e o estilo do projeto (Google, 100 colunas); não havia Java versionado antes.
- Com a formatação de Java, um `.java` fora do formato para a verificação local antes da regra de licença. O caso `d0-ojluni-fora-de-patch` passou a copiar o cabeçalho do ojluni para `glue/Object.java.txt`, para continuar provando a regra de licença e não a de formatação. A suíte de casos de violação inteira é refeita no commit de D0.2.

### D0.2

- O `art-darwin` está em `fontes/repositorios/art-darwin`, no commit `763fab2da2e8609485bc877d2f5c88183a5e1b79`, baixado por `scripts/baixar-repositorios` e registrado na seção `repositorios` de `fontes.json`. A verificação local passou a conferir o commit de cada repositório dessa seção (casos `g2-repositorio-commit` e `g2-repositorio-download`). O `THIRD_PARTY.md` não ganhou entrada: a regra dele exige pasta em `third_party/`, e nada do `art-darwin` foi importado. A entrada pedida na definição de concluído do Degrau entra quando o primeiro patch derivado dele for versionado.
- O macOS arm64 não mapeia memória abaixo de 4 GiB e mata o executável com `__PAGEZERO` menor que isso (experimento em `evidencias/degrau-0/inventario/experimentos-do-hospedeiro.txt`). O heap alto do `art-darwin` deixa de ser opção: sem ele o ART não aloca o heap.
- O Android 16 tem um modo restrito (`ART_USE_RESTRICTED_MODE`, em `build/art.go`) feito para o simulador do próprio ART: só interpretador `switch`, sem nterp, sem verificações implícitas por sinal e com coleta por marcação e varredura. É a configuração que este Degrau quer, já mantida no código do AOSP.
- Sem futex, o Android 16 compila, mas `LockSupport.park` e `unpark` viram `sched_yield` com aviso. A espera tipo futex é obrigatória; o macOS 14.4 tem `os_sync_wait_on_address`, API pública para isso.
- Existe `/Applications/Xcode.app` versão 26.6 (3,7 GB), fora das ferramentas ativas. A tabela de ponto de partida da preparação diz que o Xcode não estava instalado; ele não é usado pelo porte.
- O build do libcore do fonte (D0.3b) depende também das classes Java geradas pelo `aconfig` (`art-aconfig-flags-java-lib`, `libcore-aconfig-flags-lib`).
- `scripts/teste_guardrails.py` ganhou os testes da seção `repositorios`; a suíte de casos de violação foi refeita inteira neste commit, com os casos novos de D0.1 e D0.2.
- Portão P2 decidido pelo dono do projeto em 2026-12-18: seguir com o porte, prazo de 12 semanas, corte se a VM não iniciar (D0.5) até o fim da semana 8. Se o corte for atingido, o Degrau para e o portão é reaberto.

### D0.2b

- "Arquivo de patch" é um `.patch` em `patches/`. Nele contam para a regra o texto fora dos trechos (cabeçalho com o motivo, linhas `diff`/`index`), os pares `---`/`+++` e as linhas acrescentadas. Não contam as de contexto, as removidas e o cabeçalho `@@`, que repete a assinatura da função do código original. Um `.diff`, ou um `.patch` fora de `patches/`, continua lido inteiro.
- A leitura do diff passou a ser uma só (`classificar_linhas_do_diff`), usada pela regra de marcadores e pela exceção do ojluni de D0.0.

### D0.3

- O `libartbase` do Android 16 e as dependências dele (`libbase`, `liblog`, `libz`, `libziparchive`, `libtinyxml2`, `fmtlib`, `libartpalette`) compilam e ligam no macOS arm64 sem nenhum patch: o `Android.bp` do `libartbase` liga o darwin ("for libdexfile"), e o código dele ainda tem os ramos de macOS do tempo em que o AOSP compilava ali. Precisaram de ajuste só as opções globais: dois avisos que o clang da Apple acusa e o build do AOSP desliga (`-Wc99-designator`, `-Wvla-cxx-extension`), aplicados depois das opções do módulo, e os diretórios de inclusão que o Soong põe em todo módulo (`system/core/include`, `system/logging/liblog/include`).
- Compilar não bastou: sem patch, `GetPageSizeSlow()` devolve 4096 no macOS e o `MemMap` trabalha com página de 4 KiB num sistema de 16 KiB. O teste de hospedeiro `compilacao/testes/libartbase_no_macos.cc` acusa isso; com `patches/art/0001-pagina-do-sistema-no-macos.patch` (item D1 do inventário, derivado do `art-darwin`) passa. Conferido nos dois sentidos, tirando e repondo o patch.
- O próprio `libartbase` procura a si mesmo por nome (`globals_unix.cc` abre `libartbase.dylib` com `dlopen`); por isso as bibliotecas saem com o nome do AOSP, e não com o prefixo `lib` repetido que o CMake poria.
- A cópia por clone APFS preserva a data dos arquivos. Um arquivo que volta ao original quando um patch sai ficaria mais velho que o objeto compilado e não seria recompilado; o teste acima mostrou isso. Agora, quando a árvore é refeita, o build também é.
- Projetos acrescentados ao download: `build/release` (valores das flags do `aconfig`, na mesma tag) e `system/core` (o `liblog` de hospedeiro inclui `cutils/list.h`, `private/android_filesystem_config.h` e `utils/FastStrcmp.h`). A preparação tinha deixado `system/core` de fora por ser só do alvo Android; para o `liblog` de hospedeiro, não é.
- Os valores das flags vêm de `build/release/aconfig/<release>/<pacote>/`, na cadeia de herança das configurações de release (`bp4a` herda de `bp3a`, `bp2a`, `bp1a`, `ap4a` e `ap3a`). Flag sem valor na cadeia fica desligada; os valores das variantes de build (`user`, `userdebug`, `eng`) não entram.
- O `art-darwin` entrou em `THIRD_PARTY.md` com o commit usado, e `third_party/art-darwin/` guarda o `LICENSE` e o `NOTICE` dele, que a Apache-2.0 manda acompanhar obras derivadas. O código derivado fica nos patches.
- O build do ART entrou na etapa de testes unitários da verificação local. Nos casos de violação, `fontes/aosp/` da cópia passou a ser um link para o original, só lido; os casos que mexem nos projetos do AOSP já trocavam a pasta por uma cópia.

### D0.3b

- Os seis jars compilam do fonte numa chamada só do `javac` do JDK 21 (`openjdk@21` do Homebrew, já instalado nesta máquina desde março; nada foi instalado), como o módulo `java.base`, e são repartidos pelo arquivo de origem de cada classe. Precisou de `-XDstringConcat=inline`: o `javac` 21 compila concatenação de strings com `invokedynamic` e `StringConcatFactory`, que o libcore não traz; o AOSP usa a mesma opção.
- O `libcore` referencia o OkHttp em tempo de compilação (`libcore.net.http.HttpURLConnectionFactory` e `Dns` usam `com.android.okhttp.internalandroidapi`), e o OkHttp referencia a API pública do Conscrypt (`android.net.ssl.SSLSockets`). O Conscrypt não compila ainda: o Java dele depende de `NativeConstants`, gerado por um programa compilado contra a BoringSSL, e de `ConscryptStatsLog`, gerado de `frameworks/proto_logging`. A API dele vem do `android-all` só para compilar (`--patch-module`), e a ferramenta confere que a única classe referenciada sem definição é `android/net/ssl/SSLSockets`. O Conscrypt entra com a BoringSSL; até lá, TLS e provedores de criptografia do Conscrypt falham quando usados.
- Dois projetos acrescentados ao download: `frameworks/libs/modules-utils` (`android.annotation.SystemApi`, `FlaggedApi`, `TestApi`, `UserIdInt`, `IntDef`, `NonNull`, `Nullable`, que no AOSP vêm do `frameworks/base`, grande demais para baixar) e `tools/platform-compat` (`android.compat.annotation`), que fica fora de `platform/` no servidor; `scripts/baixar-aosp` passou a aceitar o campo `url` por projeto.
- O ART do apksim (Android 17) abre os jars e começa a inicialização sem imagem, mas para em `InitWithoutImage: Class mismatch for Ljava/lang/String;`, com tamanho de objeto de classe 816 contra 792: o layout das classes do libcore muda entre o 16 e o 17. Carregar no apksim não é possível com um libcore de outra versão; a verificação feita foi a de estrutura do DEX (`dexdump -c` do SDK, que confere o checksum e roda o verificador de DEX ao abrir; conferido com um DEX corrompido de propósito, que ele recusa).
- O `d8` aceitou converter `java.*` sem opção especial e sem aviso. O `core-oj` sai com 4.327 definições de classe no DEX para 3.699 classes Java: o `d8` acrescenta as classes sintéticas das lambdas.
- 19 classes compiladas ficam fora dos jars: as anotações só de compilação e o `module-info`.
- Com o build do ART e do boot classpath na verificação local, os patches dos casos de violação passam a ser aplicados pela preparação da árvore, que roda antes das regras de licença. Os casos de patch do ojluni foram refeitos como diffs sobre os arquivos reais do libcore (o de GPL sem Classpath Exception cria um arquivo novo no `ojluni`, que não entra nas listas de fontes); os que não devem ser aplicados foram para `patches/external/expat/`, projeto fora da árvore, e `d0-patch-ojluni-em-patches-art` virou `d0-patch-ojluni-em-outro-projeto`. Nas cópias dos casos, o `android-all` entra como cópia, porque o boot classpath compila contra ele, e o caso `g1-aosp-sem-registro` passou a acusar `fontes/aosp/frameworks/base`, já que `frameworks/` agora tem projeto registrado.

### Estimativa revista depois de D0.3 e D0.3b

O inventário estimava de 5 a 8 dias para cada uma; as duas fecharam em 2026-12-18. O que muda nas seguintes é estimativa, a partir de dois fatos: o `libartbase` compilou sem patch, porque o código do Android 16 ainda tem os ramos de macOS, e o boot classpath compilou numa chamada só, sem depender de nada do build do AOSP além das listas de fontes. Em contrapartida, o `libart` não liga o darwin no `Android.bp` e só lista fontes de Linux para o hospedeiro, e o Conscrypt com a BoringSSL entrou em D0.4.

| Meta | Inventário | Agora |
|---|---|---|
| D0.4 | 10 a 15 dias | 8 a 13 dias, com Conscrypt e BoringSSL |
| D0.5 | 15 a 20 dias | 15 a 20 dias: heap alto e ABI da Apple continuam o grosso |
| D0.6 | 3 a 6 dias | 3 a 6 dias |
| D0.7 | 5 a 8 dias | 5 a 8 dias |
| **D0.4 a D0.7** | 33 a 49 dias | **31 a 47 dias** |

O ponto de corte de 2027-02-12 (D0.5 concluída) fica a 40 dias úteis de 2026-12-21, sem contar feriados; D0.4 e D0.5 somam de 23 a 33.

### D0.4

Fatos conferidos neste MacBook, salvo onde está escrito estimativa.

**O que compila.** `scripts/compilar-art` produz o executável da VM (`dalvikvm`) e 27 bibliotecas dinâmicas com os nomes do AOSP: o `libart` (só o `libart-runtime`, sem o compilador) e o que ele liga (`libartbase`, `libartpalette`, `libdexfile`, `libprofile`, `libnativebridge`, `libnativeloader`, `libsigchain`, `libbase`, `liblog`, `libz`, `libziparchive`, `liblz4`, `liblzma`), o `libnativehelper` e o `libopenjdkjvm`, as nativas do libcore (`libjavacore`, `libopenjdk`, `libandroidio`, com `libexpat`, `libfdlibm` estática e o ICU4C: `libicuuc`, `libicui18n`, `libicu`, `libicu_jni`), a BoringSSL (`libcrypto`, `libssl`) e o nativo do Conscrypt (`libjavacrypto`). `scripts/compilar-boot-classpath` passa a produzir sete jars: os seis de D0.3b e o `conscrypt`. Toda dependência dinâmica de cada produto existe no build ou é do sistema (`scripts/teste_compilacao_art.py`).

**Medições** ([`evidencias/degrau-0/d0.4-build.txt`](../../evidencias/degrau-0/d0.4-build.txt), por `tests/degrau-0-art-macos/medir-build.sh`, com a amostragem de P.7 movida para `scripts/lib/nucleos.sh`): o build do zero (preparar a árvore, CMake, Ninja, `javac` e `d8`) levou 540 s de parede e 2.265 s de CPU, média de 4,19 núcleos, p95 das amostras de %CPU em 589%, pico de 688% e no máximo 6 compiladores ao mesmo tempo; dentro do limite de 6 núcleos (o pico das amostras passa de 600% como na carga do `d8` de P.7, porque o %CPU do `ps` é média móvel). Sem mudança, 25 s, dos quais 20 s são a configuração do CMake, que relê os `Android.bp`. Disco: árvore preparada 1,4 GB pelo `du` (clones APFS, sem espaço novo), build nativo 1,2 GB, boot classpath 68 MB. A verificação local completa passou a levar 560 s com `saida/art/` apagada (o build do ART e do boot classpath do zero dentro dela; as demais saídas já existiam) e 47 s logo depois, sem mudança.

**O que a D0.4 acrescenta à forma de compilar** (para consolidar no ADR 0007; a escolha do ADR não muda):

- **Opções globais do Soong espelhadas.** O build de D0.3 aplicava só parte das opções que o Soong põe em todo módulo. O `#ifdef ANDROID` do Conscrypt mostrou a falta: o Soong define `-DANDROID` também no hospedeiro. Agora o CMake reproduz, na ordem do Soong, as listas de `build/soong/cc/config/global.go` (`commonGlobalCflags` e `commonGlobalCppflags` antes do módulo, `noOverrideGlobalCflags` depois), as de código de terceiros para `external/` (`extraExternalCflags` e `noOverrideExternalGlobalCflags`), as da cadeia darwin (`darwin_host.go`: `-funwind-tables`, `-fno-omit-frame-pointer`, `-fstack-protector-strong`), `-fno-rtti` salvo `rtti: true` e `-DANDROID_STRICT` fora de `external/` (`compiler.go`), e o C em `gnu23`. Os três arquivos foram lidos no gitiles, na tag, sem baixar o projeto `build/soong`. Entre as que mudam código gerado estão `-fno-strict-aliasing`, `-ffp-contract=off` e `-ftrivial-auto-var-init=zero` (variáveis locais zeradas, o padrão do Soong). Ficaram de fora só as de apresentação de mensagens e as que servem ao `lld` e ao ELF (`-faddrsig`, `-gz=zstd`). Fora do Soong há um aviso só: `-Wno-unnecessary-virtual-specifier`, porque o clang 21 das Command Line Tools o liga em `-Wextra` e os cabeçalhos do ICU, que compilam com `-Wextra -Werror` no AOSP, acusam.
- **Leitura dos `Android.bp`.** As opções são divididas como numa linha de shell (`-include stdio.h` são dois argumentos); `c_std` e `cpp_std` são aplicados; `rtti` é lido; `fontes()` separa referências a regras geradoras dos arquivos. Toda propriedade que o build não lê vai para `saida/art/build/gerado/propriedades-nao-lidas.txt` (lista abaixo).
- **Variante estática.** Como no Soong, quem pede um módulo em `static_libs` ou `whole_static_libs` liga a variante estática dele, e quem pede em `shared_libs`, a dinâmica. Saem nas duas formas `libsigchain`, `libcrypto`, `libssl`, `libicuuc`, `libicui18n` e `libziparchive`.
- **Montagem arm64 em Mach-O**, em três partes: as macros de `asm_support_arm64.S` (patch 0005); uma cópia dos `.S` com `.L` trocado por `L` no build (`compilacao/ferramentas/montagem_macho.py`), porque para o montador da Apple `.Lfoo` é símbolo comum, que parte a função e invalida as diretivas `.cfi`; e apelidos de ligação gerados do `nm` dos objetos (`compilacao/ferramentas/simbolos_macho.py`), porque a montagem chama e define funções sem o sublinhado do Mach-O. Nenhum `.S` do ART foi reescrito à mão além das macros.
- **Substitutos** (`compilacao/substitutos/`, código do projeto): `byteswap.h`, que o luni e a ponte do ICU incluem; `libcore_macos.h`, incluído antes de cada fonte do luni, com os nomes de arquivo grande da glibc (`stat64`, `lseek64`, `off64_t`), que no macOS são as funções comuns; e `unwindstack_macos.cc`, as duas funções virtuais que o `libart` liga do `libunwindstack` (o AOSP não compila o `libunwindstack` no darwin, e no macOS o ART não desenrolava pilha nativa; desde a D0.5 ele o faz pela cadeia de frame pointers, em `art/0024`). O `elf.h` vem do musl.
- **Ojluni com os ramos de macOS do OpenJDK.** O `libopenjdk` compila com `-D_ALLBSD_SOURCE -DMACOSX -D_DARWIN_UNLIMITED_SELECT`, as definições do build do OpenJDK no macOS, no lugar das de glibc do `Android.bp`, e liga o CoreFoundation. Com isso o ojluni precisou de três patches pequenos em vez dos do `art-darwin`. `EPoll.c`, `LinuxNativeDispatcher.c` e `LinuxWatchService.c` saem do build (epoll, mntent e inotify não existem no macOS).
- **BoringSSL sem montagem**, como o próprio `sources.bp` faz no darwin (`OPENSSL_NO_ASM`).
- **Fontes Java gerados do Conscrypt** saem do build nativo, como as genrules do `Android.bp`: `NativeConstants.java`, do `conscrypt_generate_constants` compilado contra a BoringSSL; `StaticBlocklist.java`, por `awk`. O boot classpath os lê de `saida/art/build/gerado/conscrypt` e, com o Conscrypt compilado do fonte, deixou de usar o `android-all` para compilar.
- **`ConscryptStatsLog`.** No AOSP ele sai do `stats-log-api-gen` sobre o `frameworks/proto_logging` e escreve no statsd pelo `framework-statsd`. Baixar o gerador traria o `frameworks/proto_logging`, o `external/protobuf` para compilar a ferramenta e ainda deixaria o jar dependendo do `framework-statsd`, que não está no boot classpath do ART e que o Runtime não tem; no hospedeiro do AOSP, a classe gerada falharia ao ser chamada. Escolhido: o `ConscryptStatsLog` que o próprio Conscrypt mantém para builds fora da plataforma (`common/src/main/java/org/conscrypt/metrics/ConscryptStatsLog.java`, "swapped with the generated wrapper for GMSCore"), com as mesmas constantes e assinaturas e escrita por reflexão, que no Runtime não encontra o statsd e não faz nada; o build o reempacota em `com.android.org.conscrypt`, como o `srcgen` do Conscrypt faz com os demais arquivos. As constantes que o Conscrypt usa foram conferidas contra `stats/atoms.proto`, `stats/atoms/conscrypt/conscrypt_extension_atoms.proto` e `stats/enums/conscrypt/enums.proto` do `frameworks/proto_logging` na tag (commit `cef5253cee341d943c2972775e047ca368e9b1ee`, lidos no gitiles, sem baixar): iguais.

**Patches**, um assunto por arquivo, com o motivo e a origem no cabeçalho. Toda mudança de comportamento fica atrás de `__APPLE__`; no Linux só muda a forma, com o mesmo código gerado: um `#include <signal.h>` a mais (`art/0011`), `[[maybe_unused]]` (`art/0003`, `art/0016`), macros e uma função auxiliar que expandem para o que havia (`art/0012`, `art/0013`) e `uintptr_t` no lugar de `uint64_t`, o mesmo tipo no Linux arm64 (`art/0014`).

| Patch | Assunto | Origem |
|---|---|---|
| `art/0001` | Página do sistema no macOS | `art-darwin` 763fab2, D1 (D0.3) |
| `art/0002` | Nterp fora do build: símbolos que abortam no modo restrito. Saiu no [Degrau J](degrau-j-java-mais-rapido.md), com o nterp no pacote | `art-darwin` 763fab2, D17 e D18, adaptado |
| `art/0003` | `libart` sem compilador: sem JIT, `operator<<` de `Intrinsics` no runtime | `art-darwin` 763fab2, D12, adaptado |
| `art/0004` | `lseek64` | `art-darwin` 763fab2, D4 |
| `art/0005` | Macros de montagem em Mach-O | própria |
| `art/0006` | Visibilidade protegida no Mach-O | própria |
| `art/0007` | `<endian.h>` pelo `android-base/endian.h` | `art-darwin` 763fab2, D3, adaptado |
| `art/0008` | Signal catcher: `sigwait` e `pthread_t` | `art-darwin` 763fab2, D5, adaptado |
| `art/0009` | Espera tipo futex sobre `os_sync_wait_on_address` | `art-darwin` 763fab2, D6, D7, D9 e N1, adaptado |
| `art/0010` | Tempo de CPU e política de escalonamento de thread | `art-darwin` 763fab2, D8, adaptado |
| `art/0011` | Processo filho sem `pidfd` | própria (o Android 16 já tem o caminho sem `pidfd`) |
| `art/0012` | Coletor por compactação compilado sem userfaultfd | própria |
| `art/0013` | Tratador de falhas com o contexto de sinal da Apple | `art-darwin` 763fab2, N6, adaptado |
| `art/0014` | Tipos do contexto arm64 | `art-darwin` 763fab2, D10 e D11 |
| `art/0015` | `st_mtimespec` | própria |
| `art/0016` | `IsStub` sem avisos | própria |
| `libcore/0001` | Sinal de interrupção de E/S: `SIGIO` (luni e ojluni) | `art-darwin` 763fab2, D26 e D27 |
| `libcore/0002` | `FileDescriptor.isSocket` sem `SO_DOMAIN` (ojluni) | `art-darwin` 763fab2, D29 |
| `libcore/0003` | `<sys/wait.h>` no `UNIXProcess_md.c` (ojluni) | `art-darwin` 763fab2, parte do D28 |
| `libcore/0004` | `Portability.h`: sem `sendfile.h`, VM sockets do macOS | `art-darwin` 763fab2, D25, e própria |
| `libcore/0005` | `libcore_io_Linux.cpp` no macOS | `art-darwin` 763fab2, D30 e N4, adaptado |
| `libcore/0006` | `OsConstantsHolder` no macOS | própria |

Dos itens do inventário que não estão na tabela: os obsoletos continuam obsoletos (D2, D13, D20 a D24, N7, N9); D14, D16, D19 e D33 não foram precisos para compilar e ligar (o que valer para executar, a D0.5 confere); D15, N2 (ABI da Apple no JNI), D32 (relógios), D34 (carregador nativo) e N3 só servem para executar e ficaram para a D0.5; N5 foi resolvido pelo substituto de `byteswap.h`, N8 pelo patch `art/0011`, N10 tirando os três arquivos do build, D28 só na parte do cabeçalho (com `_ALLBSD_SOURCE`, a criação de processo do OpenJDK para macOS compila), e D31 pelo patch `libcore/0006`, porque o arquivo do Android 13 virou outro.

**Fronteira entre compilar e executar.**

- Entrou agora, por ser preciso para compilar ou ligar: a espera tipo futex (o `monitor.cc` do Android 16 tem `static_assert(ART_USE_FUTEXES)`, e os caminhos sem futex de `thread.cc` e `thread_list.cc` não compilam mais), as macros de Mach-O e a conversão da montagem, e o tratador de falhas com o contexto da Apple. A espera tipo futex sai inteira, e não só o que compila: deixa a D0.5 sem ela.
- Ficou para a D0.5, por só servir para executar: o heap alto (H1 a H27); a ABI da Apple no JNI (D15 e N2); relógios (D32); o carregador nativo (D34); o que fazer com os nativos tirados do build (`EPoll`, `LinuxNativeDispatcher`, `LinuxWatchService`), hoje `UnsatisfiedLinkError` se chamados; o caminho dos dados do ICU; e as chamadas de `android.system.Os` que no macOS lançam `ENOSYS` (`capget`, `capset`, `prctl`, `splice`, `memfd_create`) ou `ENOPROTOOPT` (`getsockoptUcred`).
- Achado que pesa na D0.5: no Android 16, `android.system.OsConstants` fixa no Java os valores do Linux (`EAGAIN = 11`, `O_CREAT = 64`, `AF_INET6 = 10`...); só 121, as que bionic e glibc divergem, vêm do nativo (`OsConstantsHolder`). No macOS os números são outros, então todo errno que volta do nativo e toda constante que o Java passa ao nativo precisam de tradução entre os dois. O `art-darwin` (Android 13) tinha a tabela inteira no nativo (N3); no 16 isso mudou.

**`bug_24465209_workaround`.** O substituto vazio de `compilacao/blueprint/substitutos.bp` foi trocado pela definição do original, em `bionic/libc/Android.bp` na tag (commit `f22516cbc67e81c13cf943ce02f01b8929a98726`, arquivo lido no gitiles, sem baixar o projeto): ela só tem seções `android_arm` e `android_x86` (`pack_relocations: false` e `-Wl,--hash-style=both`), e nada vale para darwin. O módulo fica com o conteúdo do original, que não muda nada no build do macOS.

**Variantes de build do `aconfig`.** Na tag, `build/release/aconfig/user`, `userdebug` e `eng` só têm o `Android.bp` dos conjuntos de valores, sem nenhum valor: nenhuma flag do ART, do libcore ou do Conscrypt muda de valor entre as variantes. O Runtime adota `user`, a variante de produção: não liga nada só de depuração (a `product_variables.debuggable` do `liblog`, abaixo, fica desligada), e se uma tag futura trouxer valores por variante, a escolha já está feita.

**Propriedades do Soong que o build não lê**, nos módulos que entram agora (`saida/art/build/gerado/propriedades-nao-lidas.txt`):

| Propriedade | Módulos | O que faria no Soong | Aqui |
|---|---|---|---|
| `ldflags` | `libart-runtime` (`-z max-page-size=0x200000`), `libsigchain` (`-Wl,-z,global`) | Alinhamento de segmento ELF; símbolos globais para bibliotecas abertas depois | Opções do `ld` de ELF, sem equivalente no `ld64`. O encadeamento real de sinais (`-z global`) importa quando bibliotecas de app instalarem tratadores (Degrau 2) |
| `host_ldlibs` | BoringSSL (`-lpthread`) | Liga a pthread | No macOS a pthread está na `libSystem` |
| `sanitize` | `bcm_object`, `libbase`, `libexpat`, `libziparchive` | Liga ASan/UBSan quando o build pede sanitizadores | Build sem sanitizadores, como um build normal do AOSP |
| `stl` | BoringSSL, `libexpat`, `libz`, `liblzma`, `libnativehelper`, cabeçalhos JNI | Escolhe a libc++ estática, nenhuma, ou a do sistema | Liga a libc++ do sistema, de ABI estável, só onde há C++ |
| `system_shared_libs` | `jni_headers`, `liblog_headers` | Bibliotecas do bionic ligadas por padrão | Só do alvo Android |
| `unique_host_soname` | `libcrypto`, `libssl`, `libexpat`, `libicuuc`, `libicui18n`, `libz` | Renomeia para `lib*-host.so`, para não colidir com a do Linux | No macOS, nome de instalação `@rpath` e espaço de nomes em dois níveis evitam a colisão; ficam os nomes do AOSP |
| `product_variables` | `liblog` (`debuggable`) | `-DANDROID_DEBUGGABLE=1` em `userdebug` e `eng` | Variante `user`: desligado |
| `logtags` | `liblog` | Gera a tabela de tags de evento do dispositivo | Só do alvo Android |
| `static_ndk_lib` | `libz` | Empacota a biblioteca no NDK | Sem efeito no código |
| `cmake_snapshot_supported` | BoringSSL | Permite exportar o módulo para CMake | Sem efeito no código |
| `suffix`, `symlink_preferred_arch` | `dalvikvm` | Nomeia `dalvikvm64` e cria o link `dalvikvm` | Um só binário, `dalvikvm` |
| `tidy_timeout_srcs` | `libdexfile` | Tempo do clang-tidy | Sem análise estática no build |
| `cmd`, `tools`, `output_extension` | `*_operator_srcs` | Comando do `gensrcs` | Reproduzidos por `aosp_operator_out` |

**Casos de violação.** Os casos cujo patch não deve ser aplicado usavam `patches/external/expat/`, projeto que agora entra na árvore preparada; passaram para `patches/external/zstd/`, registrado e fora da árvore. `tests/preparacao/violacoes.sh` com casos escolhidos passou a trocar a linha de cada caso no resumo em vez de repeti-la. Os sete casos `d0-*` de patch e de marcador foram refeitos (cada um com a verificação local completa numa cópia, o ART incluso) e tiveram o resultado de antes: `d0-marcador-contexto-patch` e `d0-patch-ojluni` aceitos, os outros cinco barrados. O patch do caso `d0-patch-ojluni` aplica sobre a árvore com os seis patches novos do libcore.

**Downloads.** Um projeto novo do AOSP, na mesma tag: `external/musl` (14 MB, MIT), pelo `include/elf.h` que o `libelffile` e os cabeçalhos do `libunwindstack` incluem; registrado em `fontes.json` e na tabela da [preparação](preparacao.md). Lidos no gitiles, sem baixar o projeto: `bionic/libc/Android.bp`, `build/soong/cc/config/global.go`, `build/soong/cc/config/darwin_host.go`, `build/soong/cc/compiler.go` e os três `.proto` do `frameworks/proto_logging` citados acima. `external/boringssl`, `external/conscrypt`, `external/expat` e `external/fdlibm` já estavam baixados desde a preparação e entraram na árvore preparada. Disco de `fontes/aosp/`: 1,87 GB, longe do teto de 40 GB.

### Estimativa revista depois de D0.4

Fato: a D0.4 fechou em 2026-12-18, o mesmo dia de D0.3 e D0.3b, contra 8 a 13 dias estimados. Três coisas explicam a diferença: o código do Android 16 ainda tem quase todos os ramos de macOS, o ojluni compilou pelos ramos de macOS do próprio OpenJDK, e espelhar as opções do Soong tirou a maior parte dos ajustes que pareciam de código. Fato também: a primeira tentativa de iniciar a VM ([`evidencias/degrau-0/d0.4-primeira-execucao.txt`](../../evidencias/degrau-0/d0.4-primeira-execucao.txt)) carregou o `libart` (com `-XXlib:libart.dylib`; o `JniInvocation` procura `libart.so` por padrão), leu as opções, avisou que não reservou a página sentinela abaixo de 4 GiB (item H27 do heap alto), escolheu o coletor por marcação e varredura e parou de produzir saída; foi encerrada pelo prazo de 120 s. Não houve depuração.

O resto é estimativa. A D0.5 ganhou trabalho que o inventário não via: traduzir entre os valores de Linux fixos no `OsConstants` e os do macOS (errno e constantes passadas ao nativo), o nome do `libart` no `JniInvocation`, o caminho dos dados do ICU e a causa da parada acima, ainda desconhecida. Perdeu a espera tipo futex e a montagem, que já estão feitas.

| Meta | Depois de D0.3b | Agora |
|---|---|---|
| D0.4 | 8 a 13 dias | concluída |
| D0.5 | 15 a 20 dias | 15 a 22 dias: heap alto (cerca de 9), ABI da Apple no JNI (3), tradução do `OsConstants` (2 a 4) e o que a parada esconder |
| D0.6 | 3 a 6 dias | 3 a 6 dias |
| D0.7 | 5 a 8 dias | 5 a 8 dias |
| **D0.5 a D0.7** | 23 a 34 dias | **23 a 36 dias** |

O ponto de corte de 2027-02-12 (D0.5 concluída) fica a 40 dias úteis de 2026-12-21, sem contar feriados; a D0.5 cabe nele mesmo no limite de cima, com folga de 18 dias. O prazo do Degrau, 2027-03-12, fica a 60 dias úteis; D0.5 a D0.7 somam de 23 a 36.

### D0.5

Fatos conferidos neste MacBook, salvo onde está escrito estimativa.

**A causa da parada da D0.4.** Uma amostra de pilha (`sample`, das Command Line Tools) mostrou a thread principal em `Heap::Heap` → `MemMap::MapAnonymous(low_4gb)` → `MapInternalArtLow4GBAllocator`, com quase todas as amostras em `msync`: o alocador do "low 4 GiB" varre a faixa abaixo de 4 GiB página a página procurando espaço livre, e no macOS essa faixa inteira é o `__PAGEZERO` do executável. A VM não estava travada; estava refazendo uma varredura de 262.144 páginas sem chance de achar lugar. Isso pôs o heap alto em primeiro lugar.

**Heap alto: o que entrou.** Uma janela de 4 GiB reservada por `MemMap::Init`, alinhada a 4 GiB e mantida `PROT_NONE` a vida toda do processo. O alinhamento é a escolha que mais simplificou: a referência comprimida continua sendo os 32 bits baixos do endereço, então todo ponto do ART que comprime por truncamento continua certo sem patch, e só a decodificação precisa somar a base. Um ponto de decodificação esquecido acessa endereço abaixo de 4 GiB e cai no `__PAGEZERO` na hora, o que tornou cada falta fácil de achar. Três patches:

- `art/0017`: a janela no `MemMap` (H1 a H3). Os mapeamentos `low_4gb` vão para o primeiro espaço livre entre os `MemMap` registrados; desmapear dentro dela devolve a reserva, para que nenhum outro mapeamento do processo caia ali.
- `art/0018`: tabela de cartões cobrindo a janela e página sentinela, que no macOS o `__PAGEZERO` já protege (H6, H27).
- `art/0019`: decodificação pela base em `PtrCompression`, na tabela de classes, nos argumentos e registradores do interpretador, nos auxiliares do nterp que o interpretador switch usa, na pilha e na varredura de travas (H4, H8, H9, H10, H15, H16, H22, H23).

Ficaram para a D0.6, por não serem precisos para iniciar e imprimir: a desotimização de código compilado (`quick_exception_handler.cc`), o endereço de encaminhamento no lock word (só coletores com cópia), o despejo de heap (H7), os proxies (H24) e os bitmaps de objetos grandes (H25, provável relação com a queda de coleta abaixo).

**Os demais itens, na ordem em que apareceram.**

- `art/0020`: o `sigchain_fake.cc`, que o `Android.bp` põe no darwin, aborta quando o runtime registra os tratadores de sinal; o `sigchain.cc` real compila no macOS com três ajustes. O `dalvikvm` passa a ligar o `libsigchain.dylib` em vez de trazer uma cópia estática (no macOS seriam duas cadeias de sinais no processo); para isso, `aosp_biblioteca` ganhou `INTEIRAS_DINAMICAS`.
- `art/0021`: os pontos de entrada de alocação ficavam de fora em todo Apple de 64 bits (D14).
- `art/0022` e `libnativehelper/0001`: os nomes `.so` do `libart` no `JniInvocation` e das três nativas que o runtime carrega ao iniciar. A busca é por nome; `scripts/executar-art` apontava `DYLD_LIBRARY_PATH` para `saida/art/build`, como os testes de hospedeiro do ART fazem com `LD_LIBRARY_PATH` (desde o Degrau B, B.7, o `dlopen` por nome procura em `/system/lib64` pela fachada do [ADR 0012](../adr/0012-caminhos-do-android-no-processo-inteiro.md), e as bibliotecas do pacote do Runtime acham umas às outras por `@rpath`). O carregador nativo por caminho de classloader (D34) não foi preciso.
- `external/icu/0001` e a raiz do i18n: o `udata.cpp` só chama o `libandroidicuinit` no Android e no Linux; com o macOS incluído, os dados vêm de `$ANDROID_I18N_ROOT/etc/icu/icudt76l.dat`, um link que o build cria em `saida/art/build/raiz/i18n` para o arquivo do `external/icu`. Não há tzdata: o runtime registra que não achou fusos e segue.
- `art/0023`: no macOS não há niceness por thread, e `getpriority(PRIO_PROCESS, tid)` consulta outro processo; o despejo de threads abortava e `setpriority` poderia mudar a prioridade de um processo qualquer do usuário.
- `art/0024`: pilha nativa pela cadeia de frame pointers, do contexto do sinal ou de `backtrace()` (D19). Sem o modo de desenvolvedor do macOS, o `lldb` não abre o processo, e as quedas saíam sem pilha; com isso, cada queda da VM mostra onde foi.
- A ABI da Apple no JNI (D15, N2) e os relógios (D32) não foram precisos: o programa de JNI do conjunto passa sem eles, e o único efeito dos relógios é um aviso de `ThreadCpuNanoTime` não implementado.

**O teste.** `scripts/teste_vm_art.py` compila `tests/degrau-0-art-macos/vm/Ola.java` contra a API do Android 36, converte para DEX com o `d8` e roda `scripts/executar-art -Xmx64m` com prazo de 120 s: saída `ola do ART no macOS`, código de saída 0. O teste inteiro leva cerca de 1,3 s. Da linha de comando ao fim, o `dalvikvm` levou de 0,10 a 0,16 s de parede (cerca de 0,07 s de CPU) e chegou a 72 MB de memória residente de pico (69 MB de pegada, `/usr/bin/time -l`; [`evidencias/degrau-0/d0.5-inicio-da-vm.txt`](../../evidencias/degrau-0/d0.5-inicio-da-vm.txt)), sem imagem de boot: as classes do boot classpath são carregadas e inicializadas pelo interpretador.

**Conjunto DEX de D0.1, sem correção** ([`evidencias/degrau-0/d0.5-conjunto-dex.txt`](../../evidencias/degrau-0/d0.5-conjunto-dex.txt), por `tests/degrau-0-art-macos/rodar-conjunto-dex.sh`): passam classes e herança, exceções, reflexão e JNI. Não passam threads e sincronização, strings e coleções e coleta de lixo, que abortam na coleta (`heap_bitmap-inl.h: Invalid object` num endereço da janela); arquivos (`NoSuchFileException` ao criar arquivo: o `O_CREAT` do Linux chega ao `open` do macOS); e sockets locais (`EAFNOSUPPORT`: o `AF_UNIX`/`AF_INET6` do Linux chega ao `socket` do macOS).

**Casos de violação.** Com a VM na verificação local, os dois casos aceitos que aplicam patch (`d0-marcador-contexto-patch` e `d0-patch-ojluni`) foram refeitos, cada um com a verificação completa numa cópia, o ART recompilado do zero e o teste da VM incluso: continuam aceitos.

**Constantes do sistema.** A direção de manter no Java os valores do Android e traduzir na fronteira se sustentou contra o código e virou o [ADR 0008](../adr/0008-constantes-do-sistema-com-valores-do-android.md), proposto: os campos de `OsConstants` não são constantes de compilação na API pública, o errno chega ao Java por `ErrnoException` e `UnixException`, e os pontos de passagem são dois arquivos nativos. A D0.5 não precisou da tradução (o programa de uma linha não passa pela fronteira), então nada foi implementado; os programas de arquivos e de sockets da D0.6 vão precisar.

**Para a D0.6, com o motivo:** a queda na coleta (três programas); a tradução de constantes e errno do ADR 0008 (dois programas); o resto do heap alto listado acima; `ThreadCpuNanoTime` (D32); a mensagem de ICU inicializado duas vezes, que vem das duas cópias do ICU do hospedeiro (o `libicu` estático e o `libicuuc` dinâmico, como no AOSP); o tzdata, que o projeto `system/timezone`, não baixado, traz; o aviso de `MEMBARRIER` do tratador de falhas; e os nativos tirados do build na D0.4 (`EPoll`, `LinuxNativeDispatcher`, `LinuxWatchService`).

### Estimativa revista depois de D0.5

Fato: a D0.5 fechou em 2026-12-18, antes do ponto de corte de 2027-02-12. O heap alto, que o inventário estimava em cerca de 9 dias, saiu em três patches porque a janela alinhada a 4 GiB dispensou mexer nos pontos de compressão.

Estimativa: a D0.6 tem dois assuntos conhecidos, a queda na coleta, de causa ainda não investigada, e a tradução do ADR 0008, que é uma tabela de algumas centenas de valores com teste e dois arquivos de chamada. A D0.7 roda 28 gtests e 90 run-tests que ainda não rodaram aqui, e é onde aparece o que o conjunto DEX não exercita.

| Meta | Depois de D0.4 | Agora |
|---|---|---|
| D0.5 | 15 a 22 dias | concluída |
| D0.6 | 3 a 6 dias | 6 a 10 dias: coleta (2 a 4), tradução do ADR 0008 (3 a 5), resto (1) |
| D0.7 | 5 a 8 dias | 6 a 10 dias |
| **D0.6 e D0.7** | 8 a 14 dias | **12 a 20 dias** |

O prazo do Degrau, 2027-03-12, fica a 60 dias úteis de 2026-12-21.

### D0.6

Fatos conferidos neste MacBook, salvo onde está escrito estimativa.

**A causa da queda na coleta.** Os espaços descontínuos (o de objetos grandes) criam os bitmaps de marcação e de objetos vivos sobre [0, 4 GiB), com base nula e capacidade de 4 GiB, supondo os objetos nos 4 GiB baixos. Com os objetos na janela, a primeira coleta que marcava um objeto grande caía fora do bitmap e abortava em `heap_bitmap-inl.h` (`Invalid object 0xc24004000`, em `MarkSweep::MarkObjectNonNull`). É o item H25 do inventário, que a D0.5 tinha deixado para depois; não é problema do desenho da janela, e sim mais um ponto que supõe [0, 4 GiB) sem converter referência em ponteiro. `art/0025` faz os dois bitmaps partirem da base da janela (adaptado do `art-darwin`, `highheap/0002-probe-v2.patch`). Com ele passam threads e sincronização, strings e coleções e coleta de lixo. O desenho da janela ficou registrado no [ADR 0009](../adr/0009-janela-de-referencias-do-heap-alinhada-a-4-gib.md), proposto, com o que ele exige de um código compilado futuro.

**Onde mora a tradução de constantes, e por quê.** No crate `host` (`crates/host`), em Rust, exportado em C por `crates/host/include/host/constantes.h` e compilado pelo cargo como `libhost.dylib`, que `scripts/compilar-art` constrói antes do CMake e o build copia para `saida/art/build/`; `libjavacore` e `libopenjdk` ligam com ela. Motivo: a [arquitetura](../arquitetura.md) põe a tradução de constantes (errno, flags de `open` e `mmap`, sinais) entre as responsabilidades de tradução de ABI e diz que só a camada de hospedeiro conhece o sistema; o G7 barra API do sistema (o crate `libc`) fora do crate `host`, e o G6 só deixa `unsafe`, que a interface em C exige, em `host`, `loader` e `shims`. As nativas do libcore continuam código do AOSP com patch, que chama a tabela; C++ novo do projeto não houve. A tabela é uma só: uma lista por categoria em `crates/host/src/constantes/macos.rs`, com a coluna do Android tirada de `OsConstants` do Android 16 e dos cabeçalhos do bionic do NDK, e a do macOS do crate `libc` (0.2.191, MIT ou Apache-2.0, baixado para `saida/cargo/`); cinco valores que o crate não traz vêm dos cabeçalhos do SDK do macOS (`EAI_ADDRFAMILY`, `EAI_PROTOCOL`, `IPV6_RECVHOPOPTS`, `IPV6_RECVRTHDR`, `IPV6_RECVDSTOPTS`). Os testes (16, na etapa Rust da verificação) conferem, por categoria, a ida e a volta de cada constante e da máscara inteira, o erro de cada valor sem equivalente, que as máscaras não têm bit desconhecido, e que o enum do cabeçalho em C bate com o do Rust; outro teste fixa as constantes que passam sem tradução porque o macOS usa os mesmos valores (`S_IF*`, permissões, `R_OK` e afins, `SEEK_*`, `SHUT_*`, `FD_CLOEXEC`, `IPPROTO_*`, o modo de acesso de `open`).

**O que a implementação acrescenta ao ADR 0008** (para consolidar; a escolha não muda):

- Categorias que entraram, por serem as que arquivos e sockets atravessam, cada uma inteira: errno; sinalizadores de `open`, `pipe2` e `fcntl(F_SETFL/F_GETFL)`; sinalizadores `AT_*`; comandos de `fcntl`; família de endereço; tipo de socket com `SOCK_NONBLOCK`/`SOCK_CLOEXEC`; nível e opção de `getsockopt`/`setsockopt`; `MSG_*`; eventos de `poll`; sinais; `EAI_*`, `AI_*` e `NI_*`. Entraram também as que o pedido citou: o texto de `strerror`, `strsignal` e `gai_strerror` sai do hospedeiro pelo número do Android, no formato do bionic quando o hospedeiro não tem o número ("Unknown error 64"); `OsConstants.errnoName` não precisou de nada, porque procura o nome entre os campos, que têm os valores do Android.
- Pontos de passagem que o ADR não citava: `UnixCopyFile.c` (também lança `UnixException`); a família guardada em `java.net.InetAddress`, que o Java preenche com `OsConstants.AF_INET6` e o nativo lê e escreve (`NetworkUtilities.cpp` no luni, `net_util.c` no ojluni); o valor de `SO_ERROR` (errno) e de `SO_TYPE`; as dicas de `getaddrinfo`; e o `OsConstantsHolder`, cujas constantes das categorias traduzidas (`AI_*`, `EAI_*`, `F_GETLK` e afins, `NI_*`, `O_DIRECT`, `O_NOFOLLOW`) passam a ter o valor do Android, lido da tabela pelo nome (`libcore/0006` refeito).
- Regras para o que não tem equivalente: errno do macOS sem par no Linux volta como `EIO`, salvo `ENOATTR`, que volta como `ENODATA` (o que as funções de atributo estendido do Linux dão), e `EQFULL`, como `ENOBUFS`; bit de `poll` sem equivalente é descartado, como o kernel faz; `SOCK_NONBLOCK`, `SOCK_CLOEXEC` e `O_DIRECT` falham com `EINVAL`.
- Duas opções de socket que o macOS não tem e que o próprio libcore usa em todo socket: `SO_DOMAIN`, consultada a cada `accept` (`BlockGuardOs.isUnixSocket`), respondida pela família do endereço do próprio socket; e `IP_MULTICAST_ALL` desligada, pedida em todo socket de datagrama, que é o comportamento fixo do macOS (a tabela registra opção e valor; ligar falha com `ENOPROTOOPT`).
- Fica sem tradução, por o conjunto não precisar, com o lugar de cada uma quando um teste a pedir: nomes de `sysconf` (`_SC_*`, que o `OsConstantsHolder` segue preenchendo com os valores do macOS), `mmap`/`mprotect`/`madvise`/`msync` por `android.system.Os` (o `FileChannel.map` do conjunto passa pelo ojluni, que usa os valores do hospedeiro por dentro), sinalizadores de `setxattr`, pedidos de `ioctl` (`FIONREAD` do `IoBridge.available`, `SIOCGIF*`), `RLIMIT_*`, opções e estado de `waitpid`, níveis e tipos de mensagem de controle em `sendmsg`/`recvmsg`, `IFF_*` de `getifaddrs` e `ST_*` de `statvfs`. O `UnixNativeDispatcher.strerror` do ojluni ignora o argumento e usa o errno corrente, como no OpenJDK; não mudou.
- Correção: o cabeçalho e um comentário de `libcore/0005` diziam que os sinalizadores de `setxattr` chegavam com os valores do macOS; chegam com os do Android, sem tradução.

**Os demais patches.** `libcore/0009`: o `accept()` do Linux devolve o socket novo sem o `O_NONBLOCK` do socket que escuta, e o do macOS o herda; o libcore deixa o `ServerSocket` não bloqueante e lia o socket aceito com `EAGAIN`. No macOS o socket aceito sai sem `O_NONBLOCK` e `O_ASYNC`, como no Linux.

**Prazos que não matavam a VM.** O prazo de `tests/degrau-0-art-macos/rodar-conjunto-dex.sh` (alarme do `perl`) e o do `scripts/teste_vm_art.py` (`timeout` do `subprocess`) matavam só o `scripts/executar-art`, que roda o `dalvikvm` como filho: um programa travado deixava o `dalvikvm` vivo. Os dois passaram a rodar o comando num grupo de processos próprio e a matar o grupo inteiro (`executar_art` em `scripts/teste_vm_art.py`, usado também pelo teste do conjunto).

**O teste.** `scripts/teste_conjunto_dex_art.py` roda cada programa de `apps/dex-testes/programas.json` por `scripts/executar-art`, com as opções e os argumentos do manifesto e `-Xmx64m` só quando o programa não declara `-Xmx` (a coleta de lixo roda com `-Xmx256m`), e compara a saída padrão, byte a byte, com `apps/dex-testes/esperado/`. A saída esperada não mudou. O teste inteiro leva cerca de 6 s.

**Casos de violação.** Os dois casos aceitos que aplicam patch (`d0-marcador-contexto-patch` e `d0-patch-ojluni`) foram refeitos, cada um com a verificação completa numa cópia, com a árvore e o ART refeitos do zero, o crate `host` e o teste do conjunto: continuam aceitos.

**`crates/exemplo`.** O comentário dele diz que sai quando o primeiro crate real entrar; ficou, porque os casos de violação da preparação (`tests/preparacao/violacoes.sh`) o usam como o crate que não pode ter `unsafe` nem API do sistema. Tirá-lo pede mover esses casos para outro crate.

**Para a D0.7 ou para o Degrau que usar, com o motivo:**

- Resto do heap alto: endereço de encaminhamento no lock word (só coletores com cópia; o Degrau usa marcação e varredura), despejo de heap (H7) e desotimização (`quick_exception_handler.cc`, só com código compilado), por onde o conjunto não passa; e proxies (H24): o programa de reflexão chama um método de `Proxy` e passa sem o item, e não conferi por qual caminho o interpretador do Android 16 chega ao tratador de proxy, então o item fica para quando um run-test da D0.7 o exercitar.
- `ThreadCpuNanoTime` (D32): só um aviso; o conjunto não mede tempo de CPU de thread. Para a D0.7, se algum teste da lista medir.
- tzdata: o conjunto não usa fuso horário. O projeto `system/timezone` na mesma tag entra quando um teste ou o Degrau do framework precisar.
- Os nativos tirados do build na D0.4 (`EPoll`, `LinuxNativeDispatcher`, `LinuxWatchService`): o conjunto não usa `Selector` nem `WatchService` do NIO. Entram quando um teste da D0.7 ou o Degrau que usar NIO assíncrono precisar, com um provedor de seletor para o macOS.
- O ICU inicializado duas vezes (as duas cópias do ICU do hospedeiro) e o aviso de `MEMBARRIER` do tratador de falhas: só mensagens, sem efeito no conjunto.
- As categorias de constantes sem tradução, listadas acima: quando um teste ou os shims do Degrau 2 as atravessarem.
- Validação manual 3 (o mesmo conjunto no ART do apksim): segue impossível, pelo motivo de D0.3b.

### Estimativa revista depois de D0.6

Fato: a D0.6 fechou em 2026-12-19, um dia depois da D0.5, contra a estimativa de 6 a 10 dias. A queda na coleta era um ponto do inventário já conhecido, e a tradução coube num crate com uma tabela e quatro patches.

Estimativa: a D0.7 roda 28 gtests e 90 run-tests que ainda não rodaram aqui. O trabalho que ela traz e o conjunto não trouxe: compilar os gtests (googletest e o `art_gtest_main` no CMake) e montar a execução dos run-tests fora do build do AOSP, que no hospedeiro supõe o ambiente dele; depois, o que os testes exercitarem além do conjunto (proxies, NIO, tempo de CPU de thread, constantes ainda sem tradução).

| Meta | Depois de D0.5 | Agora |
|---|---|---|
| D0.6 | 6 a 10 dias | concluída |
| D0.7 | 6 a 10 dias | 6 a 10 dias: infraestrutura dos gtests e dos run-tests (3 a 5), correções que eles pedirem (3 a 5) |

O prazo do Degrau, 2027-03-12, fica a 60 dias úteis de 2026-12-21.

### D0.7

Fatos conferidos neste MacBook, salvo onde está escrito estimativa.

**Resultado.** Os 28 arquivos de gtest e os 90 run-tests da lista passam. Nos gtests, 220 casos: 215 passam sem mudança; 4 passam com a afirmação adaptada (abaixo); 1, `MemMapTest.MapAnonymousFailNullError`, é pulado pelo próprio teste em todo hospedeiro (`TEST_DISABLED_FOR_HOST`). Nenhum teste foi tirado, trocado ou marcado como falha esperada, e nenhuma saída esperada de run-test mudou.

**Como os run-tests rodam fora do build do AOSP.** `scripts/subconjunto_art.py` faz o que o `run_test_build.py` e o `default_run.py` do AOSP fazem no caso padrão, sem o resto do ambiente deles:

- compila cada teste com o `javac` do JDK 21 (`-g -Xlint:-options -implicit:none -encoding utf8 -source 1.8 -target 1.8`) contra o boot classpath de compilação dos run-tests (`art-run-test-bootclasspath`: `core-oj`, `core-libart`, `okhttp`, `bouncycastle`, `apache-xml`, as classes de `saida/art/boot-classpath/jar/`), e converte com o `d8 --min-api 26`, com esses jars como biblioteca; recompila só quando um fonte ou o boot classpath muda (`saida/testes-art/run-tests/`);
- roda `Main` com o argumento de biblioteca de teste (`arttest`) por `scripts/executar-art` (`-Xint -Xusejit:false`), com as opções do `default_run.py` no hospedeiro com `--interpreter` que servem sem imagem e sem compilador (`-XjdwpProvider:none -Xjnigreflimit:512 -Xcheck:jni -Xnorelocate -XX:DumpNativeStackOnSigQuit:false`) e `ANDROID_LOG_TAGS=*:i`;
- compara a saída padrão com `expected-stdout.txt` e a de erro com `expected-stderr.txt`, como o `run-test`, depois de tirar da de erro as linhas de log V, D, I e W (a expressão de `filter_output` do `default_run.py`, `--diff-min-log-tag E`);
- roda 6 testes ao mesmo tempo, cada um num grupo de processos próprio, morto inteiro quando vence o prazo de 600 s.

**Como os gtests rodam.** O build compila `art_libartbase_tests` com os 28 arquivos da lista, lidos pelo CMake da própria lista, o `gtest_main.cc` dos gtests do ART (sobre o executor isolado do `gtest_extras`, um processo por caso), o `CommonArtTest`, os auxiliares de teste do libartbase e o `CommonRuntimeTest` do runtime, que o `flags_test` usa (ele sobe um runtime sem imagem). No AOSP esse executável liga o `libartd` inteiro estático e não compila no darwin; aqui ele leva os objetos do `libart-runtime` do próprio build, porque o `CommonRuntimeTest` chama funções que o `libart` compila com visibilidade oculta e não exporta, e liga as demais bibliotecas dinâmicas. O executor roda cada arquivo com o filtro das suítes definidas nele e o ambiente que os testes de hospedeiro do ART esperam de uma árvore do AOSP: `ANDROID_BUILD_TOP`, `OUT_DIR`, `ANDROID_HOST_OUT` e `ANDROID_ROOT` numa raiz em `saida/testes-art/raiz`, com o boot classpath em `apex/<módulo>/javalib/` (o layout do `m art-host-tests`), e as raízes do ART, do i18n e do tzdata.

**O que a lista pediu além do conjunto DEX.**

- A saída de erro limpa. Todo run-test falhava, com a saída padrão certa, por duas linhas na saída de erro que no Linux não aparecem:
  - "libicuuc has already been initialized": o `Android.bp` põe no `libicu` do hospedeiro uma cópia inteira do `libicuuc` e do `libicui18n`. No Linux a interposição de símbolos do ELF faz o processo usar uma cópia só; no macOS cada biblioteca usa a sua, e a segunda cópia do `udata.cpp` inicializava o ICU de novo. O `libicu` passou a ligar os dois dinâmicos, como no Android (`INTEIRAS_DINAMICAS` no CMake, sem patch).
  - "no time zone files were found": não havia tzdata. Foi baixado o `system/timezone` na mesma tag, e o build monta em `saida/art/build/raiz/tzdata/` o layout do módulo `com.android.tzdata` que o hospedeiro do AOSP instala (`etc/tz/tzdata`, `tz_version`, e em `versioned/9` os `.res` do ICU e as listas de fusos); `scripts/executar-art` aponta `ANDROID_TZDATA_ROOT` para lá.
- `art/0026`: endereço pedido na janela. Um mapeamento `low_4gb` com endereço pedido dentro da janela é atendido nesse endereço; fora dela falha na hora, sem tradução implícita, como um endereço acima de 4 GiB falha no Linux. O heap passou a decodificar os endereços preferidos do espaço principal (`kPreferredAllocSpaceBegin`), que antes caíam no espaço livre seguinte por acaso (resto do item H6 do inventário).
- `art/0027`: quatro casos de `mem_map_test` com a afirmação adaptada à janela, só no macOS, decidido com o coordenador. Cada um continua testando a mesma intenção:
  - `MapAnonymousEmpty32bit`, `MapFile32Bit` e `RemapFileViewAtEnd`: a afirmação original `BaseBegin() < 4 GiB` virou "o mapeamento está dentro da janela de referências", o que as referências comprimidas alcançam no macOS.
  - `MapAnonymousExactAddr32bitHighAddr`: o original pede `low_4gb` em endereços fixos de 2 a 4 GiB e confere que recebeu o endereço pedido e que ele termina acima de 2 GiB; no macOS, os mesmos deslocamentos são pedidos dentro da janela (base mais deslocamento), e as afirmações são as mesmas sobre esses endereços.
- `art/0028`: o `CommonArtTest` inclui o `libcap` (o macOS não tem capacidades; `ScopedUnroot` recusa rodar como root) e acha a raiz da árvore por `/proc/self/cmdline` (no macOS, por `ANDROID_BUILD_TOP`). `art/0029`: `fd_file_test.cc` não compilava fora do Linux (declaração do arquivo esparso só no Linux, `pipe2`). `system/libbase/0001`: o `TEMP_FAILURE_RETRY` do libbase, que só vale no macOS, usava `decltype` e não compilava com uma atribuição como argumento; passa a usar `__typeof__`, como o bionic.
- No CMake: `googletest`, `googlemock` e `gtest_isolated` dos `Android.bp`; `-Wno-character-conversion`, aviso que o clang da Apple dá nos cabeçalhos do googletest e o do AOSP não; e `compilacao/substitutos/temp_failure_retry.h`, o `TEMP_FAILURE_RETRY` para o `gtest_extras`.

**Baixado.** Para `fontes/aosp/`, na tag `android-16.0.0_r4`, registrados em `fontes.json` e na lista da árvore preparada: `system/timezone` (`eb1eda717eca`, dados de domínio público e Unicode-3.0) e `system/testing/gtest_extras` (`bcd079a69b19`, Apache-2.0). O `external/googletest` já estava baixado.

**Tradução de constantes (acréscimos ao ADR 0008, para consolidar).**

- Os nomes `_SC_*` de `sysconf` entraram na tabela como categoria (`NomeDeSysconf`, 90 nomes, com a coluna do Android tirada dos cabeçalhos do bionic do NDK). O `OsConstantsHolder` passa a dar a eles o valor do Android (`libcore/0006` refeito) e `Linux_sysconf` traduz o nome na entrada (`libcore/0010`); `_SC_2_C_VERSION` e `_SC_AVPHYS_PAGES`, que o macOS não tem, falham com `EINVAL`. Fecha o desvio aberto no ADR: com isso, toda constante que o `OsConstantsHolder` preenche tem o valor do Android, salvo `SIGRTMIN`, que o bionic calcula em tempo de execução e o macOS não tem (-1).
- No macOS, `_SC_PAGESIZE` e `_SC_PAGE_SIZE` são o mesmo nome; a volta de um valor do hospedeiro com dois nomes do Android pode dar qualquer um deles, e o teste de ida e volta aceita isso, como já aceitava o contrário (dois valores do hospedeiro para um do Android).
- `scripts/teste_tabela_de_constantes.py`, na verificação local, confere cada uma das 363 constantes da tabela: 227 contra o bloco `static` de `OsConstants.java` de `fontes/aosp/libcore`, 134 contra os cabeçalhos do bionic do NDK para arm64 (pelo pré-processador do clang do NDK) e as 2 que só o macOS tem (`ENOATTR`, `EQFULL`) contra o errno do Linux de mesmo sentido. Conferido que ele acusa um valor trocado.

**Medições** ([`docs/medicoes/degrau-0.md`](../medicoes/degrau-0.md)): o subconjunto leva 88 s frio (run-tests compilados do zero; 3,54 núcleos de média, pico de 513 MB) e 50 s quente (2,57 núcleos, 315 MB); o conjunto DEX, 18 s pelo teste (261 MB). Na verificação local completa com `saida/` compilada, a etapa de testes unitários passou de 27 s (D0.6) para 63 s, e a verificação inteira levou 108 s; quando o ART é recompilado do zero, somam-se o build (408 s, dos quais os gtests são cerca de 4% da CPU) e o subconjunto frio. As amostras de %CPU do subconjunto frio chegaram a 803% num instante (a amostra soma todos os processos da carga, e cada `javac` e `d8` tem threads de JIT e de coleta além das de trabalho), com média de 3,54 núcleos, dentro do limite.

**Gancho de commit.** Nada da lista entra no `--rapida`: ele não compila nada, e os testes precisam do ART, do boot classpath e dos run-tests compilados; a lista inteira leva 50 s quente. Com as mudanças da D0.7, o `--rapida --indice` levou 9 s, contra 7 s antes delas (só lint e guardrails de mais arquivos).

**Do que ficou da D0.6.** Entraram, por a lista pedir: o tzdata, o ICU inicializado duas vezes e os `_SC_*`. Os proxies também passam pela lista: as anotações do `048-reflect-v8` são `Proxy` por dentro, e o teste passa sem o item H24. Seguem para o Degrau que usar, com o motivo: `ThreadCpuNanoTime` (só um aviso W, que o filtro do run-test tira, e nenhum teste da lista mede tempo de CPU de thread); `EPoll`, `LinuxNativeDispatcher` e `LinuxWatchService` (nenhum teste da lista usa `Selector` nem `WatchService`); o aviso de `MEMBARRIER` (W, sem efeito); o restante do heap alto (encaminhamento no lock word, só coletores com cópia; H7, despejo de heap; desotimização, só com código compilado); e as categorias de constantes ainda sem tradução, listadas na D0.6 (nenhum teste da lista passa por elas).

**Prazos.** Todo teste da lista roda num grupo de processos próprio, morto inteiro quando o prazo vence, como o conjunto DEX.

**Casos de violação.** Os dois casos aceitos que aplicam patch (`d0-marcador-contexto-patch` e `d0-patch-ojluni`) foram refeitos, cada um com a verificação completa numa cópia sem `saida/` (ART, boot classpath e run-tests compilados do zero, a lista inteira rodada): continuam aceitos. Cada caso levou cerca de 15 minutos.

## Fora do escopo

- JIT e compilação antecipada (AOT). Entram só se as medições do Degrau 3 pedirem.
- `framework.jar`. Aqui o boot classpath é só o necessário para o libcore.
- Qualquer janela, desenho ou entrada.
- Hospedeiro macOS x86_64.

## Testes unitários

- O código próprio deste Degrau é pequeno: scripts de build e a biblioteca nativa de teste do JNI. Os scripts têm teste que confere que a árvore de saída contém os arquivos esperados.
- Os patches no ART são verificados pelos testes do próprio ART para os módulos tocados (D0.7), não por testes novos.
- Cada programa do conjunto DEX é, na prática, um teste: marcador presente ou ausente.

## Validação

- **Automática, verificação local:** compila, executa o conjunto DEX e o subconjunto de testes do ART, compara com a saída esperada.
- **Manual:**
  1. Rodar a verificação local a partir de uma árvore limpa. Esperado: verde.
  2. Executar o conjunto DEX à mão. Esperado: todos os marcadores, código de saída 0.
  3. Rodar o mesmo conjunto no ART do apksim, onde for possível. Esperado: mesma saída; diferenças anotadas neste arquivo.
  4. Anotar tempo total e pico de memória. Esperado: valores registrados em `docs/medicoes/`, sem meta neste Degrau.

  Os comandos de 1, 2 e 4, o que se espera de cada um e quanto levam estão em [`degrau-0-conferencia-manual.md`](degrau-0-conferencia-manual.md).

## Guardrails do Degrau

- Fontes de código permitidas: AOSP e `tiann/art-darwin`. O Anzu é GPL-3.0 e não é consultado para código.
- Cada patch em `patches/art/` trata de um assunto e traz no cabeçalho o motivo e, quando vier de `art-darwin`, o commit de origem.
- Os patches não removem o suporte a Linux do código do ART: cada mudança fica atrás de condição de sistema, para não fechar a porta da entrega Linux.
- O build respeita os limites de uso da máquina definidos na preparação.

## Definição de concluído

Além da lista comum em [`qualidade.md`](../qualidade.md):

- [x] D0.0 a D0.7 concluídas, incluindo D0.2b e D0.3b.
- [x] Portão P2 decidido e registrado aqui.
- [x] ADR da forma de compilar aceito (ADR 0007, 2026-12-19; os ADRs 0008 e 0009 também).
- [x] `THIRD_PARTY.md` lista `art-darwin` com o commit usado.
- [x] O conjunto DEX passa no MacBook, conferido pelo coordenador com a saída mostrada ao dono do projeto (decisão dele de 2026-12-19).

## Riscos e saída

| Risco | Saída |
|---|---|
| O `art-darwin` não é reproduzível e está três versões atrás; pode render menos do que a decisão Q10 supôs | O inventário (D0.2) mede o que se aproveita; se for pouco, o porte parte do ART de Linux do AOSP, com o `art-darwin` só como leitura |
| Compilar o libcore fora do build do AOSP é mais difícil do que parece | D0.3b tem uma semana; a saída é usar os jars da imagem do SDK só para desenvolver, com o registro de que não podem ser redistribuídos |
| A distância entre o Android 13 e o 16 torna os patches de `art-darwin` pouco aproveitáveis | O inventário (D0.2) mostra isso na primeira semana; o portão P2 decide entre seguir com prazo revisto e o plano B |
| O sistema de build do AOSP não gera alvo para macOS e montar outro custa mais que o porte | D0.3 tem uma semana; se não fechar, vira assunto do portão P2 |
| Sem ART de Linux para comparar, um defeito do porte passa por comportamento esperado | A saída esperada é fixada por especificação da linguagem, e o ART do apksim serve de segunda opinião |
| O Critério de parada é atingido | Plano B do [ADR 0003](../adr/0003-art-portado-em-vez-de-hotspot.md): HotSpot com tradução de DEX, com revisão do [ADR 0002](../adr/0002-zero-gpl-no-runtime.md). Os serviços falsos e os shims não dependem dessa escolha |

## Registro de conclusão

| Campo | Valor |
|---|---|
| Data | 2026-12-19 |
| Commit | `363747b` (build conferido); o teste de integração `tests/degrau-0-art-macos/integracao.sh` entrou no commit de fechamento |
| Saída da verificação local | Verde em 195 s, 183 testes de script: [`evidencias/degrau-0/conferencia-2026-12-19.txt`](../../evidencias/degrau-0/conferencia-2026-12-19.txt) e [`evidencias/verificacao-local.log`](../../evidencias/verificacao-local.log) |
| Decisão do portão P2 | 2026-12-18, dono do projeto: seguir com o porte; prazo de 12 semanas (até 2027-03-12); corte se D0.5 não estiver concluída até 2027-02-12 |
| Tempo e memória do conjunto DEX no MacBook | 5,0 s e 124 MB de pico os 9 programas; subconjunto do ART frio em 87 s e 453 MB, quente em 53 s e 296 MB ([`docs/medicoes/degrau-0.md`](../medicoes/degrau-0.md)) |
| Conferência | Rodada pelo coordenador em 2026-12-19, a pedido do dono do projeto: validações 1, 2 e 4 com o resultado esperado; a 3 (ART do apksim) não é possível. Saída mostrada a ele. ADRs 0007, 0008 e 0009 aceitos por ele |
