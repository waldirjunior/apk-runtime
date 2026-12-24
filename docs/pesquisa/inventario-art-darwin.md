# Inventário do porte do ART para macOS arm64

Data: 2026-12-18. Meta D0.2 do [Degrau 0](../roadmap/degrau-0-art-macos.md) e entrada do portão P2. Compara o `tiann/art-darwin` com a árvore do Android 16 baixada em `fontes/aosp/` (`android-16.0.0_r4`, commits em `fontes.json`) e lista o que falta para o ART compilar e iniciar no macOS arm64 em modo interpretador.

Legenda: **[F]** fato conferido no código, em experimento neste MacBook ou em arquivo baixado, com a referência; **[E]** estimativa ou julgamento. Nenhum código do ART foi compilado: isso é D0.3 em diante.

## Resumo

- **[F]** O `art-darwin` (commit `763fab2da2e8`, Apache-2.0) é um porte do ART do Android 13 r84 em três patches sobre os fontes do AOSP (61 arquivos tocados, 168 trechos), 13 arquivos novos de plataforma e de teste e um build próprio em CMake. Os fontes e os dados que ele usa chegam por arquivos privados; o repositório não reproduz o build sozinho.
- **[F]** O macOS arm64 não deixa mapear memória abaixo de 4 GiB, e um executável com `__PAGEZERO` menor que 4 GiB é morto pelo sistema ao iniciar. O ART guarda referências a objetos em 32 bits e espera o heap abaixo de 4 GiB. A mudança de "heap alto" do `art-darwin` (referências relativas a uma base, dentro de uma janela de 4 GiB acima do limite) é obrigatória, não opcional.
- **[F]** Dos 61 arquivos tocados pelos patches, 31 aplicam mecanicamente sobre o Android 16 (`git apply --check`, 6 deles só com uma linha de contexto). **[E]** Pela leitura de cada item, os 76 itens do `art-darwin` se dividem em **34 que aplicam**, **29 que precisam de adaptação** e **13 obsoletos**.
- **[F]** O Android 16 já traz três coisas que reduzem o porte em relação ao Android 13: build com página de tamanho variável (`ART_PAGE_SIZE_AGNOSTIC`), um modo restrito (`ART_USE_RESTRICTED_MODE`) que roda só o interpretador `switch`, sem nterp, sem verificações implícitas por sinal e com coleta por marcação e varredura, e a conversão de referência para registrador centralizada em `StackReference`/`PtrCompression`.
- **[F]** As Command Line Tools bastam para o que o porte precisa no macOS: compilador, SDK com os cabeçalhos usados pelo `art-darwin`, montador arm64 Mach-O e `codesign`. O Xcode só entra no alvo de Simulador do `art-darwin`, fora do escopo.
- **[E]** D0.3 a D0.7 somam de 43 a 65 dias de trabalho, contra as 4 semanas do Degrau. **Recomendação: seguir com o porte e prazo revisto para 12 semanas**, com um ponto de corte em D0.5 (a VM imprime uma linha) até a semana 8; se não chegar lá, o plano B.

## Método

| Passo | Como | Evidência |
|---|---|---|
| Baixar o `art-darwin` | `scripts/baixar-repositorios`, clone completo fixado no commit `763fab2da2e8609485bc877d2f5c88183a5e1b79`, registrado em `fontes.json` (seção `repositorios`) e conferido pela verificação local | `fontes.json`; casos `g2-repositorio-commit` e `g2-repositorio-download` |
| Aplicação mecânica | `tests/degrau-0-art-macos/inventario-art-darwin.sh`: separa cada patch por arquivo, na ordem de `sources.lock.json`, e roda `git apply --check` no projeto do Android 16, com contexto inteiro e depois com uma linha | [`evidencias/degrau-0/inventario/aplicacao-dos-patches.txt`](../../evidencias/degrau-0/inventario/aplicacao-dos-patches.txt) |
| Classificação | Leitura de cada trecho e do código correspondente no Android 16 | Tabela abaixo |
| Fatos do hospedeiro | `tests/degrau-0-art-macos/experimentos-do-hospedeiro.sh`: programas mínimos em C, C++ e montagem, sem código do ART | [`evidencias/degrau-0/inventario/experimentos-do-hospedeiro.txt`](../../evidencias/degrau-0/inventario/experimentos-do-hospedeiro.txt) |
| Pontos de atenção | Busca no código do Android 16 (`art/runtime`, `libartbase`, `libdexfile`, `libnativebridge`, `libnativeloader`, `sigchainlib`, `libartpalette`, `openjdkjvm`, `libelffile`, `libprofile`), sem testes | Contagens na seção "O que falta" |

O Anzu (GPL-3.0) não foi consultado. O `art-darwin` foi lido; nada dele foi copiado para o repositório.

## O que é o `art-darwin`

**[F]**, lido em `README.md`, `docs/` e `sources.lock.json` do repositório:

- Alvo: ART do Android 13 r84, só interpretador `switch`, sem JIT nem AOT, sem imagem de boot, uma VM por processo, coletor SemiSpace (`-Xgc:SS`) sem read barrier. Roda em macOS arm64 e no Simulador de iOS arm64.
- Heap: uma janela de até 4 GiB acima de 4 GiB; referência é `uint32_t(ponteiro - base)`, 0 é nulo, a primeira página da janela nunca recebe objeto.
- Patches, aplicados nessa ordem: `highheap/0001-initial-v1.patch` (23 arquivos, 60 trechos) e `highheap/0002-probe-v2.patch` (4 arquivos, 6 trechos), escritos por outra pessoa em Linux; `darwin/0001-platform-and-abi.patch` (34 arquivos, 102 trechos).
- Arquivos novos em `src/`: espera tipo futex, quadro de chamada nativa na ABI da Apple, tratador de falhas arm64, constantes de `OsConstants`, cabeçalhos de compatibilidade, substitutos de `palette`, `exec_utils` e `odr_statslog`, JNI do ojluni sem implementação em Darwin, e o programa de prova.
- Build: CMake e Ninja; `tools/build/blueprint.py` lê as listas de fontes dos `Android.bp`; `prepare_apple_asm.py` converte a montagem para Mach-O; `prepare_elf_headers.py` gera cabeçalhos ELF.
- O `STATUS.md` afirma que a suíte Java e JNI dele passou em macOS arm64 com o heap acima de 4 GiB e coleta movendo objetos. Isso é afirmação do repositório, não conferida aqui: o build depende de arquivos privados.

## Classificação

Classes: **aplica** (a mudança ainda é necessária e entra como está, ou com contexto reduzido conferido à mão); **adaptação** (a necessidade continua, o código do Android 16 mudou e a mudança precisa ser reescrita); **obsoleta** (o Android 16 já resolve, ou o código não existe mais). A coluna "Mecânico" é o resultado de `git apply --check`. Esforço em dias de trabalho, **[E]**.

### Patch `highheap/0001-initial-v1.patch`

| Item | Arquivo | Trechos | Mecânico | Classe | Motivo | Esforço |
|---|---|---|---|---|---|---|
| H1 | `libartbase/base/heap_reference.h` (novo) | 1 | arquivo novo | adaptação | Codificação base+deslocamento das referências; ligar a `gPageSize` do Android 16 | 1,0 |
| H2 | `libartbase/base/mem_map.cc` | 17 | não aplica | adaptação | A janela de 4 GiB e o alocador dentro dela continuam necessários; os trechos de `kPageSize` ficaram obsoletos com `gPageSize` | 3,0 |
| H3 | `libartbase/base/mem_map.h` | 1 | aplica | aplica | Declarações da janela | 0,1 |
| H4 | `runtime/class_table-inl.h` | 1 | aplica | aplica | `TableSlot` guarda a classe em 32 bits | 0,1 |
| H5 | `runtime/dex/dex_file_annotations.cc` | 2 | não aplica | obsoleta | O Android 16 usa `InvokeStatic<'L','L','L'>`, que passa por `StackReference` | 0 |
| H6 | `runtime/gc/heap.cc` | 3 | não aplica | adaptação | Tabela de cartões e endereço pedido para o espaço principal precisam partir da base da janela | 1,0 |
| H7 | `runtime/hprof/hprof.cc` | 4 | aplica | aplica | Identificadores de objeto no despejo de heap | 0,2 |
| H8 | `runtime/interpreter/interpreter.cc` | 1 | aplica | aplica | `ObjArg` | 0,1 |
| H9 | `runtime/interpreter/interpreter_common.cc` | 2 | aplica | aplica | Comparação de registrador com referência | 0,1 |
| H10 | `runtime/interpreter/unstarted_runtime.cc` | 10 | não aplica | adaptação | Mesmas conversões, em linhas e assinaturas novas; o runtime "não iniciado" roda na inicialização sem imagem | 0,5 |
| H11 | `runtime/lock_word-inl.h` | 1 | aplica | aplica | Endereço de encaminhamento no lock word | 0,1 |
| H12 | `runtime/lock_word.h` | 2 | aplica | aplica | Idem | 0,1 |
| H13 | `runtime/method_handles.cc` | 1 | não aplica | adaptação | O trecho antigo virou chamada tipada; há um ponto novo com a mesma conversão (`src_value == reinterpret_cast<uintptr_t>(o.Ptr())`) | 0,3 |
| H14 | `runtime/mirror/method_handles_lookup.cc` | 1 | não aplica | obsoleta | Usa `InvokeFinal<'L','L','L'>` | 0 |
| H15 | `runtime/mirror/object_reference.h` | 2 | não aplica | adaptação | `PtrCompression` é o ponto central da compressão; no Android 16 usa `reinterpret_cast32` | 0,5 |
| H16 | `runtime/monitor.cc` | 1 | não aplica | adaptação | `VisitLocks` ainda converte o registrador direto para ponteiro | 0,2 |
| H17 | `runtime/native/java_lang_Class.cc` | 1 | aplica | aplica | Argumento do construtor em `newInstance` | 0,1 |
| H18 | `runtime/native/java_lang_reflect_Executable.cc` | 1 | não aplica | obsoleta | O Android 16 não monta mais o vetor de argumentos à mão | 0 |
| H19 | `runtime/obj_ptr-inl.h` | 1 | aplica | aplica | Envenenamento de `ObjPtr` em depuração | 0,1 |
| H20 | `runtime/obj_ptr.h` | 2 | aplica | aplica | Idem | 0,1 |
| H21 | `runtime/quick_exception_handler.cc` | 1 | aplica | aplica | Desotimização | 0,1 |
| H22 | `runtime/stack.cc` | 3 | aplica | aplica | Leitura e escrita de registrador de referência | 0,2 |
| H23 | `runtime/string_builder_append.cc` | 1 | aplica | aplica | Argumento `String` | 0,1 |

### Patch `highheap/0002-probe-v2.patch`

| Item | Arquivo | Trechos | Mecânico | Classe | Motivo | Esforço |
|---|---|---|---|---|---|---|
| H24 | `runtime/entrypoints/quick/quick_trampoline_entrypoints.cc` | 1 | aplica | aplica | O receptor de método de proxy chega como referência comprimida; proxies passam pelo stub mesmo no interpretador | 0,2 |
| H25 | `runtime/gc/space/space.cc` | 2 | aplica | aplica | Bitmaps de objetos grandes cobrindo a janela | 0,2 |
| H26 | `runtime/native_stack_dump.cc` | 2 | não aplica | obsoleta | `PcIsWithinQuickCode` não existe mais | 0 |
| H27 | `runtime/runtime.cc` | 1 | só com 1 linha de contexto | aplica | Página sentinela fora do "low 4 GiB" quando há janela | 0,1 |

### Patch `darwin/0001-platform-and-abi.patch`

| Item | Arquivo | Trechos | Mecânico | Classe | Motivo | Esforço |
|---|---|---|---|---|---|---|
| D1 | `art/libartbase/base/globals.h` | 1 | não aplica | adaptação | O Android 16 tem `ART_PAGE_SIZE_AGNOSTIC`, mas `GetPageSizeSlow()` só consulta `sysconf` em Linux e devolve 4096 nos demais | 0,3 |
| D2 | `art/libartbase/base/stl_util.h` | 1 | não aplica | obsoleta | `Filter` foi reescrito com `FilterT` | 0 |
| D3 | `art/libartbase/base/endian_utils.h` | 1 | aplica | aplica | `endian.h` não existe no macOS | 0,1 |
| D4 | `art/libprofile/profile/profile_compilation_info.cc` | 2 | aplica | aplica | `lseek64` não existe no macOS | 0,1 |
| D5 | `art/runtime/signal_set.h` | 1 | só com 1 linha de contexto | aplica | `sigset64_t` | 0,1 |
| D6 | `art/runtime/base/mutex.h` | 1 | aplica | aplica | Liga `ART_USE_FUTEXES` no macOS | 0,1 |
| D7 | `art/runtime/base/mutex-inl.h` | 2 | não aplica | adaptação | Troca `syscall(SYS_futex)` pela espera própria | 0,2 |
| D8 | `art/runtime/thread.cc` | 3 | não aplica | adaptação | Tempo de CPU por thread: no Android 16 está em `GetCpuNanoTime`, com `UNIMPLEMENTED` fora de Linux | 0,5 |
| D9 | `art/runtime/thread_list.cc` | 1 | não aplica | adaptação | Include da espera tipo futex | 0,2 |
| D10 | `art/runtime/arch/arm64/context_arm64.h` | 1 | aplica | aplica | `uint64_t` e `uintptr_t` são tipos distintos na Apple | 0,1 |
| D11 | `art/runtime/arch/arm64/context_arm64.cc` | 2 | só com 1 linha de contexto | aplica | Idem | 0,1 |
| D12 | `art/runtime/jit/jit.cc` | 8 | não aplica | adaptação | O JIT usa `mremap`, `memfd_create` e `/proc/self/pagemap`; sai do build ou fica atrás de condição | 0,5 |
| D13 | `art/runtime/monitor_pool.h` | 1 | não aplica | obsoleta | O Android 16 já fixa `kChunkSize = 4096`, independente da página | 0 |
| D14 | `art/runtime/entrypoints/quick/quick_alloc_entrypoints.cc` | 2 | aplica | aplica | Gera os pontos de entrada de alocação em Apple arm64 | 0,1 |
| D15 | `art/runtime/entrypoints/quick/quick_trampoline_entrypoints.cc` | 7 | não aplica | adaptação | ABI da Apple para chamada JNI: argumentos na pilha com largura natural; a máquina de estados do quadro nativo precisa da variante Apple **Resolvido** no commit `6dfd653` (Degrau B, B.6; `patches/art/0031`), com o programa `AbiJni` do conjunto DEX | 2,0 |
| D16 | `art/runtime/arch/arm64/instruction_set_features_arm64.cc` | 2 | aplica | aplica | Recursos da CPU por `sysctlbyname` | 0,2 |
| D17 | `art/runtime/interpreter/mterp/nterp.cc` | 3 | não aplica | adaptação | Com nterp fora, `ExecuteNterpImpl` e `EndExecuteNterpImpl` precisam existir sem a montagem gerada | 0,5 |
| D18 | `art/runtime/nterp_helpers.cc` | 1 | aplica | aplica | Idem | 0,1 |
| D19 | `art/runtime/native_stack_dump.cc` | 2 | não aplica | adaptação | Pilha nativa por `backtrace()`; o Android 16 mudou as assinaturas e deixa o caso Apple vazio | 0,3 |
| D20 | `art/sigchainlib/sigchain.cc` | 4 | não aplica | obsoleta | O Android 16 compila `sigchain_fake.cc` no darwin e já trata `SA_RESTORER` ausente; encadeamento real de sinais só importa com bibliotecas nativas de app (Degrau 2) | 0 |
| D21 | `system/core/libutils/include/utils/RWLock.h` | 1 | projeto não baixado | obsoleta | O `libart` do Android 16 só usa `libutils` no alvo Android | 0 |
| D22 | `system/unwinding/libbacktrace/BacktraceMap.cpp` | 2 | arquivo ausente | obsoleta | `libbacktrace` foi removido | 0 |
| D23 | `external/zlib/zutil.h` | 1 | não aplica | obsoleta | O `zutil.h` do Android 16 só testa `MACOS`, não `TARGET_OS_MAC` | 0 |
| D24 | `art/openjdkjvm/OpenjdkJvm.cc` | 1 | não aplica | obsoleta | Já inclui `assert.h` | 0 |
| D25 | `libcore/luni/src/main/native/Portability.h` | 1 | aplica | aplica | `sys/sendfile.h` não existe no macOS | 0,1 |
| D26 | `libcore/luni/src/main/native/AsynchronousCloseMonitor.cpp` | 1 | só com 1 linha de contexto | aplica | Sinal de interrupção de E/S: macOS não tem sinais de tempo real | 0,2 |
| D27 | `libcore/ojluni/src/main/native/linux_close.cpp` | 1 | não aplica | adaptação | Mesmo sinal, código mudou. Patch em `patches/libcore/`, sob a exceção do ojluni | 0,3 |
| D28 | `libcore/ojluni/src/main/native/UNIXProcess_md.c` | 3 | aplica | aplica | Criação de processo lança exceção explícita. Patch do ojluni | 0,2 |
| D29 | `libcore/ojluni/src/main/native/FileDescriptor_md.c` | 1 | só com 1 linha de contexto | aplica | Detecção de socket sem `SO_DOMAIN`. Patch do ojluni | 0,1 |
| D30 | `libcore/luni/src/main/native/libcore_io_Linux.cpp` | 34 | não aplica | adaptação | Chamadas de Linux (`xattr`, `capget`, `prctl`, `sendfile`, `splice`, `fallocate`, sockets de pacote e netlink): equivalente Darwin ou exceção explícita | 3,0 |
| D31 | `libcore/luni/src/main/native/android_system_OsConstants.cpp` | 2 | arquivo ausente | adaptação | Virou `android_system_OsConstantsHolder.cpp` | 1,0 |
| D32 | `art/libartbase/base/time_utils.cc` | 6 | só com 1 linha de contexto | aplica | Relógios: usar `clock_gettime` também no macOS **Resolvido** no commit `9509ceb` (Degrau B, B.6; `patches/art/0032`); o mesmo defeito no `systemTime` do libutils, no commit `6dfd653` (`patches/system/core/0001`) | 0,2 |
| D33 | `system/libbase/cmsg.cpp` | 1 | aplica | aplica | Include só de Linux | 0,1 |
| D34 | `art/libnativeloader/native_loader.cpp` | 1 | não aplica | adaptação | Resolução das bibliotecas nativas do boot classpath sem caminho de classloader | 0,5 |

### Arquivos novos e build

| Item | Arquivo | Classe | Motivo | Esforço |
|---|---|---|---|---|
| N1 | `src/include/art_apple/futex.h`, `src/platform/darwin/futex_darwin.cc` | adaptação | Sem futex, `LockSupport.park` vira no-op no Android 16. O macOS 14.4 tem `os_sync_wait_on_address`, que substitui a lista global de esperas do `art-darwin` | 2,0 |
| N2 | `src/include/art_apple/native_call_frame.h` | adaptação | Quadro de chamada nativa na ABI da Apple, usado por D15 **Resolvido** junto com D15, no commit `6dfd653`: a variante Apple ficou na própria máquina de estados do quadro nativo, sem cabeçalho à parte | 1,0 |
| N3 | `src/include/art_apple/os_constants_darwin.h` | adaptação | Constantes de `OsConstants` em Darwin, usado por D31 | 0,5 |
| N4 | `src/include/art_apple/libcore_darwin.h` | aplica | `open64`, `stat64` e afins para as nativas do libcore | 0,1 |
| N5 | `src/include/byteswap.h` | aplica | `byteswap.h` não existe no macOS | 0,1 |
| N6 | `src/platform/darwin/fault_handler_arm64_darwin.cc` | adaptação | Tratador de falhas com o `ucontext` da Apple; no modo restrito sem verificações implícitas, só serve para diagnóstico de queda | 1,0 |
| N7 | `src/platform/darwin/palette_darwin.cc` | obsoleta | O Android 16 compila `palette_fake.cc` no darwin | 0 |
| N8 | `src/platform/darwin/exec_utils_darwin.cc` | adaptação | O `exec_utils.cc` do Android 16 usa `pidfd` | 0,3 |
| N9 | `src/platform/darwin/odr_statslog_darwin.cc` | obsoleta | O Android 16 tem `odr_statslog_host.cc` | 0 |
| N10 | `src/platform/darwin/ojluni_linux_unavailable.c` | adaptação | JNI do ojluni sem implementação em Darwin (EPoll, LinuxWatchService, LinuxNativeDispatcher) lança exceção | 0,5 |
| B1 | `CMakeLists.txt`, `cmake/*.cmake` | adaptação | Receitas de build por módulo; entram no esforço de D0.3 | — |
| B2 | `tools/build/blueprint.py` | adaptação | Leitura das listas de fontes dos `Android.bp`; entra em D0.3 | — |
| B3 | `tools/build/prepare_apple_asm.py` | adaptação | Conversão da montagem para Mach-O; entra em D0.4 | — |
| B4 | `tools/build/prepare_elf_headers.py` | adaptação | O macOS não tem `elf.h`; entra em D0.4 | — |
| B5 | `tools/build/run_generator.py` | aplica | Executa geradores do build | — |

Fora da classificação, por não serem mudança no ART: `src/harness/art_vm_probe.cc` e `src/harness/dex_check.cc` (programa de prova e inspeção de DEX), `tests/`, `tools/macos/`, `tools/simulator/`, `tools/sources/` e `app/simulator/`. O papel deles fica com `apps/dex-testes/` e com os testes da verificação local.

### Contagem

| Classe | Patches | Arquivos novos | Build | Total | Esforço [E] |
|---|---|---|---|---|---|
| Aplica | 31 | 2 | 1 | **34** | 4,1 dias |
| Adaptação | 19 | 6 | 4 | **29** | 21,1 dias, sem o build |
| Obsoleta | 11 | 2 | 0 | **13** | 0 |
| **Total** | 61 | 10 | 5 | **76** | 25,2 dias |

**[E]** Por assunto, o peso está em três lugares: heap alto (H1 a H27, cerca de 9 dias), ABI da Apple e JNI (D15 e N2, 3 dias) e nativas do libcore (D25 a D31, N3, N4, N10, cerca de 6 dias).

## O que falta além das mudanças do `art-darwin`

### Pontos de atenção do Degrau, conferidos no código

| Ponto | O que o Android 16 faz [F] | O que falta [E] |
|---|---|---|
| Páginas de 16 KB | `ART_PAGE_SIZE_AGNOSTIC` existe (`globals.h`), com `gPageSize` em 41 arquivos de `runtime`, `libartbase` e `libdexfile` e nenhum uso de `kPageSize`. `GetPageSizeSlow()` só lê `sysconf` em `__linux__`. Experimento: `hw.pagesize` e `sysconf(_SC_PAGESIZE)` dão 16384 | Compilar com `ART_PAGE_SIZE_AGNOSTIC` e corrigir `GetPageSizeSlow()` (D1). 0,3 dia |
| Heap abaixo de 4 GiB | `USE_ART_LOW_4G_ALLOCATOR` vale 1 em todo 64 bits fora do Fuchsia (`mem_map.h`). Experimento: `mmap` com dica em 0x10000000 volta acima de 4 GiB, `MAP_FIXED` ali falha, e o binário com `__PAGEZERO` de 16 KiB é morto ao iniciar (código 137) | Janela de 4 GiB alta e codificação base+deslocamento (H1 a H27). Além dos pontos do `art-darwin`, o Android 16 tem conversões diretas novas em `jni/local_reference_table.cc` (valor sentinela `0xdead10c0`), `handle_scope-inl.h`, `mirror/object.h` e `imt_conflict_table.h`/`imtable.h` (estes dois só para imagens de 32 bits). 2 dias além dos itens H |
| `/proc` | 39 ocorrências em 21 arquivos. A maioria é diagnóstico (`PrintFileToLog("/proc/self/maps")`, nome e estado de thread, `signal_catcher`, pressão de E/S); as funcionais estão em JIT, coletor por compactação, `exec_utils` e `monitor_android.cc`, que ficam fora do build do interpretador | Nada bloqueia o início da VM; os diagnósticos devolvem "desconhecido". Conferir em D0.5. 0,5 dia |
| `mremap` | Usado em `jit.cc`, `mark_compact.cc` e `MemMap::ReplaceWith`. `HAVE_MREMAP_SYSCALL` só vale em Linux, e `ReplaceWith` já devolve erro sem ele | Nada, fora tirar JIT e coletor por compactação do build (D12). Coberto |
| Futex | `ART_USE_FUTEXES` só em `__linux__`. Sem ele, `Mutex` cai em `pthread_mutex`, mas `Thread::Park` e `Unpark` viram `sched_yield` com `UNIMPLEMENTED` e a barreira de `thread_list.cc` perde a espera | Espera tipo futex (N1, D6, D7, D9). Experimento: `os_sync_wake_by_address_any` existe no SDK e responde como documentado. Coberto por N1 |
| Sinais | `libsigchain` usa `sigchain_fake.cc` no darwin. `ART_USE_RESTRICTED_MODE` desliga as verificações implícitas de nulo e de suspensão, que dependem de `SIGSEGV`. As nativas do libcore usam `__SIGRTMIN + 2` para interromper E/S bloqueada; o macOS não tem sinais de tempo real | Escolher o sinal de interrupção (D26, D27). O encadeamento real de tratadores fica para o Degrau 2, quando bibliotecas de app instalarem os seus. 0,5 dia |
| Relógios | `time_utils.cc` usa `clock_gettime` só em `__linux__` e cai em `gettimeofday` no resto; `Thread::GetCpuNanoTime` é `UNIMPLEMENTED` fora de Linux | `clock_gettime` no macOS (D32) e tempo de CPU por `thread_info` (D8). Experimento: `thread_info(THREAD_BASIC_INFO)` funciona. Coberto |
| Nomes de thread | `SetThreadName` no macOS só nomeia a própria thread (já tratado no Android 16 com aviso); `GetThreadName(tid)` lê `/proc/self/task/<tid>/comm` | Nada para funcionar; o nome de outra thread aparece como desconhecido em despejos de estado |
| Flags do `aconfig` | `libartbase` liga no Linux e no darwin `art-aconfig-flags-lib`, `art-aconfig-rw-flags-lib`, `libaconfig_storage_read_api_cc` e `libcore-aconfig-flags-native-lib`, bibliotecas geradas pelo `aconfig` a partir de `build/flags/art-flags.aconfig` (20 flags, todas `is_fixed_read_only`), `art-rw-flags.aconfig` (11 flags lidas em tempo de execução) e `libcore/libcore.aconfig` (17 flags). Fora dos testes, o `runtime` usa 7 flags fixas e 3 de leitura em execução | Gerar `com_android_art_flags.h`, `com_android_art_rw_flags.h` e o cabeçalho do libcore com valores fixos, sem a leitura de armazenamento do `aconfig`. Os valores que o Android 16 usou estão em `build/release`, projeto não baixado. O mesmo vale para as classes Java de flags que o libcore importa (D0.3b). 1,5 dia |

### Outros itens

| Item | Fato [F] | O que falta [E] | Esforço |
|---|---|---|---|
| Sistema de build | Os módulos do interpretador no Android 16 somam cerca de 234 fontes em `runtime` (sem os de outras arquiteturas), 34 em `libartbase`, 17 em `libdexfile`, 9 em `libnativehelper`, 22 em `libbase`, 18 nativas do `luni` e 59 do `ojluni`, mais `libelffile`, `libprofile`, `libartpalette`, `libsigchain`, `libnativebridge`, `libnativeloader`, `openjdkjvm`, ICU4C, expat, zlib, lz4, lzma, zstd, `libziparchive`, `liblog`, `fmtlib`, `tinyxml2`, `dlmalloc` e `cpu_features` | CMake gerado a partir dos `Android.bp`, com fontes gerados: `operator_out` (`generate_operator_out.py`), `asm_defines` (`cpp-define-generator`, compilado no hospedeiro) e os cabeçalhos do `aconfig` | Parte de D0.3 |
| Montagem arm64 | 3.894 linhas em `runtime/arch/arm64/*.S`. Usam `.type`, `.size` e `.hidden` de ELF, símbolos sem sublinhado e uma relocação `:lo12:`; não usam `x18`, o registrador reservado da Apple. Experimento: `clang` das Command Line Tools monta arm64 Mach-O com `@PAGE`/`@PAGEOFF` | Trocar as macros de `asm_support_arm64.S` para Mach-O. Com nterp fora, o código gerado pelo `gen_mterp.py` não entra | 2 dias |
| Cabeçalhos ELF | `libelffile` inclui `elf.h`, que o macOS não tem | Cabeçalho ELF de fonte permitida; `bionic` não está entre os projetos baixados | 0,5 dia |
| `libunwindstack` | O `libart` liga `libunwindstack` em todos os alvos; o código Apple de `native_stack_dump.cc` já é vazio | Só os cabeçalhos, ou substituto mínimo | 0,5 dia |
| ICU | `external/icu` traz `icu4c/source/stubdata/icudt76l.dat` (29 MB), dados sob Unicode-3.0 | Compilar ICU4C para o hospedeiro e apontar o libcore para os dados | 2 dias |
| Inicialização sem imagem | `ClassLinker::InitWithoutImage` continua no Android 16 e é chamado por `Runtime::Init` quando não há imagem de boot | Depurar a inicialização com o boot classpath do QPR2 compilado do fonte | Parte de D0.5 |
| Python | Só o Python 3.9 das Command Line Tools. `generate_operator_out.py` e `gen_mterp.py` compilam nele | Nenhum, se os demais geradores também compilarem; conferir em D0.3 | — |

## Command Line Tools ou Xcode

**[F]** Conferido em [`experimentos-do-hospedeiro.txt`](../../evidencias/degrau-0/inventario/experimentos-do-hospedeiro.txt):

- Ferramentas ativas: `/Library/Developer/CommandLineTools`, versão 26.5; SDK macOS 26.5; Apple clang 21. Estão lá `clang`, `clang++`, `ld`, `as`, `lipo`, `otool`, `install_name_tool`, `notarytool`; `codesign` é do sistema.
- O SDK das Command Line Tools tem tudo o que o `art-darwin` usa no alvo macOS e o que este inventário propõe: `mach/mach.h` e `thread_info`, `libkern/OSByteOrder.h`, `execinfo.h`, `sys/sysctl.h`, `os/os_sync_wait_on_address.h`, `pthread_threadid_np` e `pthread_get_stackaddr_np`, `ucontext.h` com `_XOPEN_SOURCE`, `sys/xattr.h`, `net/if_dl.h` e o framework CoreFoundation (usado pela normalização de nomes de arquivo do OpenJDK). Um programa com todos eles compila, liga e roda.
- O build do `art-darwin` para macOS declara só C, C++ e montagem, Python e `xcrun --sdk macosx`; Objective-C++ e o SDK `iphonesimulator` só entram no alvo de Simulador. O "Xcode obrigatório" do README dele vem desse alvo.
- Não estão nas ferramentas ativas: `xcodebuild`, `actool`, `metal`, `simctl`. Nenhum deles aparece no caminho do porte para macOS.
- Achado: existe `/Applications/Xcode.app` versão 26.6, com 3,7 GB, fora das ferramentas ativas (`xcode-select -p` aponta as Command Line Tools). A tabela de ponto de partida da [preparação](../roadmap/preparacao.md) diz que o Xcode não estava instalado. O porte não depende dele.

**[E]** Conclusão: as Command Line Tools bastam para D0.3 a D0.7. A confirmação definitiva é o build de D0.4.

## Subconjunto de testes do ART para D0.7

Lista fechada e versionada em [`tests/degrau-0-art-macos/subconjunto-d0.7.txt`](../../tests/degrau-0-art-macos/subconjunto-d0.7.txt): **28 gtests** do `libartbase` e **90 run-tests** de `art/test/`. Mudar a lista é decisão do dono do projeto, registrada no arquivo do Degrau.

Critérios, aplicados por busca no Android 16 **[F]**:

- **gtests:** os testes de `libartbase` da lista `art_libartbase_tests_defaults` que não dependem de interface só de Linux nem de arquivos gerados pelo build do AOSP. Ficaram fora `aconfig_flags_test` (valores do armazenamento do `aconfig`), `file_utils_test` (layout de diretórios do Android), `membarrier_test` e `memfd_test` (chamadas de sistema de Linux), `utils_test` (`/proc`) e `zip_archive_test` (arquivos de teste gerados). `mem_map_test` entra de propósito: é o teste da janela do heap alto. Os gtests de `runtime` precisam de imagem de boot e ficam fora.
- **run-tests:** os de número 001 a 199 com `expected-stdout.txt`, só com `src/` Java, sem `smali`, `jasmin`, `src2`, `src-ex`, `src-art` nem multidex, sem `run.py` nem `build.py` (opções próprias de VM ou de build), sem biblioteca nativa (`libarttest`), sem `expected-stderr.txt` com conteúdo, sem `javac_post.sh`, e cujo fonte não usa `dalvik.system`, `VMRuntime`, `VMDebug`, `sun.misc`, `android.`, `ProcessBuilder`, `Runtime.exec`, nem as funções de teste de JIT e AOT. Dos 93 que passaram no filtro automático, 3 saíram na leitura: `111-unresolvable-exception` e `124-missing-classes` (apagam classes depois do `javac`) e `150-loadlibrary` (carrega `libarttest`).

**[E]** Alguns run-tests da lista exercitam coleta de lixo e memória (`061-out-of-memory`, `080-oom-*`, `102-concurrent-gc`, `114-ParallelGC`, `153-reference-stress`) e dependem das opções padrão do `run-test` (`-Xmx256m`); o executor de D0.7 precisa reproduzi-las.

## Estimativa de D0.3 a D0.7

**[E]** Dias de trabalho focado, um trabalho pesado por vez nesta máquina.

| Meta | O que inclui | Dias |
|---|---|---|
| D0.3 | Forma de build (CMake gerado dos `Android.bp`, opções de compilação, fontes gerados, cabeçalhos do `aconfig`) e `libartbase` compilando | 5 a 8 |
| D0.3b | `core-oj`, `core-libart`, ICU4J, OkHttp, Bouncy Castle, apache-xml e Conscrypt em Java compilados do fonte e convertidos para DEX, com as classes de flags do `aconfig` | 5 a 8 |
| D0.4 | Itens "aplica" e as adaptações de plataforma (página, futex, relógios, JIT e nterp fora, montagem Mach-O, ELF, `libunwindstack`, nativas do libcore, ICU4C) até o `dalvikvm` e as bibliotecas ligarem | 10 a 15 |
| D0.5 | Heap alto, ABI da Apple no JNI, inicialização sem imagem com o boot classpath do QPR2, até a VM imprimir uma linha | 15 a 20 |
| D0.6 | Conjunto DEX completo: arquivos, sockets, threads, coleta sob pressão, JNI | 3 a 6 |
| D0.7 | Executor dos 28 gtests e 90 run-tests e correções | 5 a 8 |
| **Total** | | **43 a 65** |

Em semanas de 5 dias, de 9 a 13 semanas, contra o prazo de 4 semanas e o Critério de parada de 8. O maior risco é D0.5: a inicialização sem imagem e a coleta de lixo com o heap alto são onde um defeito do porte aparece tarde e é difícil de isolar.

## Recomendação para o portão P2

**[E]** Seguir com o porte, com prazo revisto do Degrau 0 para 12 semanas (Critério de parada em 24) e um ponto de corte explícito: se D0.5 (a VM imprime uma linha) não estiver concluída até o fim da semana 8, o Degrau para e o portão é reaberto com o plano B.

Por quê:

- O bloqueio mais duro, o heap abaixo de 4 GiB, está confirmado e tem solução já demonstrada no `art-darwin` [F, pela afirmação do repositório]. No Android 16 a compressão de referências passa quase toda por `StackReference` e `PtrCompression`, o que reduz os pontos a mudar [F].
- O modo restrito do Android 16 já define a configuração que o porte quer: só interpretador `switch`, sem nterp, sem verificações implícitas por sinal [F]. O `art-darwin` teve de forçar isso à mão no Android 13.
- Dos 76 itens, 47 aplicam ou estão obsoletos [F]; as adaptações têm referência de leitura no `art-darwin`.
- O plano B (HotSpot com tradução de DEX) exige rever o [ADR 0002](../adr/0002-zero-gpl-no-runtime.md), porque a VM do OpenJDK é GPLv2 sem a Classpath Exception, e diverge do comportamento do ART. Esse custo não aparece neste inventário, mas não é menor.
- O prazo de 4 semanas foi definido antes de se saber que o heap alto é obrigatório e que o boot classpath precisa ser compilado do fonte. As duas coisas cabem no Degrau 0 e não se repetem nos seguintes.

As alternativas que o portão tem: seguir no prazo atual (não recomendado: a estimativa passa do Critério de parada), seguir com prazo revisto (recomendado), ou ir para o plano B agora.

## O que não foi verificado

- Que o `art-darwin` compila e roda: o build dele depende de arquivos privados, e compilar o ART é D0.3 em diante.
- Os valores das flags do `aconfig` no Android 16 QPR2 (`build/release` não foi baixado).
- Se os geradores do build do ART além de `generate_operator_out.py` e `gen_mterp.py` rodam no Python 3.9.
- Se a interposição de `sigaction` do `libsigchain` funciona no macOS com namespaces de dois níveis; só importa no Degrau 2.
- Se os 90 run-tests passam no ART de Linux nas opções padrão; não há máquina Linux no projeto.
