# Android native libraries in a macOS process

This guide explains how a `.so` file compiled for arm64 Android loads and runs inside an ordinary macOS process. It covers the loader, the system functions the library expects to find, the differences between the two calling conventions, and the conversation with Java.

Status: in `main`, the 31 arm64 libraries of the anchor app (Orca Mobile, a public app the project uses as its goal) load into a Runtime process, and a test app exercises the native capabilities under the hardened runtime and the sandbox ([Step 2](../../roadmap/degrau-2-biblioteca-nativa.md)).

## The problem

An APK (the package of an Android app) can carry native libraries: C or C++ code already compiled, in ELF files, Linux's executable format. macOS uses another format, Mach-O, and its loader can't open an ELF.

Opening the file is only the first part. The library calls functions from bionic, Android's C library, which doesn't exist on macOS. It was compiled for Android's ABI, the set of rules that says where arguments go and how big each structure is. macOS on arm64 uses rules that are similar but not the same. Both machines have the same kind of processor, so the code runs directly, with no instruction translation.

The project decided not to bring the real bionic along, because it talks to the Linux kernel through system calls macOS doesn't have. Instead, the Runtime writes shims: functions that look like bionic's and get the work done by macOS ([ADR 0004](../../adr/0004-shims-de-host-em-vez-de-bionic-real.md)). One consequence: code that makes system calls directly, bypassing libc, doesn't work. The anchor app's libraries don't do that ([survey](../../pesquisa/orca-mobile-superficie-android-completo.md)).

```mermaid
flowchart TD
    A["Java: System.loadLibrary"] --> B["ART tries the macOS loader"]
    B -->|"refuses the ELF"| C["ART's NativeBridge"]
    C --> D["ELF loader in Rust"]
    D --> E["App libraries, in MAP_JIT memory"]
    D --> F["Shims: libc, libm, liblog, libandroid, libjnigraphics"]
    D --> G["the loader's own libdl"]
    F --> H["Host layer"]
```

ART is Android's Java virtual machine, which the Runtime runs ported to macOS ([ART on macOS](art-no-macos.md)). The host layer is the only part of the Runtime that talks to the operating system.

## The ELF loader is the project's own and follows Android's order

The loader is in [`crates/loader`](../../../crates/loader/src/lib.rs), in Rust. It reads the ELF, maps the segments, applies the relocations (the addresses only known at load time), resolves the symbols, loads the dependencies and runs the initialisers. It started from the open source project `aglose/apksim` (Apache-2.0) as a reference, with the origin recorded in [`third_party/apksim`](../../../third_party/apksim/NOTICE). The symbol search order and the error messages follow Android's loader ([`carregador.rs`](../../../crates/loader/src/carregador.rs)).

What the real libraries asked for, beyond the basics ([Step 2 findings](../../roadmap/degrau-2-biblioteca-nativa.md#o-loader)):

- **Packed relocations.** `DT_ANDROID_RELA` is a compact Android format. One of the anchor app's libraries uses it. The loader supports it. `DT_RELR`, another compact format, is refused by name ([`elf.rs`](../../../crates/loader/src/elf.rs)).
- **Stack canary.** This is a value the compiler checks to detect a stack overflow. Android code reads it through the `tpidr_el0` register, which on macOS belongs to the kernel. The loader replaces each of those reads, one instruction for one, with the address of a read-only page at the end of the image ([`canario.rs`](../../../crates/loader/src/canario.rs)). The idea came from `aglose/apksim`.
- **CPU identification registers.** Several libraries read them during initialisation if the system advertises `HWCAP_CPUID`. macOS doesn't allow reading those registers, so the shim doesn't advertise the feature ([ADR 0019](../../adr/0019-shims-de-bionic-em-duas-camadas.md)).

The loader refuses a library, and says why, in four cases ([ADR 0016](../../adr/0016-memoria-do-codigo-carregado.md)):

- It is aligned to less than 16 KB, the page size on arm64 macOS. Most libraries built for 4 KB pages are refused for this.
- It has relocations in its code.
- It has a segment that is writable and executable at once.
- It uses ELF thread-local storage.

Code reviews found loader defects that an ordinary app doesn't show right away: `dlclose` inside a destructor, the same library loaded twice because its internal name differs from the file name, and malformed tables. All of them have tests ([loader and shim reviews](../../../evidencias/degrau-2/revisao-loader-e-shims.md)).

## Loaded code runs in `MAP_JIT`, and only there

The hardened runtime is the protection mode macOS requires in order to distribute a signed program. It forbids executing ordinary memory. The project measured what each signing entitlement allows ([ADR 0016](../../adr/0016-memoria-do-codigo-carregado.md), [experiment output](../../../evidencias/degrau-2/sandbox-hello-kotlin-e-hello-jni.txt)):

- Mapping code straight from the `.so` file with execute permission is refused, because the file has no Apple signature.
- Switching anonymous memory to executable kills the process, unless it has the `allow-unsigned-executable-memory` entitlement.
- `MAP_JIT` memory, made for run-time compilers, works with the `allow-jit` entitlement.

The loader uses the third option. For each library, it makes one `MAP_JIT` reservation the size of the whole image, at whatever address the kernel picks, because `MAP_JIT` doesn't accept a requested address. Then it places the data segments on top with `MAP_FIXED` ([`imagem.rs`](../../../crates/host/src/imagem.rs)). The single reservation keeps another thread from taking a piece in the middle.

On Apple Silicon, write permission on `MAP_JIT` is per thread. The loader opens it only while copying the code, and then flushes the instruction cache. No page is ever writable and executable at the same time for a thread.

`allow-jit` is the only hardened runtime exception that goes into the distributed version. The entitlements file currently also has `disable-library-validation`, needed for local signing without a certificate ([`permissoes.plist`](../../../compilacao/pacote/permissoes.plist)).

The cost: loaded code is private process memory, which the system can neither discard nor reread from the file ([ADR 0016](../../adr/0016-memoria-do-codigo-carregado.md#consequences)).

## The shims have two layers

[`crates/shims`](../../../crates/shims/src/lib.rs) has bionic's ABI and behaviour, and knows nothing about the operating system. [`crates/host/src/sistema`](../../../crates/host/src/sistema.rs) asks macOS for things and returns simple types, constants with Android's values and errors already as Android `errno` values ([ADR 0019](../../adr/0019-shims-de-bionic-em-duas-camadas.md)). Whoever ports this to another system rewrites the second layer.

- **What is pure stays in the shims:** `printf` and `scanf`, UTF-8, locales, dates, error messages. The result is Android's on any host. Calling macOS's `printf` was turned down: it doesn't do Android's 128-bit `long double`, and it changes with the process's locale.
- **Synchronisation lives inside the app's object.** `pthread_mutex_t`, condition variables, `pthread_once` and semaphores use the bytes of the object itself, in bionic's format, on top of macOS's wait-on-address ([`sincronia.rs`](../../../crates/shims/src/sincronia.rs)). Android's static initialisers are valid as they are, and nothing is allocated. The alternative that was turned down was storing in the object a pointer to a macOS mutex.
- **Straight pass-through** exists only for functions with the same ABI, no `errno`, no structure and no differing constant, such as part of `libm` and of the memory and string functions ([`direto.rs`](../../../crates/host/src/sistema/direto.rs)).
- **What is C++** (log, system properties, assets, bitmaps) arrives through C functions that the Runtime's glue registers ([`ligacoes.h`](../../../crates/shims/include/shims/ligacoes.h)).

## The calling convention differs in three places

**Variadic arguments.** In a function like `printf`, Android passes the variadic arguments in whatever argument registers are still free, and Apple passes them all on the stack. `va_list`, the structure that walks those arguments, differs too: 32 bytes on Android, one pointer on macOS. A variadic function compiled for macOS would read the wrong arguments. So each exported variadic function has an assembly entry point that saves the registers and builds Android's `va_list` ([`variadicas.rs`](../../../crates/shims/src/variadicas.rs)).

**Arguments on the stack.** When the registers run out, Android gives each argument 8 bytes, and Apple gives each its own size. This affected two places. In the bridge for the app's native methods, the trampoline converts from one format to the other ([`trampolim.rs`](../../../crates/loader/src/trampolim.rs)). Inside ART itself, the generic JNI trampoline needed a patch, because a framework native method with fourteen arguments brought the process down while measuring text ([`art/0031`](../../../patches/art/0031-argumentos-de-pilha-na-abi-da-apple.patch)).

**Small integers.** Callers on Android don't extend a `char` or a `short` to 32 bits. Code compiled for macOS counts on that extension. The bridge extends before calling ART ([`jni.rs`](../../../crates/loader/src/jni.rs)), and the shims take 32 bits and truncate.

## Types and constants: the right number is Android's

The same name stands for different numbers on the two systems. `errno` 35 is `EDEADLK` on Android and `EAGAIN` on macOS. The shims keep an `errno` of their own per thread, with Android's values, separate from macOS's `errno` ([`errno.rs`](../../../crates/shims/src/errno.rs)). Structures such as `stat` and `dirent`, flags for `open` and `mmap`, and signal numbers are translated too ([ADR 0008](../../adr/0008-constantes-do-sistema-com-valores-do-android.md)).

The clock revealed a less obvious mistake. Linux's `CLOCK_MONOTONIC` stops when the machine sleeps, and waits are counted on it. The macOS equivalent is `CLOCK_UPTIME_RAW`, not the clock of the same name ([reviews](../../../evidencias/degrau-2/revisao-loader-e-shims.md#shims)).

`syscall` is the libc function that calls the kernel by number. The Runtime supports only the numbers the libraries use, each with its own implementation ([table in Step 2](../../roadmap/degrau-2-biblioteca-nativa.md#estado-das-metas-dos-shims)). The others fail with `ENOSYS` and a line in the log. The same goes for `ioctl`, `fcntl` and `prctl`.

## TLS and C++ exceptions

TLS is per-thread storage. The loader refuses native ELF TLS, the `PT_TLS` segment. None of the anchor app's 31 libraries has that segment ([survey](../../pesquisa/orca-mobile-superficie-android.md)). `pthread_key_create` keys are handled by the shims ([`threads.rs`](../../../crates/shims/src/threads.rs)), and the loader's C++ test uses a `thread_local` variable with a destructor ([`captura.cpp`](../../../crates/loader/tests/nativas/captura.cpp)).

A C++ exception thrown in one library and caught in another depends on the stack unwinder finding each one's exception tables. The unwinder is in the app's own code, in `libc++_shared.so`, and finds the tables through `dl_iterate_phdr`, which the loader implements over its list of loaded libraries ([`libdl.rs`](../../../crates/loader/src/libdl.rs)). A weak C++ definition, such as an exception's type table, resolves to a single address across all the libraries loaded together. The test throws and catches in four threads ([`cpp.rs`](../../../crates/loader/tests/bibliotecas/cpp.rs)).

There is a limit. A C++ exception can't cross a Runtime function that calls app code, such as `pthread_once` or `qsort`: the process aborts ([limits](../../../evidencias/degrau-2/revisao-loader-e-shims.md#limites)).

## The JNI bridge uses ART's NativeBridge

JNI is the interface through which Java calls native code and native code calls Java. ART has an interface called NativeBridge, made for devices that run libraries from another processor. The Runtime implements it in the loader ([`ponte.rs`](../../../crates/loader/src/ponte.rs), [ADR 0017](../../adr/0017-ponte-jni-pela-native-bridge.md)).

- Each of the app's native methods gets a trampoline, a short piece of code in `MAP_JIT` that swaps the first argument and rearranges the stack.
- The app's code receives a `JNIEnv` and a `JavaVM` of its own, with their own tables. The variadic functions of that `JNIEnv` read their arguments in Android's format.
- The Runtime's own JNI libraries are compiled for macOS and don't go through the bridge.

A small ART patch completes three steps the host build didn't do ([`art/0033`](../../../patches/art/0033-native-bridge-no-macos.patch)). One of them fixed a serious defect: in the mode the Runtime uses for ART, every `@CriticalNative` method (a kind of native method with no `JNIEnv`) in an app received the wrong arguments.

Two options were turned down: changing ART's JNI trampoline to choose the ABI per method, and compiling the Runtime's libraries for Android's ABI ([ADR 0017](../../adr/0017-ponte-jni-pela-native-bridge.md#considered-options)).

## The app sees Android names and files

React Native's library loader, SoLoader, looks for files: it checks that they exist and reads their dependencies before loading. A symbol table in memory isn't enough. Three pieces solve this ([ADR 0018](../../adr/0018-nomes-e-arquivos-das-bibliotecas-nativas.md)):

1. `System.mapLibraryName` returned `lib<name>.dylib` on macOS. A patch makes it return `.so` ([`libcore/0033`](../../../patches/libcore/0033-nome-de-biblioteca-nativa-no-macos.patch)).
2. The Installer extracts `lib/arm64-v8a/*.so` from the APK into the Installation, the copy of the app and its data on the machine ([installing and opening](instalar-e-abrir.md)).
3. In `/system/lib64` the app sees stand-in ELF files, generated from the same symbol table the loader uses ([`fachada_elf.rs`](../../../crates/loader/src/fachada_elf.rs)). Each symbol points to a trap instruction, because the code isn't there. The loader never reads those files.

The loader only reads libraries from the Installation and the system ones it provides. Any other path is refused.

## A missing symbol fails by name

There are no empty functions. If a library imports a strong symbol the Runtime doesn't have, loading fails with `cannot locate symbol "<name>" referenced by "<path>"` ([`carregador.rs`](../../../crates/loader/src/carregador.rs)). A weak symbol with no definition becomes zero, as on Android.

The scope of the shims is a list: the symbols that the anchor app and the test app import, extracted by a script. The check fails if a symbol on the list is missing, and also if the shims export one that nobody imports ([`cobertura_dos_shims.py`](../../../scripts/cobertura_dos_shims.py)). `libz.so` is an extreme case: it exists with no symbols at all, because one library declares it as a dependency and imports nothing from it ([`processo.rs`](../../../crates/loader/src/processo.rs)).

Every shim function has a test, and a conformance library compiled with the NDK (Android's native toolkit) calls every symbol on the list through the loader ([`conformidade.rs`](../../../crates/shims/tests/conformidade.rs)). The expected values come from bionic's code and from the documentation. None has been checked against a real device.

## Pitfalls

| Symptom | Cause | Fix |
|---|---|---|
| The app looks for `lib<name>.dylib` and can't find its library | macOS's `System.mapLibraryName` | [`libcore/0033`](../../../patches/libcore/0033-nome-de-biblioteca-nativa-no-macos.patch) |
| `SIGSEGV` while measuring text | Stack arguments packed by Apple's ABI in ART's trampoline | [`art/0031`](../../../patches/art/0031-argumentos-de-pilha-na-abi-da-apple.patch) |
| A `@CriticalNative` method gets the wrong arguments | ART told the bridge the wrong type | [`art/0033`](../../../patches/art/0033-native-bridge-no-macos.patch) |
| A library writes to a `Bitmap` and red and blue come out swapped | Skia, which draws Android, uses BGRA on macOS | Skia in RGBA ([Step 2](../../roadmap/degrau-2-biblioteca-nativa.md#estado-das-metas-dos-shims)) |
| `FUTEX_WAKE` counts threads that were already awake | That is how macOS's wait-on-address answers | A queue of its own per address ([`futex.rs`](../../../crates/shims/src/futex.rs)) |
| A library loaded by a direct `System.load` kills the process | Its `JNI_OnLoad` asks for another one that the app's own Java code expects to have loaded first | Load through the app's code ([test](../../../scripts/teste_bibliotecas_do_orca.py)) |

## Measured numbers

| What | Value | Where it was measured |
|---|---|---|
| Linking the anchor app's 31 libraries, without running initialisers | about 40 ms | The project's MacBook, 2026-12-22 ([Step 2](../../roadmap/degrau-2-biblioteca-nativa.md#o-loader)) |
| Loading and initialising all 31 outside the VM | 29 ms | same |
| Code of the 31 libraries in private memory | 29 MB | MacBook M4, macOS 26.7.4 ([ADR 0016](../../adr/0016-memoria-do-codigo-carregado.md#consequences)) |
| Extracted copy of the libraries in the Installation | 29 MB more on disk | ([ADR 0018](../../adr/0018-nomes-e-arquivos-das-bibliotecas-nativas.md#consequences)) |

## Still unanswered

- No expected value in the shims was measured on a real Android.
- The cost of the JNI bridge per call hasn't been isolated.
- Unloading a library when Java's class loader is collected hasn't been tested ([loader report](../../../evidencias/degrau-2/relatorio-loader.md)).
- Symbol versions are ignored. None of the 31 libraries defines a name in more than one version.
- x86_64 libraries, native graphics APIs (EGL, GLES, Vulkan) and native audio are out of scope. The `ANativeWindow` functions fail with the name in the log.
- The Runtime doesn't run child processes, and `popen` fails.
- The APK's libraries have no sockets: the shims don't offer them ([network and certificates](rede-e-certificados.md)).

## Read more

- [Step 2: a native library through SoLoader](../../roadmap/degrau-2-biblioteca-nativa.md)
- [ADR 0016: memory for loaded code](../../adr/0016-memoria-do-codigo-carregado.md)
- [ADR 0017: JNI bridge through NativeBridge](../../adr/0017-ponte-jni-pela-native-bridge.md)
- [ADR 0019: shims in two layers](../../adr/0019-shims-de-bionic-em-duas-camadas.md)
- [The loader's code](../../../crates/loader/src/lib.rs) and [the shims'](../../../crates/shims/src/lib.rs)
- [React Native and Hermes](react-native-e-hermes.md), the first big user of these libraries
