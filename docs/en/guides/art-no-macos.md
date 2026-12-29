# ART on macOS

This guide explains how ART, the Android virtual machine that executes Java and Kotlin code, was built and made to run as an ordinary macOS process on Apple Silicon.

Status: Android 16's ART runs in `main` on arm64 macOS with nterp, the assembly interpreter, and with the JIT, which compiles the most used methods while the app runs. Nothing is compiled at install time, and the collector is mark-sweep.

## The problem

AOSP, Android's open source code, hasn't built on macOS since Android 11, and `libart` (ART's main library) doesn't declare darwin in its build system ([research](../../pesquisa/origem-do-framework-e-build-do-art-no-macos.md#3c-soong-e-macos-no-android-16)). ART executes DEX, Android's bytecode, and was written for the Linux kernel. macOS lacks things it uses without asking: memory below 4 GiB, `futex` (waiting on an address), `userfaultfd` (page-fault handling in user mode), an `madvise` that zeroes memory, and the ELF binary format.

The project started from [`tiann/art-darwin`](../../pesquisa/inventario-art-darwin.md), a public port of Android 13's ART. It served as a reference, and the changes were redone as the project's own patches on top of Android 16 ([ADR 0003](../../adr/0003-art-portado-em-vez-de-hotspot.md)).

In `main` there are 45 patches in [`patches/art/`](../../../patches/art) and 13 in [`patches/libcore/`](../../../patches/libcore) (`libcore` is Android's Java class library). Not all of them are about porting, and each one gives its reason in the header ([rule](../../../patches/README.md)).

## The build comes from the `Android.bp` files, without Soong

Soong is AOSP's build system, and the `Android.bp` files describe each module to it. Soong needs the complete Android tree and doesn't produce ART for darwin. The project wrote an `Android.bp` reader in Python ([`blueprint.py`](../../../compilacao/ferramentas/blueprint.py)) that feeds a CMake project ([`CMakeLists.txt`](../../../compilacao/CMakeLists.txt)). The sources are copied by APFS clone, patched, and compiled with the clang from the Command Line Tools ([ADR 0007](../../adr/0007-build-do-art-fora-do-soong.md), [`compilacao/`](../../../compilacao/README.md)).

Reading the source lists wasn't enough. Soong also adds options to every module, outside the `Android.bp` files. Reproducing them in the same order removed most of the adjustments that had looked like code problems ([D0.4](../../roadmap/degrau-0-art-macos.md#d04)).

ART's arm64 assembly was written for ELF. Apple's assembler doesn't accept `.type`, `.size` or `.hidden`, and treats a label like `.Lfoo` as an ordinary symbol, which splits the function in half. The solution has three parts: macros replaced by a patch ([0005](../../../patches/art/0005-montagem-arm64-em-mach-o.patch)), a copy of the `.S` files with the labels renamed ([`montagem_macho.py`](../../../compilacao/ferramentas/montagem_macho.py)), and link aliases for the names without Mach-O's leading underscore ([`simbolos_macho.py`](../../../compilacao/ferramentas/simbolos_macho.py)).

Other differences only show up at run time:

- The memory page on arm64 macOS is 16 KiB. ART built with a variable page size only asked the system for it on Linux, and assumed 4 KiB everywhere else ([0001](../../../patches/art/0001-pagina-do-sistema-no-macos.patch)).
- Dynamic libraries end in `.dylib`, and the runtime was asking for `.so` ([0022](../../../patches/art/0022-nomes-das-nativas-no-macos.patch)).
- Android hard-codes Linux's numbers for `errno`, `open` and sockets in Java. The translation lives in the native code ([ADR 0008](../../adr/0008-constantes-do-sistema-com-valores-do-android.md)).

## Objects live in a 4 GiB window high up in memory

### Why arm64 macOS can't map below 4 GiB

ART stores each object reference in 32 bits. On Linux it puts the heap (where objects live) below 4 GiB, and the reference is the address itself. On arm64 macOS that entire range is the executable's `__PAGEZERO`, a stretch with no permissions at all. An `mmap` with a hint there returns a high address, a `MAP_FIXED` fails, and an executable linked with a smaller `__PAGEZERO` is killed at startup, with exit code 137 ([experiment](../../../evidencias/degrau-0/inventario/experimentos-do-hospedeiro.txt)).

The first run of the VM gave no error: it simply stopped producing output. A stack sample showed ART's allocator sweeping the range below 4 GiB page by page, looking for a spot that doesn't exist ([D0.5](../../roadmap/degrau-0-art-macos.md#d05)).

### The compressed reference is still the low 32 bits

`MemMap::Init` reserves 8 GiB with no permissions, keeps the 4 GiB that start at a multiple of 4 GiB, and gives back the rest ([0017](../../../patches/art/0017-janela-de-referencias-do-heap.patch)). Everything ART used to request "below 4 GiB" goes inside that window. Compressing a reference means truncating the pointer. Decompressing means adding the base, and reference 0 is still null, because the window's first page is never mapped.

```mermaid
flowchart TB
  R["32-bit reference: 0x0040_1000"] --> D["base | reference"]
  B["Window base: a multiple of 4 GiB"] --> D
  D --> O["Object inside the window"]
  E["A place that forgot to add the base"] --> Z["Address below 4 GiB: lands in __PAGEZERO"]
```

The alignment is what keeps the port small. `art-darwin` uses a window aligned only to the page, and has to change every place that compresses. With 4 GiB alignment, code that compresses by truncation stays correct without a patch. Code that forgets to decompress fails on the spot, instead of corrupting something that surfaces later ([ADR 0009](../../adr/0009-janela-de-referencias-do-heap-alinhada-a-4-gib.md)).

The decompression points are in [0018](../../../patches/art/0018-espacos-do-heap-na-janela.patch) and [0019](../../../patches/art/0019-referencias-comprimidas-pela-janela.patch). The window takes up address space, not memory. The consequence is a ceiling: `-Xmx` (the maximum heap size) tops out around 1 GiB, because the main space and the large object space each reserve the full capacity. `-Xmx1g` starts and `-Xmx1500m` doesn't. Apps run with `-Xmx128m` ([`lancamento.rs`](../../../crates/host/src/lancamento.rs)).

## How ART's garbage collector runs on macOS

Android 16's default collector is CMC, which compacts the heap while the app runs and depends on `userfaultfd` and `mremap`. macOS has neither. **The project did not port CMC.** The build selects ART's own `MS` collector, mark-sweep, with `ART_DEFAULT_GC_TYPE_IS_MS` and no read barrier (the code that fixes up references during a collection) ([`CMakeLists.txt`](../../../compilacao/CMakeLists.txt)). `MS` marks the reachable objects and frees the others, moving nothing. In ART's code it is the non-concurrent collector: the app is paused while it works.

CMC still has to compile, because the rest of ART refers to it. Patch [0012](../../../patches/art/0012-cmc-sem-userfaultfd-no-macos.patch) replaces `<linux/userfaultfd.h>` with declarations of its own and makes opening `userfaultfd` fail with `ENOSYS`. Choosing `-Xgc:CMC` on macOS doesn't work.

For `MS` to work, five things had to change:

1. **The heap had to exist**, in the window described above.
2. **The card table** (a map of which parts of the heap have changed) now covers the window ([0018](../../../patches/art/0018-espacos-do-heap-na-janela.patch)).
3. **The large object bitmaps** covered 0 to 4 GiB. The first collection to meet a large object aborted in `heap_bitmap-inl.h` with `Invalid object`, and three test programs failed ([0025](../../../patches/art/0025-bitmaps-de-objetos-grandes-na-janela.patch)).
4. **Suspending threads** uses `futex` (see below).
5. **Freed memory has to come back zeroed**, and this was the defect that took longest to surface.

### New arrays came with garbage

Java guarantees that a new array is zeroed. On Linux, `madvise(MADV_DONTNEED)` gives the memory back to the system and the next read sees zeros. On macOS the same call guarantees nothing, and the contents stay. ART keeps objects of 12 KB or more in a separate space, was giving the pages back with `madvise`, and handed them out again as they were. Almost every large array was born with the contents of another one, already collected.

The defect was there from day one and was only noticed much later: the anchor app (Orca Mobile, a public app) would sometimes reject a downloaded page, because a brotli decoder was reading the buffer's previous contents and the SHA-256 didn't match ([0086](../../../patches/art/0086-objeto-grande-liberado-zerado-no-macos.patch), [report](../../../evidencias/degrau-6/relatorio-do-pareamento.md#o-que-se-achou)). The [`MatrizesNovas`](../../../tests/degrau-0-art-macos/vm/MatrizesNovas.java) test dirties, collects and allocates again, across several size ranges.

### Zeroing and giving back without writing to every page

That same `madvise` had earlier caused the opposite problem. Knowing that it doesn't zero outside Linux, ART used `memset` to write zeros over everything it was about to give back, including the heap's maximum capacity at startup. Every page became resident: the process of a one-line program took 72 MB with `-Xmx64m` and 1.08 GB with `-Xmx1g`.

The solution is to map fresh anonymous pages over the range, with `mmap` and `MAP_FIXED`. That zeroes and gives back in a single operation; the edges that don't fill a page are still zeroed by writing ([0030](../../../patches/art/0030-zerar-e-devolver-memoria-no-macos.patch)). `Os.madvise` called by the app and `madvise` from native libraries follow the same rule. The [audit](../../pesquisa/memoria-que-volta-zerada.md) lists who counts on zeros. It was redone for the JIT on 2026-12-28. Changing the collector means doing it once more.

## Signals: ART registers the handlers, and the app can't take them over

A signal is the interruption the system delivers to a process, for example `SIGSEGV` on an invalid memory access. On Android, ART uses `SIGSEGV` on purpose to detect null references and stack overflows, and some collectors depend on memory faults.

**Here, stack overflow uses signals since nterp landed, on 2026-12-24.** nterp reads an address below the stack, and, if the stack has run out, the read hits a protected page. The C++ interpreter compares the address and doesn't depend on this. In nterp, a null reference is compared with zero before use. In JIT code, a signal catches it, as on Android. The `MS` collector doesn't use page faults.

**The signal isn't the same as on Linux.** On macOS, an access to a protected page arrives as `SIGBUS`, except in the stack of the process's main thread, where it arrives as `SIGSEGV`. An access to an unmapped address, including null, is `SIGSEGV`. ART only expected `SIGSEGV`: endless recursion threw `StackOverflowError` on the main thread and killed the process on any other, which is where every app runs. ART's test only filled the main thread's stack. Now `SIGBUS` goes through the same handlers, and each one only accepts the fault it recognizes ([0013](../../../patches/art/0013-tratador-de-falhas-no-macos.patch)). One from a mapped file that shrank, for example, still kills the process.

ART still registers `SIGSEGV` and `SIGBUS` handlers at startup, through `libsigchain`, which chains handlers from different parts of the process. On darwin, the AOSP build uses a fake version of it that aborts at that registration. The project compiles the real one, looking up `sigaction` in `libSystem` ([0020](../../../patches/art/0020-sigchain-no-macos.patch)). The handler reads the registers using Apple's context layout ([0013](../../../patches/art/0013-tratador-de-falhas-no-macos.patch)). What no handler recognizes becomes a crash report: the [native stack](../../../patches/art/0024-pilha-nativa-no-macos.patch) comes from walking the frame pointers. Without macOS's developer mode, `lldb` can't open the process, and that stack is all there is.

A native library in the APK that calls `sigaction` for `SIGILL`, `SIGTRAP`, `SIGABRT`, `SIGBUS`, `SIGFPE` or `SIGSEGV` gets `ENOTSUP` ([`sinais.rs`](../../../crates/shims/src/sinais.rs)). See [native libraries](bibliotecas-nativas.md).

Three other signals behave differently:

- Interrupting blocked I/O uses `SIGIO`, because there are no real-time signals ([libcore 0001](../../../patches/libcore/0001-sinal-de-interrupcao-de-es-no-macos.patch)).
- A `SIGPIPE` goes to the process, not just to the thread that wrote. The app died when the server closed the connection ([0087](../../../patches/art/0087-escrita-em-conexao-fechada-no-macos.patch)).
- A `SIGQUIT` that is both blocked and ignored is discarded. The VM never exited when a script put it in the background ([0055](../../../patches/art/0055-sinal-ignorado-no-fim-da-vm.patch)).

## Waiting, clocks and stacks

**`futex`.** Without it, Android 16's `monitor.cc` doesn't compile, and `LockSupport.park` turns into a `sched_yield` that waits for nothing. macOS 14.4 has `os_sync_wait_on_address`, and a new header builds on it the `futex` operations ART uses ([0009](../../../patches/art/0009-futex-no-macos.patch)). That is the minimum system version the patch imposes. The APK's libraries have a separate `futex`, which counts how many threads it woke ([`futex.rs`](../../../crates/shims/src/futex.rs)).

**Clocks.** Linux's monotonic clock stops while the machine sleeps. macOS's `CLOCK_MONOTONIC` keeps going, and the one that stops is `CLOCK_UPTIME_RAW`. A deadline measured on one and waited for on the other lasts the wrong time after the Mac sleeps. ART, `System.nanoTime` and the framework's `uptimeMillis` now use the same clock ([0032](../../../patches/art/0032-relogios-do-art-no-macos.patch), [libcore 0040](../../../patches/libcore/0040-relogio-monotonico-no-macos.patch), [libutils](../../../patches/system/core/0001-relogios-do-libutils-no-macos.patch)). Before that, `uptimeMillis` was the wall clock, the `Choreographer` (the frame scheduler) never reached the drawing deadline, and the main thread stalled.

The time since the device was switched on, sleep included, is `elapsedRealtime`, and on macOS it is `CLOCK_MONOTONIC_RAW`. macOS's `CLOCK_MONOTONIC` counts sleep too, but it comes from the Mac's time of day: it shifts when the time is adjusted. On a Mac that hadn't slept, it was 5.66 s behind `CLOCK_UPTIME_RAW` and the gap was closing by 40 ms per hour (one reading, 2026-12-29).

**Stacks.** macOS requires the interface to run on the process's main thread. So the app process gives the main thread to the window and creates the VM on a second one, with an 8 MiB stack ([`processo_do_app.cpp`](../../../glue/processo/processo_do_app.cpp)). macOS also has no per-thread priority (niceness): passing a thread id to `setpriority` can hit another process ([0023](../../../patches/art/0023-niceness-de-thread-no-macos.patch)).

## Apple's ABI packs the stack arguments

The ABI is the contract for how one function passes arguments to another. On standard arm64, each argument that doesn't fit in registers takes 8 bytes on the stack. On Apple's arm64, each takes its own size: 1 byte for a `boolean`, 4 for an `int`. The generic JNI trampoline (the piece of ART that calls a native function from Java) followed the standard rule. A framework native with 14 arguments received an invalid `float[]`, and the process crashed while measuring text ([0031](../../../patches/art/0031-argumentos-de-pilha-na-abi-da-apple.patch)).

The earlier JNI tests passed because none of them had enough arguments to reach the stack. The `AbiJni` program in the [DEX test set](../../../apps/dex-testes/programas.json) covers the case.

## nterp, with the C++ interpreter in reserve

nterp is ART's fast interpreter, written in assembly. Every method starts in it, and the [JIT](#the-jit) compiles the most used ones. The `switch` interpreter, in C++, is still in the package, in reserve ([how to go back](#going-back-to-nterp-or-to-the-c-interpreter)).

The obstacle was the window: the assembly uses the 32-bit reference directly as an address. Three things solved it ([ADR 0033](../../adr/0033-nterp-com-a-base-da-janela-no-x20.md)):

- **The base of the window lives in register `x20`**, which ART reserves for collectors that move objects and ours doesn't use. Whoever reads an object or marks its card completes the address first ([0067](../../../patches/art/0067-referencias-na-montagem-arm64-no-macos.patch), [0068](../../../patches/art/0068-nterp-no-macos.patch)).
- **Forgetting the conversion on an unexpected register is a build error.** The prototype's macro emitted nothing, silently.
- **The assembly becomes Mach-O during the build**, from the AOSP source ([`nterp_macho.py`](../../../compilacao/ferramentas/nterp_macho.py)). Short jumps between instructions don't cross symbols in Apple's format, so the whole of nterp becomes a single symbol.

The biggest risk was marking the wrong card. The app doesn't crash right away: the collector frees an object in use, and the damage shows up far away. One test writes references through every path with partial collection running, and another program removes each mark, one at a time, and checks that the test notices. The first version of the test missed five of the eight, because a card covers 1 KB and one path hid the other ([audit](../../../evidencias/degrau-j/auditoria-das-referencias.md)).

## The JIT

The JIT is ART's compiler at run time. It has been on by default since 2026-12-28, by decision of the project owner. What it brings is in [performance](desempenho.md#the-jit). Three things change on macOS:

- **In a register of compiled code, a reference is the whole address.** The collector reads registers as pointers, and half of one would be a wrong pointer ([ADR 0034](../../adr/0034-codigo-compilado-com-a-referencia-inteira-no-registrador.md), [0070](../../../patches/art/0070-referencias-no-codigo-compilado.patch)). A script checks that in the generated code, instruction by instruction ([`codigo_do_jit.py`](../../../scripts/codigo_do_jit.py)).
- **The code runs in one view of the memory and is written through another.** The second one opens only while writing, and the app's libraries stay closed ([ADR 0035](../../adr/0035-memoria-do-codigo-do-jit-em-duas-vistas.md), [0071](../../../patches/art/0071-memoria-do-codigo-compilado-em-duas-vistas.patch)).
- **Calls to native methods and vector loops** are left uncompiled ([ADR 0036](../../adr/0036-o-que-o-jit-do-macos-nao-compila.md)).

### Going back to nterp or to the C++ interpreter

The package passes no option about the JIT, because ART already has it on by default. A VM option turns it off in that process:

| Option | What runs the Java |
|---|---|
| none | nterp, and the JIT for the most used methods |
| `-Xusejit:false` | nterp only |
| `-Xint` | the C++ interpreter only |

```sh
# A Java program
saida/pacote/executar -Xusejit:false -cp FILE Class

# An installed app
saida/pacote/apk-runtime executar PACKAGE --janela -- -Xusejit:false \
  -cp /system/framework/servicos.jar apkruntime.servicos.ProcessoDoApp /data/app/PACKAGE/base.apk
```

ART refuses `-Xusejit:true` together with `-Xint`, and ends the process. That is why the package doesn't write `-Xusejit:true`: going back through `-Xint` would stop working.

## The system classes are not verified again

With no boot image (system classes prepared ahead of time), every launch used to re-verify the system classes. The `-Xverify:app` option only verifies what doesn't come from the boot classpath ([0066](../../../patches/art/0066-verificar-so-as-classes-do-app.patch)).

## Pitfalls

| Symptom | Cause | Fix |
|---|---|---|
| The VM stops producing output at startup | The allocator looks for a spot below 4 GiB | High window, [0017](../../../patches/art/0017-janela-de-referencias-do-heap.patch) |
| `Invalid object` at the first collection with a large object | Bitmaps covering [0, 4 GiB) | [0025](../../../patches/art/0025-bitmaps-de-objetos-grandes-na-janela.patch) |
| `-Xgc:gcstress` finishes too fast and finds nothing | Outside Linux, ART didn't read the stack of whoever allocates, and saw a single allocation site: one collection | [0069](../../../patches/art/0069-gcstress-no-macos.patch) |
| `-Xgc:gcstress` passes, and a card mark is missing | The collection it asks for is a full one, which doesn't use the cards | Add `preverify`: before each collection, ART checks the cards of objects that point to newly created ones ([0069](../../../patches/art/0069-gcstress-no-macos.patch)) |
| The process dies with `SIGBUS` on endless recursion, only outside the main thread | A protected page is `SIGBUS` on macOS | [0013](../../../patches/art/0013-tratador-de-falhas-no-macos.patch) |
| New array with old contents; a file's checksum doesn't match | `madvise` doesn't zero | [0086](../../../patches/art/0086-objeto-grande-liberado-zerado-no-macos.patch) |
| The VM aborts with `SetSpecialSignalHandlerFn is not exported` | `sigchain_fake.cc` on darwin | [0020](../../../patches/art/0020-sigchain-no-macos.patch) |
| `elapsedRealtime` lower than `uptimeMillis` | macOS's `CLOCK_MONOTONIC` comes from the Mac's time of day | [libutils](../../../patches/system/core/0001-relogios-do-libutils-no-macos.patch) and [`tempo/macos.rs`](../../../crates/host/src/sistema/tempo/macos.rs), with `CLOCK_MONOTONIC_RAW` |
| Main thread stalled, nothing drawn | `uptimeMillis` and `nanoTime` on different clocks | [libutils](../../../patches/system/core/0001-relogios-do-libutils-no-macos.patch) |
| Anonymous `Os.mmap` fails with `EBADF`; `MS_SYNC` discards pages | Android numbers passed to macOS | [libcore 0087](../../../patches/libcore/0087-mmap-msync-e-madvise-do-android-no-macos.patch) |
| Reading from an accepted socket fails with `EAGAIN` | On macOS, `accept` inherits `O_NONBLOCK` | [libcore 0009](../../../patches/libcore/0009-socket-aceito-sem-o-nonblock-no-macos.patch) |

## Measured numbers

| What | Value | Where it was measured |
|---|---|---|
| VM startup, one-line program, `-Xmx64m` (2026-12-19) | 0.22 s and 32.7 MB | [10-core MacBook, arm64 macOS](../../medicoes/degrau-b.md) |
| Subset of ART's tests, 118 tests, warm (2026-12-19) | 53 s, 296 MB peak | [10-core MacBook, arm64 macOS](../../medicoes/degrau-0.md) |
| Allocating 4 GB in 100 KB arrays, before and after patch 0086 (2026-12-23) | 296 ms and 277 ms | [same machine, under a different load](../../../evidencias/degrau-6/custo-da-matriz-zerada.txt) |
| Time inside those 184 collections, before and after | 65 ms and 89 ms | same |
| Process memory after collecting 60 MB, before and after | 94 MB and 28 MB | same |
| Collector pause while Orca Mobile launches, median | 4.5 ms | same |

The ART tests that run are 28 gtest files (C++ tests) and 92 run-tests (Java programs with expected output). The 90 on the first list passed when the port was closed ([D0.7](../../roadmap/degrau-0-art-macos.md#d07)), and the other two came with nterp. With the JIT, the full check also runs the list that exercises the compiler, 642 run-tests in the mode that compiles everything on the first call ([`conjunto.txt`](../../../tests/degrau-j-java-mais-rapido/jit/conjunto.txt)). Four cases in one gtest have their assertion changed on macOS, from "below 4 GiB" to "inside the window" ([0027](../../../patches/art/0027-mem-map-test-na-janela.patch)). How they are run is in [testing a runtime](testar-um-runtime.md).

## Still unanswered

- **The collectors that move objects are still not adapted.** They write an object's new address into a 32-bit field of the object itself, and that spot doesn't add the window's base ([0019](../../../patches/art/0019-referencias-comprimidas-pela-janela.patch) leaves it out). With `MS` that code doesn't run: ART's emergency compaction, which copies the heap when memory runs out, only serves the `CMS` collector. This comes from reading `Heap::SupportHomogeneousSpaceCompactAndCollectorTransitions`, and no test exercises the path. Changing collectors means adapting that spot first.
- The concurrent `CMS` collector doesn't use `userfaultfd` either. There is no record of it having been tested, nor of why `MS` was chosen.
- Heap dumps have been neither adapted to the window nor exercised ([ADR 0009](../../adr/0009-janela-de-referencias-do-heap-alinhada-a-4-gib.md)).
- NIO's `Selector` and `WatchService` have no native implementation in the build: `EPoll` and `inotify` don't exist on macOS ([D0.4](../../roadmap/degrau-0-art-macos.md#d04)). Whether something later changed that hasn't been checked.

## Read more

- [Step 0: ART on macOS](../../roadmap/degrau-0-art-macos.md), the order in which the problems appeared.
- [ADR 0009](../../adr/0009-janela-de-referencias-do-heap-alinhada-a-4-gib.md), the window and what it demands of a compiler.
- [ADR 0007](../../adr/0007-build-do-art-fora-do-soong.md), the build.
- [Patch 0017](../../../patches/art/0017-janela-de-referencias-do-heap.patch), the window's code.
- [The framework without the system](framework-sem-o-sistema.md), what runs on top of this ART.
- [Windows and Linux](windows-e-linux.md), what changes on other hosts.
