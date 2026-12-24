# Degrau 2: biblioteca nativa pelo SoLoader

**Estado:** Concluído em 2026-12-23 (iniciado em 2026-12-22) · **Prazo:** 4 semanas · **Critério de parada:** 8 semanas · **Ordem:** depois do Degrau 1

## Objetivo

Um app que carrega uma biblioteca nativa Android arm64 pelo SoLoader funciona no macOS: a biblioteca é carregada pelo loader ELF próprio, ligada aos shims, e troca chamadas com o Java nos dois sentidos.

## Depende de

[Degrau 1](degrau-1-app-kotlin-em-janela.md) concluído.

## App do Degrau

`apps/hello-jni`: app Kotlin que usa o SoLoader (o mesmo carregador do React Native) para carregar `libhello.so` e `libhello2.so`, compiladas com o NDK para arm64 em C++ com `libc++_shared.so`. Cada função nativa exercita uma capacidade e emite um marcador:

- devolver string e número ao Java; chamar método Java a partir do nativo, inclusive pelas funções variádicas do `JNIEnv`;
- função com mais de oito argumentos;
- threads, mutex, variável de condição e armazenamento por thread;
- exceção C++ lançada e capturada entre as duas bibliotecas;
- arquivo criado, lido e listado na pasta de dados do app;
- `__android_log_print`, formatação com a família `printf`;
- leitura de um asset pelo `AAssetManager`; pixels de um `Bitmap` pelo `AndroidBitmap_lockPixels`;
- `dlopen` e `dlsym` da segunda biblioteca;
- tamanho de página, relógios, número aleatório do sistema.

## Contexto

- A Sonda mostrou o apksim morrendo aqui: o SoLoader procura `libdl.so` por nome em `/system/lib64` e não acha. Qualquer app React Native passa por esse ponto.
- `aglose/apksim` (Apache-2.0) tem loader ELF, shim de bionic para macOS e ponte de convenção de chamada. É o ponto de partida, a incorporar com registro de origem.
- As diferenças de ABI estão em [`arquitetura.md`](../arquitetura.md).
- As bibliotecas do Orca Mobile importam 259 símbolos de `libc`, 56 de `libm`, 6 de `libdl`, 4 de `liblog`, 16 de `libandroid` e 3 de `libjnigraphics`. O [levantamento](../pesquisa/orca-mobile-superficie-android-completo.md) traz as contagens e os nomes de `libdl`, `liblog`, `libandroid` e `libjnigraphics`; os nomes de `libc` e `libm` ainda precisam ser extraídos do APK. Essa lista é a meta de cobertura dos shims.
- `dl_iterate_phdr` é importado por 26 das 31 bibliotecas, para localizar as tabelas de exceção. Seis símbolos de `libandroid` são de `ANativeWindow` e só são usados pelas bibliotecas de câmera, que ficam fora da Primeira entrega.

## Metas

| Meta | Resultado | Verificação |
|---|---|---|
| D2.0 | Lista de símbolos importados pelas bibliotecas arm64 do Orca Mobile, por biblioteca de sistema, extraída do APK por script versionado | A lista fica em `tests/` como arquivo de referência; as contagens batem com o levantamento |
| D2.1 | Loader ELF: lê, mapeia em páginas de 16 KB, aplica relocações, resolve símbolos, segue dependências, roda inicializadores | Testes unitários com bibliotecas de teste; `libhello.so` carrega e uma função simples devolve o valor esperado |
| D2.2 | Código carregado executa sob hardened runtime, em memória `MAP_JIT` | O teste roda com o binário assinado com hardened runtime e as exceções de memória executável |
| D2.3 | Tabelas de exceção registradas: exceção C++ atravessa bibliotecas carregadas | Marcador da exceção capturada |
| D2.4 | Shims de `libc` e `libm` com tradução de ABI para todos os símbolos da lista do Orca Mobile | Teste de conformidade por função; nenhuma da lista ausente |
| D2.5 | Pontes de convenção de chamada: funções variádicas e funções com mais de oito argumentos, nos dois sentidos | Marcadores de `printf`, das funções variádicas do `JNIEnv` e da função de muitos argumentos |
| D2.6 | Shims de `libdl`, `liblog`, `libandroid` e `libjnigraphics`; as funções de `ANativeWindow` existem e falham com erro e log | Marcadores de `dlopen`, log, asset e bitmap |
| D2.7 | Função `syscall` da libc: números usados pelas bibliotecas do Orca Mobile levantados e atendidos; os demais falham com erro e log | Tabela dos números neste arquivo; teste unitário por número atendido |
| D2.8 | Fachada de `/system/lib64`: arquivos ELF com os nomes que o SoLoader procura; `System.loadLibrary` chega ao loader próprio | O app carrega as duas bibliotecas pelo SoLoader, sem alteração no SoLoader |
| D2.9 | Teste de App Sandbox: o mesmo app sob App Sandbox | Resultado registrado neste arquivo; entrada do portão P3. **Feito em 2026-12-22**, com o `hello-kotlin` e o `hello-jni` ([resultado](#d29-app-sandbox)) |

D2.0 vem primeiro. D2.1 a D2.3 formam o loader. D2.4 a D2.7 podem andar em paralelo depois de D2.1. D2.8 depende de D2.1.

## Estado das metas do loader

As metas do Degrau foram divididas entre três frentes em 2026-12-22. Esta seção é da frente Loader.

| Meta | Estado | Evidência |
|---|---|---|
| D2.1 | Pronta | `crates/loader` (`elf.rs`, `modulo.rs`, `carregador.rs`); testes com bibliotecas compiladas pelo NDK em `crates/loader/tests/bibliotecas/carga.rs`; [descobertas](#o-loader) |
| D2.2 | Pronta | `crates/host/src/imagem.rs` e `crates/loader/tests/hardened_runtime.rs`; [ADR 0016](../adr/0016-memoria-do-codigo-carregado.md), aceito |
| D2.3 | Pronta | `crates/loader/tests/bibliotecas/cpp.rs`: a exceção lançada numa biblioteca e capturada em outra, pelo tipo e pela base, em quatro threads ao mesmo tempo |
| D2.5, a parte da JNI | Pronta | `ponte.rs`, `jni.rs` e `trampolim.rs`; `crates/loader/tests/bibliotecas/jni.rs`; [ADR 0017](../adr/0017-ponte-jni-pela-native-bridge.md), aceito |
| D2.6, a `libdl` | Pronta | `crates/loader/src/libdl.rs` |
| D2.8 | Pronta | `crates/loader/src/fachada_elf.rs`, o Instalador e a fachada; `patches/art/0033` e `patches/libcore/0033`; `scripts/teste_bibliotecas_de_sistema.py`; o `hello-jni` pelo SoLoader em `tests/degrau-2-biblioteca-nativa/integracao.sh`; [ADR 0018](../adr/0018-nomes-e-arquivos-das-bibliotecas-nativas.md), aceito |

## Estado das metas dos shims

Da frente Shims. O desenho dos shims está no [ADR 0019](../adr/0019-shims-de-bionic-em-duas-camadas.md), aceito.

| Meta | Estado | Evidência |
|---|---|---|
| D2.0 | Pronta | `scripts/listar-simbolos-do-orca` gera [`simbolos-do-orca-mobile.txt`](../../tests/degrau-2-biblioteca-nativa/simbolos-do-orca-mobile.txt); `scripts/teste_superficie_do_orca.py` confere as contagens do levantamento |
| D2.4 | Pronta | `crates/shims`, com teste por função; `scripts/cobertura-dos-shims`: 100% das listas do Orca Mobile e do `hello-jni`; a conformidade em `crates/shims/tests/conformidade.rs`, 72 casos, que prova que cada função da lista foi chamada |
| D2.5, as funções variádicas da `libc` | Pronta | `crates/shims/src/variadicas.rs`; a família `printf` na conformidade e em "log e formatação" do `hello-jni` |
| D2.6, a `liblog`, a `libandroid` e a `libjnigraphics` | Pronta | `crates/shims` e a cola em `glue/jni/ligacoes.cpp`; o log, o asset e os pixels de um `Bitmap`, lidos e escritos, no `hello-jni`; as funções de `ANativeWindow` falham com o nome no log |
| D2.7 | Pronta | A tabela abaixo; `scripts/pontos_de_chamada.py` gera [`pontos-de-chamada-do-orca-mobile.txt`](../../tests/degrau-2-biblioteca-nativa/pontos-de-chamada-do-orca-mobile.txt); testes por número em `crates/shims/src/chamadas/testes.rs` |

**Os números de `syscall` do Orca Mobile** (D2.7), por análise estática das 31 bibliotecas da versão 0.0.78:

| Número | Chamada | Quem usa | No shim |
|---|---|---|---|
| 98 | `futex` | `libc++_shared`, `libbarhopper_v3` | Esperar, com prazo relativo ou absoluto e com máscara, e acordar, com a conta exata de quem acordou, numa fila por endereço sobre a espera do hospedeiro |
| 135 | `rt_sigprocmask` | A `libc++` da NDK 30 (`hello-jni`), no desenrolador de pilha do C++; o Orca Mobile não | A máscara da thread; a operação inválida com que o desenrolador pergunta se um endereço pode ser lido dá `EFAULT` ou `EINVAL` |
| 168 | `getcpu` | `libbarhopper_v3` | A CPU em que a thread está |
| 178 | `gettid` | 4 bibliotecas | O mesmo número da função `gettid` |
| 270 | `process_vm_readv` | 26 bibliotecas, no desenrolador de pilha do C++ | Lê só o próprio processo; endereço inválido dá `EFAULT`, sem derrubar o processo |
| 278 | `getrandom` | `libsodium` | Bytes aleatórios do sistema |

Qualquer outro número falha com `ENOSYS` e uma linha no log. A mesma análise cobre `getauxval`, `sysconf`, `prctl`, `ioctl`, `madvise`, `mmap` e as propriedades do sistema.

**Os pixels de um `Bitmap` são RGBA, como no Android.** O Skia usa BGRA no macOS, e o vermelho e o azul saíam trocados no que uma biblioteca escrevia e no que o Java copiava de um `Bitmap`. O build põe o Skia em RGBA, e a janela acompanha ([ADR 0015](../adr/0015-camada-da-janela-e-superficie-do-runtime.md)). A resposta ao clique, à tecla e ao redimensionamento mudou no máximo 4,8%, dentro da variação entre execuções ([medição](../../evidencias/degrau-2/cores-em-rgba-medicao.txt)).

**Os valores esperados não foram medidos num Android.** Vêm do código do bionic e da documentação, porque o projeto não usa emulador nem aparelho.

## Descobertas do loader

### O loader

Fatos conferidos em 2026-12-22 nas 31 bibliotecas arm64 do Orca Mobile 0.0.78, salvo onde está escrito outra coisa.

- **Relocações empacotadas.** A `libexpo-modules-v2.so` usa `DT_ANDROID_RELA`, o formato compacto do Android. O levantamento contava só as tabelas `DT_RELA` e `DT_JMPREL` e não a citava. O loader atende o formato; os demais (`DT_RELR` entre eles) continuam recusados pelo nome.
- **Canário de pilha.** 30 das 31 bibliotecas o leem por `tpidr_el0`; a exceção é a `libc++_shared.so`. São 19.330 leituras, e todas são do canário. Duas, na `libbarhopper_v3.so`, estão em trechos que o compilador extraiu para uma função à parte, com a carga do valor longe da leitura do registrador.
- **Registradores do sistema.** 27 bibliotecas leem `ID_AA64*_EL1` na inicialização, só se o `getauxval` anuncia `HWCAP_CPUID`. O macOS não deixa ler esses registradores, e por isso o shim não anuncia.
- **As 31 ligam.** Com a lista de símbolos da D2.0 como tabela e sem rodar inicializadores, todas montam e ligam, em cerca de 40 ms no total.
- **Símbolo da `libc++_shared.so` do NDK 30 fora da lista.** Ela importa `setbuf`, que a do Orca (NDK 27) não importa.
- **As 31 carregam num processo do Runtime, com o `JNI_OnLoad`.** O APK oficial, instalado pelo Instalador, tem as 31 bibliotecas carregadas uma por uma, com as dependências antes, com hardened runtime e o CheckJNI do ART ligado (`scripts/teste_bibliotecas_do_orca.py`, 2026-12-22). 16 delas têm `JNI_OnLoad`. Nenhuma pediu correção no loader ou na ponte JNI. Fora da VM, as 31 carregam e iniciam em 29 ms.
- **A `libexpo-modules-v2.so` só carrega pelo código do app.** O `JNI_OnLoad` dela procura classes cujo inicializador pede a `libexpo-kolibri.so`, que não vem no APK. O app evita o pedido ao carregá-la por `ExpoModulesV2.load()`. Um `System.load` direto encerra o processo.
- **Bibliotecas fundidas do React Native.** O SoLoader do app chama o `JNI_OnLoad` de cada biblioteca que foi fundida na `libreactnative.so` ou na `libhermestooling.so` por um método nativo `lib<nome>_so`. As duas registram esses métodos no próprio `JNI_OnLoad`. `jsinspector` e `mapbufferjni` estão no mapeamento Java e não nas bibliotecas, e pedi-las falha com `UnsatisfiedLinkError`.
- **Funções `_chk` fora da lista.** O build do NDK define `_FORTIFY_SOURCE=2`, e o que a `libc` precisa exportar por causa disso depende do que o app chama. O `hello-jni` pedia `__read_chk`, que nenhuma biblioteca do Orca importa. Os shims passaram a atendê-la, e ele é compilado com a opção. Outra função `_chk` fora da lista para o carregamento de um app, com o nome dela na mensagem, e entra quando um app pedir.
- **Inteiros menores que 32 bits.** O código do Android não os estende ao chamar uma função, e o do macOS conta com isso. A ponte estende os da JNI; nos shims, a regra é receber 32 bits e truncar.

- **Grupo e permanência como no Android.** A biblioteca aberta com `RTLD_GLOBAL` não sai da memória; o `DF_1_NODELETE` só vale na que foi aberta, e não numa dependência. As [revisões do loader e dos shims](../../evidencias/degrau-2/revisao-loader-e-shims.md) têm o resto e os limites: versões de símbolo ignoradas, e exceção de C++ que não atravessa função do hospedeiro.

### D2.9: App Sandbox

Rodado em 2026-12-22 com o `hello-kotlin` e o `hello-jni`, por `tests/degrau-2-biblioteca-nativa/sandbox/experimento.sh` ([relatório](../pesquisa/sandbox-no-macos.md)). Os dois apps inteiros, com as 12 capacidades nativas do segundo, rodam sob App Sandbox e sob um perfil próprio, com hardened runtime. App Sandbox só serve com exceções na assinatura de cada Lançador: as pastas do Runtime e da Instalação e, para o CEF, regra de sandbox escrita à mão. O dono do projeto escolheu o perfil próprio no portão P3 ([ADR 0029](../adr/0029-sandbox-por-perfil-proprio-na-inicializacao.md)).

Para a D2.2: o macOS recusa mapear o texto de uma `.so` direto do arquivo com permissão de execução, e memória anônima trocada para executável mata o processo com hardened runtime. `MAP_JIT` funciona só com o direito `allow-jit`, também sob as duas sandboxes.

## Fora do escopo

- Símbolos que nenhuma biblioteca do Orca Mobile importa.
- Bibliotecas x86_64 e tradução entre arquiteturas.
- APIs gráficas nativas: EGL, GLES, Vulkan. As bibliotecas do Orca Mobile não usam.
- Áudio nativo.
- Chamada direta ao kernel sem passar pela libc.

## Testes unitários

- Loader: cabeçalhos válidos e inválidos, cada tipo de relocação, tabela de símbolos, ordem de dependências e de inicializadores, biblioteca ausente, símbolo ausente (falha citando o nome), alinhamento diferente de 16 KB.
- Shims: por tabela, um caso por função com diferença de ABI: layout de `stat` e `dirent`, tipos de `pthread`, valores de `errno`, flags de `open` e `mmap`, sinais.
- Pontes de chamada: cada combinação de tipos de argumento variádico, e nove ou mais argumentos inteiros e de ponto flutuante.
- `syscall`: número atendido, número recusado.
- Fachada: cada nome que o SoLoader procura existe e é um ELF válido para ele.
- Conformidade: uma biblioteca ELF de teste percorre todas as funções implementadas.

## Validação

- **Automática, verificação local:** instala e executa `apps/hello-jni` duas vezes, sem janela e com a janela de teste, e confere todos os marcadores. As duas rodam sob hardened runtime e sob o perfil de sandbox próprio, que o portão P3 pôs no lugar do App Sandbox; o App Sandbox foi conferido no [experimento da D2.9](#d29-app-sandbox).
- **Manual:**
  1. Instalar e executar o app. Esperado: a tela lista cada capacidade com "ok".
  2. Abrir a pasta de dados da Instalação. Esperado: o arquivo criado pelo código nativo está lá, e em nenhum outro lugar.
  3. Fechar. Esperado: nenhum processo do Runtime.

## Guardrails do Degrau

- Código de `aglose/apksim` entra em `third_party/` com commit e licença; o que for adaptado diz de onde veio.
- Nada de `bionic_translation` nem de libhybris.
- Símbolo não implementado faz o carregamento falhar com o nome do símbolo. Não existe função vazia.
- O loader recusa caminho fora da Instalação e da fachada de sistema.
- Toda função `unsafe` tem comentário com a condição que a torna segura.

## Definição de concluído

Além da lista comum em [`qualidade.md`](../qualidade.md):

- [x] D2.0 a D2.9 concluídas.
- [x] A lista de D2.0 está 100% coberta pelos shims, conferida por script que compara a lista com o que os shims exportam.
- [x] Tabela de números de `syscall` neste arquivo.
- [x] Portão P3 decidido, com ADR se a escolha for perfil de sandbox próprio.
- [x] Roteiro manual executado, os cinco passos com o resultado esperado. Quem roda é o coordenador, por decisão do dono do projeto de 2026-12-19.

## Riscos e saída

| Risco | Saída |
|---|---|
| O código de `aglose/apksim` cobre só o que o autor testou | É ponto de partida; a cobertura vem da lista de símbolos do Orca Mobile |
| O SoLoader exige mais do que nomes de arquivo na fachada | Ler o que ele confere e atender; a meta é não alterar o SoLoader, porque ele vem dentro do APK |
| App Sandbox bloqueia memória executável ou a leitura da Instalação | Perfil de sandbox próprio aplicado na inicialização (decisão Q30), registrado em ADR |
| Alguma biblioteca do Orca Mobile depende de comportamento do kernel Linux pela função `syscall` | Atender caso a caso; se for inviável, registrar e levar ao dono do projeto |

## Registro de conclusão

| Campo | Valor |
|---|---|
| Data | 2026-12-23 |
| Commit | `8ace7bf` (conferência) e `b580c16` (as correções das duas revisões); este registro entrou no commit de fechamento |
| Saída da verificação local | Verde três vezes seguidas, a partir do conserto das matrizes do ART (`0382d30`), com a integração do Degrau em cada uma: [1](../../evidencias/degrau-2/fechamento-1-verificacao-local.log), [2](../../evidencias/degrau-2/fechamento-2-verificacao-local.log) e [3](../../evidencias/degrau-2/fechamento-3-verificacao-local.log) |
| Resultado do teste de App Sandbox | O `hello-kotlin` e o `hello-jni` rodam inteiros sob App Sandbox e sob o perfil próprio, com hardened runtime ([resultado](#d29-app-sandbox)) |
| Decisão do portão P3 | Perfil de sandbox próprio, pelo dono do projeto em 2026-12-22 ([ADR 0029](../adr/0029-sandbox-por-perfil-proprio-na-inicializacao.md)) |
| Conferência | Rodada pelo coordenador em 2026-12-23 no commit 8ace7bf, na janela de teste, sem tomar o foco: os cinco passos com o resultado esperado, com o app encerrado por sinal e não pelo botão da janela. Repetida sem janela em b580c16, depois das correções: 14 de 14 capacidades. ADRs 0016 a 0019 aceitos pelo dono do projeto no mesmo dia. Saída: [`evidencias/degrau-2/conferencia-2026-12-23.txt`](../../evidencias/degrau-2/conferencia-2026-12-23.txt) |
