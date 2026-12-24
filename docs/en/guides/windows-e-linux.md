# The road to Windows and Linux

This guide explains which parts of the macOS Runtime are useful on other systems, what changes on each one, and what is known today about porting it.

Status: only macOS works; Windows has a study with measurements made on a Mac, and nothing has been run on Windows or on Linux.

## The problem

The Runtime runs an APK as a process of the machine's own system, with Android's real virtual machine (ART) and framework. To do that, it translates what Android code expects from Linux into what macOS offers. Moving to another system means redoing that translation.

Two subjects get mixed up here. One is the **operating system**: windows, files, memory, isolation. The other is the **processor**: a Mac with Apple Silicon is arm64, like almost every phone, and most PCs are x86_64. An app's native code only runs directly if the APK brings libraries for the machine's processor.

The three systems move in parallel. On 2026-12-24 the project owner decided to start Windows and Linux on another machine, a PC that has both, without waiting for the first release on the Mac. Where to begin is in [continuing on Windows and Linux](../../roadmap/continuar-no-windows-e-linux.md).

## What was done to avoid tying the project to macOS

The rule came before the code: only one part of the Runtime talks to the operating system, the **host layer** ([architecture](../../arquitetura.md#camada-de-hospedeiro)). The rest calls an interface with no macOS types in it. A program checks this on every change ([guardrails, G7](../../guardrails.md#g7-escopo)).

The Windows study measured how well the rule held ([table](../../pesquisa/windows.md#os-crates)):

| Part | What is usable on Windows |
|---|---|
| Stand-in services, in Java and Kotlin | Everything: the bytecode doesn't depend on the system |
| Reading the APK, signature and version swap | Compiles without errors |
| Shims for bionic (Android's libc) | Most of it |
| ELF loader | The part for symbols, dependencies and exceptions. What belongs to the processor changes |
| Host layer | 42 of the 72 files give no compile error. The other 30 have 463 errors |

The rule leaked too. The study found 18 macOS-specific places outside the host layer, and the program saw none of them: it looks for dependencies and declarations, and doesn't see a command being run, a `.dylib` file name or the C++ code ([list](../../pesquisa/windows.md#onde-a-camada-de-hospedeiro-vazou)). Inside the layer there is another problem: in 30 files, the common part and the macOS part are mixed.

If you do something similar, compile for the second system from early on, even without running it. The compiler finds what a written rule doesn't.

## Windows: the idea that surprised us

The obvious way would be to build ART as a Windows program. The study measured both, without changing ART's code ([comparison](../../pesquisa/windows.md#dois-caminhos)):

| | ART in ELF, the Linux format | ART as native Windows code |
|---|---|---|
| Runtime files that compile | 273 of 273 | 49 of 273 |
| x86_64 assembly and fast interpreter | 5 of 5 | 0 of 5 |
| The `libart.so` library links | Yes, with 3 symbols missing | Not attempted |

The proposal, then, is to carry the entire Android side in ELF and load it with the loader the Runtime already has for the APK's libraries. Only the host layer and the page engine would be Windows code.

```mermaid
flowchart TB
    subgraph elf["Compiled for x86_64 Android, in ELF"]
        app["APK libraries"]
        art["ART, libcore and graphics framework"]
    end
    shims["bionic shims"]
    subgraph win["Windows code"]
        host["Host layer"]
        cef["Page engine"]
    end
    app --> shims
    art --> shims
    shims --> host
    host --- cef
```

The gain is a single calling convention between ART, the framework and the app. The price is diagnosis: Windows's debugger and crash reports don't understand ELF code.

Compiling and linking doesn't prove that it runs. None of this has been started.

### What Windows doesn't have

Each row comes from the [study](../../pesquisa/windows.md#o-que-cada-mecanismo-vira), with its source there.

| ART counts on | On Windows |
|---|---|
| A memory fault signal, to resume execution | A system exception handler. To be proven |
| Memory given back that returns zeroed | The equivalent request doesn't guarantee zeros. It is the [same pitfall as on macOS](art-no-macos.md#new-arrays-came-with-garbage) |
| Objects below 4 GiB | Can be requested with an address limit. macOS's high window isn't needed |
| The current thread in the `fs` and `gs` registers | The system clears `fs` and uses `gs`. It needs a place of its own per thread |
| Diverting a function's return, to throw exceptions | New processors check every return against a second stack. In a strict mode, ART wouldn't run |

### The app's libraries

Orca Mobile, the public app that serves as the project's target, brings all 31 libraries in x86_64 too. It wouldn't need processor translation ([measurement](../../pesquisa/windows.md#x86_64-a-primeira-entrega)).

The libraries read a stack protection value (the canary) through the `fs` register, which is no use on Windows. There are 55,365 reads, all in the same 9-byte form, and the loader can replace them at load time, as it already does on macOS with another instruction. The experiment ran a cryptography library from the APK with the replacement, in an x86_64 process on the Mac, and the result came out right ([measurements](../../../evidencias/windows/LEIA.md)).

An app that only brings ARM libraries wouldn't run on an x86_64 PC. ARM to x86_64 translation still has no option that can be redistributed ([research](../../pesquisa/traducao-arm64-x86_64-windows.md)).

### Isolation takes another shape

On Windows, the equivalent protection is AppContainer. Two consequences ([study](../../pesquisa/windows.md#o-que-isola-de-verdade)):

- It blocks connections to the computer itself. Orca Mobile talks to its desktop program on `localhost`. The proposed way out is for an outside process to create the connection and hand it over ready-made.
- CEF's main process, which on macOS is the app's, isn't supported inside it. The page engine would need a process of its own.

## Linux: less uncertainty, no tests

AOSP maintains ART for computers running Linux, on x86_64. The kernel is the one the code expects: `futex`, `userfaultfd`, signals and memory below 4 GiB. The macOS patches don't apply ([study](../../pesquisa/windows.md#7-o-que-o-linux-aproveita)).

What is missing is the host layer. Compiled for Linux, it gives 160 errors in 19 files, against 463 in 30 on Windows. The window, the password vault and the sandbox belong to it. The estimate is about 15 goals, with no inventory ([proposal](../../roadmap/windows-proposta.md#o-linux-depois)).

Two things won't be the same as on macOS. bionic and glibc, desktop Linux's libc, use different numbers for some network constants, and the translation table is still needed ([ADR 0008](../../adr/0008-constantes-do-sistema-com-valores-do-android.md#consequences)). And `MAP_JIT`, macOS's executable memory, doesn't exist there.

### Linux gets part of Windows done

Two large goals come before the port: getting the loader and the shims to x86_64, and starting ART in ELF. They were planned for the Mac, under Apple's translator (Rosetta). On a PC with Linux the code runs directly, and the work done there serves both systems.

There is one condition. The loader and the shims depend on the host layer, which doesn't compile for Linux yet. For x86_64 on the Mac there are 6 errors in 1 file, and for Linux, 160 in 19 ([measurement](../../../evidencias/linux/ponto-de-partida.txt)). Splitting that layer by system comes first.

Linux doesn't prove what belongs to Windows alone: memory faults through the system's handler, the shadow stack, the current thread with neither `fs` nor `gs`. That is left to the Windows test program ([the full account](../../roadmap/continuar-no-windows-e-linux.md#a-hipótese-conferida)).

## What the macOS port teaches

- **Not every patch carries over.** Of the 68, reading the reasons suggests that 13 are useful for Windows ([count](../../pesquisa/windows.md#os-patches)). What stays are the changes in behaviour, such as the live window and the pace of the frames.
- **The tests carry over whole.** The DEX set, ART's 118 tests and the shims' conformance library say whether the port is right, on any system ([testing a runtime](testar-um-runtime.md)).
- **The pitfalls have relatives.** A timer that runs late, memory that doesn't come back zeroed and a clock that counts sleep are questions to ask of any new system ([pitfalls](armadilhas.md)).

## Pitfalls

These belong to the study itself, because the port hasn't started.

| Symptom | Cause | Fix |
|---|---|---|
| "266 of 266 files compile" | The list started from the macOS one and silently left out what it couldn't find, including the fault handler | Take the list from the `Android.bp` files and list what is missing ([correction](../../pesquisa/windows.md#dois-caminhos)) |
| A test executable says that diverting the return works | The processor's check is only turned on if the executable asks for it, and CEF's do | Test from CEF's executable as well ([study](../../pesquisa/windows.md#cet-a-pilha-protegida)) |
| The separation rule passes, and the code depends on macOS | The program didn't see commands, file names or C++ | Compile for the second system |

## Measured numbers

All on a MacBook with an Apple M4 and macOS 26, on 2026-12-24 ([outputs](../../../evidencias/windows/resultados.txt)).

| What | Value |
|---|---|
| `libart` files that compile in x86_64 ELF, unpatched | 607 of 608 |
| Files of the native part of `java.*` that compile | 81 of 81 |
| libc functions that ART and libcore ask for | 352, of which the shims have 172 |
| Canary reads through `fs` in the APK's 31 libraries | 55,365 |

## Still unanswered

- **Does ART in ELF run?** It was compiled and linked, and never started.
- **Does ART hold up in a Windows process?** The study lists an eight-item experiment that would answer, and the stop rule ([experiment](../../pesquisa/windows.md#o-primeiro-experimento)).
- **Does the isolation work out** with CEF, `localhost` and the window together?
- **How much memory** an app would use. The 700 MB goal is for macOS.
- **Windows on ARM.** Its ordinary calling convention is the same as Android's, and today's loader would serve almost whole. It hasn't been tested.
- **Linux** has no inventory of its own.

## Read more

- [The Runtime on Windows](../../pesquisa/windows.md), the full study.
- [Proposed Steps for Windows](../../roadmap/windows-proposta.md).
- [Continuing on Windows and Linux](../../roadmap/continuar-no-windows-e-linux.md), what to do first on a PC.
- [Measurements and how to repeat them](../../../evidencias/windows/LEIA.md).
- [Architecture](../../arquitetura.md), the host layer.
- [ADR 0014](../../adr/0014-camada-de-hospedeiro-da-janela.md), the window interface.
