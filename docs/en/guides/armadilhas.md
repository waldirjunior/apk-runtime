# Pitfalls: symptom, cause and fix

This page collects the defects that were hardest to find in this project. It is for anyone porting Android or Linux code to macOS, or embedding Chromium in a program that already has many threads. Look up your symptom.

Status: every defect below happened in the project and, unless its row says otherwise, is fixed in `main`.

The most misleading ones have something in common: **nothing crashed**. The program carried on with a wrong value, or failed far from the cause.

## To begin with: five questions

If you are porting something from Linux to macOS, these questions would have found most of this page:

1. Does anything rely on memory coming back zeroed after an `madvise`?
2. Which clock does each wait use, and does it stop when the machine sleeps?
3. Can the timer tolerate being delayed by the system?
4. Does any function take more than eight arguments, or variadic arguments, from code compiled for another ABI?
5. Does any number (error, flag, signal) cross the boundary untranslated?

## Memory

| Symptom | Cause | Fix |
|---|---|---|
| A new Java array comes back with another array's old contents. One app rejected a downloaded page, about 1 time in 14 | On Linux, `madvise(MADV_DONTNEED)` zeroes the memory given back. On macOS, the contents stay | Remap the range ([`art/0086`](../../../patches/art/0086-objeto-grande-liberado-zerado-no-macos.patch), [who else counts on zeros](../../pesquisa/memoria-que-volta-zerada.md)) |
| The process's memory tracks `-Xmx`, even when unused: 1.08 GB with `-Xmx1g` | ART used `memset` to zero everything it was about to give back, and each page became real memory | `mmap` with `MAP_FIXED` ([`art/0030`](../../../patches/art/0030-zerar-e-devolver-memoria-no-macos.patch)) |
| The virtual machine never finishes starting and reports no error | The allocator searches, page by page, for a spot below 4 GiB. On macOS with Apple Silicon there is none | A 4 GiB window high up in memory ([`art/0017`](../../../patches/art/0017-janela-de-referencias-do-heap.patch), [ADR 0009](../../adr/0009-janela-de-referencias-do-heap-alinhada-a-4-gib.md)) |
| The first garbage collection with a large object aborts with `Invalid object` | A bitmap still covered addresses 0 to 4 GiB | Cover the window ([`art/0025`](../../../patches/art/0025-bitmaps-de-objetos-grandes-na-janela.patch)) |
| `msync` with the Android value erases instead of writing | Android's number for `MS_SYNC` is a different option on macOS, one that discards the pages | Translate it ([`libcore/0087`](../../../patches/libcore/0087-mmap-msync-e-madvise-do-android-no-macos.patch)) |
| A crash in 5 out of 70 launches, in a `free` on some random thread | Chromium replaces the whole process's allocator when it loads and assumes there is only one thread | A placeholder malloc zone installed before the second thread ([`zona_de_alocacao.rs`](../../../crates/host/src/zona_de_alocacao.rs)) |
| An executable is killed at startup, with exit code 137 | It was linked with a `__PAGEZERO` smaller than 4 GiB | There is no way around it: use high addresses ([experiment](../../../evidencias/degrau-0/inventario/experimentos-do-hospedeiro.txt)) |

## Time and frames

| Symptom | Cause | Fix |
|---|---|---|
| The screen is never drawn and the main thread sits idle | Two clocks that should have been one: wall time and monotonic | The same clock on both sides ([libutils patch](../../../patches/system/core/0001-relogios-do-libutils-no-macos.patch)) |
| After the Mac sleeps, every wait expires at once | macOS's `CLOCK_MONOTONIC` counts sleep. Linux's doesn't | `CLOCK_UPTIME_RAW` ([`art/0032`](../../../patches/art/0032-relogios-do-art-no-macos.patch), [`libcore/0040`](../../../patches/libcore/0040-relogio-monotonico-no-macos.patch)) |
| Scrolling at 55 frames per second with CPU to spare | macOS coalesces ordinary timers and delays them by up to half a frame | `NOTE_CRITICAL` in `kqueue` ([`quadros.rs`](../../../crates/host/src/quadros.rs)) |
| A button animation at 30 to 44 frames per second | Another thread was waiting on a `condition_variable`, which suffers the same delay | Wait on the precise timer ([patch 0066](../../../patches/frameworks/base/0066-espera-precisa-no-renderthread.patch)) |
| The app burns CPU with its window covered | The animation ran on a second clock that nobody was slowing down | A single pace for the process ([patch 0065](../../../patches/frameworks/base/0065-ritmo-da-janela-no-renderthread.patch)) |
| The idle CPU reading goes from 3.1% to 0.8% with no change in the app | The percentage depends on the core's frequency | Count instructions ([performance](desempenho.md#the-measurement-mistakes-we-made)) |

## Calling convention and numbers

| Symptom | Cause | Fix |
|---|---|---|
| A crash while measuring text, in a native method with 14 arguments | On the stack, Android gives each argument 8 bytes, and Apple gives it its own size | [`art/0031`](../../../patches/art/0031-argumentos-de-pilha-na-abi-da-apple.patch) |
| A function like `printf` reads garbage | Android passes variadic arguments in registers, and Apple on the stack | An assembly entry point per function ([`variadicas/arm64.rs`](../../../crates/shims/src/variadicas/arm64.rs)) |
| Every `@CriticalNative` method gets its arguments shifted | That kind of method doesn't receive a `JNIEnv`, and one of the sides didn't know | [`art/0033`](../../../patches/art/0033-native-bridge-no-macos.patch) for the app, [patch 0001](../../../patches/frameworks/base/0001-critical-native-no-macos.patch) for the framework |
| Creating a file fails with "does not exist" | Linux's `O_CREAT` reaches macOS's `open` with another meaning | One table of constants at the boundary ([ADR 0008](../../adr/0008-constantes-do-sistema-com-valores-do-android.md)) |
| Red and blue swapped in an image | Skia uses BGRA on macOS, and Android uses RGBA | Pin RGBA in the build ([ADR 0015](../../adr/0015-camada-da-janela-e-superficie-do-runtime.md)) |
| An app library crashes early on while reading a CPU register | The system advertised a feature (`HWCAP_CPUID`) that macOS doesn't allow | Don't advertise it ([ADR 0019](../../adr/0019-shims-de-bionic-em-duas-camadas.md#consequences)) |

## Signals and processes

| Symptom | Cause | Fix |
|---|---|---|
| The app dies when writing to a connection the server has closed | macOS sends `SIGPIPE` to the process, and blocking it in one thread isn't enough | [`art/0087`](../../../patches/art/0087-escrita-em-conexao-fechada-no-macos.patch) |
| The virtual machine never exits when a script starts it with `&` | The script leaves a signal ignored, and ART was waiting for it at the end | [`art/0055`](../../../patches/art/0055-sinal-ignorado-no-fim-da-vm.patch) |
| Changing a thread's priority hits another program | On macOS, `setpriority` with a thread id refers to a process with that number | [`art/0023`](../../../patches/art/0023-niceness-de-thread-no-macos.patch) |
| A library initialises twice | On Linux, the process uses a single copy of a symbol. On macOS, each library uses its own | Link dynamically, with no static copy ([D0.7](../../roadmap/degrau-0-art-macos.md#d07)) |
| A timeout kills the script and leaves the program alive | The timeout only killed the parent process | A process group of its own ([testing a runtime](testar-um-runtime.md)) |

## Android framework

| Symptom | Cause | Fix |
|---|---|---|
| The process aborts while registering native methods | The framework's C++ and Java come from different versions | The same version for both, with a test for the pair ([ADR 0011](../../adr/0011-par-java-jni-do-frameworks-base-do-mesmo-fonte.md)) |
| The app is never told about a size or theme change | The framework discards a configuration with no sequence number | Give it the number ([Step 5](../../roadmap/degrau-5-orca-tela-inicial.md#o-que-mais-se-viu-no-runtime)) |
| Every time zone other than GMT is unknown | Android 16 reads the time zone database from a folder with a version number | Put the database in that folder ([Step 5](../../roadmap/degrau-5-orca-tela-inicial.md#o-que-mais-se-viu-no-runtime)) |
| `svg`, `wasm` and `apk` have no file type | On Android, the full map is installed at process startup, a step the Runtime skipped | Repeat the step ([`ProcessoDoApp.kt`](../../../services/src/main/kotlin/apkruntime/servicos/ProcessoDoApp.kt)) |
| `Can't overwrite value of android.graphics.Typeface.DEFAULT` | The system properties were read before they existed | Load them before the VM ([libbase patch](../../../patches/system/libbase/0002-propriedades-do-sistema-desde-o-inicio-no-macos.patch)) |
| Typed text disappears when the app clears the field on send | The framework swaps the field's connection and drops what arrives in between | Send it as key events during that interval ([Step 1](../../roadmap/degrau-1-app-kotlin-em-janela.md#correções-da-revisão)) |

## Window and input

| Symptom | Cause | Fix |
|---|---|---|
| After a Ctrl+C, the next copy is ignored | Ctrl came up before C, and the key got stuck | Release by key position ([`eventos.rs`](../../../crates/host/src/hospedeiro/eventos.rs)) |
| A core 31% to 41% busy after the first key in a field | AppKit tries to offer passwords through a process the sandbox blocks, and retries forever | A preference that turns the offer off ([`macos.rs`](../../../crates/host/src/hospedeiro/macos.rs)) |
| Chinese ideographs come out blank | The macOS font stores its outlines in a format Android can't read | Check that the font draws, and use another if it doesn't ([`fontes.rs`](../../../crates/host/src/fontes.rs)) |
| "First frame" reported with an empty window | React Native's notice goes out before the content is mounted | Mark it by the content, confirmed by image ([Step 3](../../roadmap/degrau-3-react-native.md#o-que-é-o-primeiro-quadro)) |

## Pages and Chromium

| Symptom | Cause | Fix |
|---|---|---|
| Half-drawn frames | The CEF texture is only valid during the call | Copy the area that changed ([ADR 0023](../../adr/0023-camada-da-pagina-atras-da-janela-do-app.md)) |
| All of the app's WebViews stop | A thread limit: the old page only lets go of its threads when the new one comes in, and the new one needs a thread | No limit ([ADR 0024](../../adr/0024-provider-de-android-webkit-no-runtime.md)) |
| Double scrolling on a Retina display | CEF counts in points, except for the scroll position, which comes in pixels | Convert, and test at both scales ([Step 4](../../roadmap/degrau-4-webview.md#descobertas)) |
| The first click or the first key is lost | Chromium discards input until the document's first paint | Wait for the paint in the test ([ADR 0024](../../adr/0024-provider-de-android-webkit-no-runtime.md#consequences)) |
| The idle app wakes up dozens of times per second | CEF's external pump mode doesn't announce all deferred work and asks for periodic polling | Run CEF's own loop ([ADR 0022](../../adr/0022-motor-das-paginas-no-processo-do-app.md#considered-options)) |

## Isolation, network and installation

| Symptom | Cause | Fix |
|---|---|---|
| The app deletes the saved password | The vault answered "error", the framework translated that into "the key doesn't exist", and the app deleted the value | Throw a different exception when the vault won't open ([ADR 0030](../../adr/0030-cofre-de-chaves-com-chave-mestra-no-keychain.md)) |
| The user's Keychain isn't found, and the tests pass | The `HOME` variable was already Android's when the Keychain was looked up | Read it before swapping the environment ([report](../../../evidencias/degrau-6/relatorio-produto.md#o-que-deu-errado)) |
| Updating the app loses the credentials | The name and icon were part of the signature, and that is how the Keychain recognises the program | Sign only what never changes ([ADR 0027](../../adr/0027-lancador-fino-por-app-com-o-processo-no-runtime.md)) |
| With no network, the app gets a `SecurityException` and quits | The sandbox answers `EPERM`, which Android reads as a missing permission | Refuse in the libc layer, with the right error ([ADR 0042](../../adr/0042-rede-do-app-pela-libc-de-fachada-e-pelo-estado-do-mac.md)) |
| A connection stays alive after the network drops | macOS doesn't close connections on an address that has gone away, and Android does | Close them at every network change ([ADR 0042](../../adr/0042-rede-do-app-pela-libc-de-fachada-e-pelo-estado-do-mac.md)) |
| The app still writes to a connection that should be closed | On macOS, `shutdown` of both directions fails if the other side has already closed its own | Close each direction separately ([`conexoes.rs`](../../../crates/host/src/rede/conexoes.rs)) |
| Reading from an accepted socket fails with `EAGAIN` | On macOS, the accepted socket inherits non-blocking mode | [`libcore/0009`](../../../patches/libcore/0009-socket-aceito-sem-o-nonblock-no-macos.patch) |
| A new build breaks the installed apps | They were using the Runtime in the build folder | A Runtime installed separately, one folder per version ([ADR 0047](../../adr/0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md)) |

## Tests that passed and were wrong

| Symptom | Cause | Fix |
|---|---|---|
| A green test with a blank window | It read the last frame delivered, not what the window was showing | Photograph the window ([fixes](../../roadmap/degrau-1-app-kotlin-em-janela.md#correções-da-revisão)) |
| The sandbox seems to block everything | The operation also failed without the sandbox | One allowed and one denied case per rule, also run without it ([`teste_sandbox.py`](../../../scripts/teste_sandbox.py)) |
| All 90 tests pass, and the compiler has a bug | A single round. In the next four, one failed | Repeat until you have a rate ([record](../../../evidencias/desempenho/testes-do-art.txt)) |
| The native call tests pass, and a method with 14 arguments crashes | No test had enough arguments to reach the stack | A program written for that case ([`apps/dex-testes`](../../../apps/dex-testes/programas.json)) |
| The failure goes away when a patch is removed and put back | Copying the files preserves their dates, and nothing was recompiled | Rebuild along with the sources ([D0.3](../../roadmap/degrau-0-art-macos.md#d03)) |

## Read more

Each guide has its own table, with the defects of its subject: [index](README.md).
