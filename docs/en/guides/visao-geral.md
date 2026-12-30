# Overview: from clicking the icon to the first frame

This guide explains how an Android app opens on a Mac with no emulator, no virtual machine and no Android installed. It follows one launch from start to finish and introduces each part at the moment it comes into play.

Status: on macOS with Apple Silicon, the official, unmodified Orca Mobile installs, opens, pairs with its desktop program and runs a terminal; there is no binary release yet.

## The problem

An APK, the package an Android app ships in, carries code for a machine that isn't yours. It holds three kinds of content:

- **DEX**, the bytecode that Java and Kotlin compile to.
- **Native libraries**, C and C++ code already compiled, in `.so` files.
- **Resources**: text, images and screens.

To run, it counts on a whole Android around it: the Linux kernel, the virtual machine that executes DEX, the `android.*` class library, dozens of system services in other processes, and directories such as `/system/fonts`.

There are three known ways to give it all that on a computer:

| Approach | What it is | Why it was or wasn't chosen |
|---|---|---|
| Virtual machine or emulator | A complete Android running inside the computer | Fixed cost in memory and startup time, and the app is no longer a Mac process |
| Rewrite the Android API | A library of your own that imitates `android.*` | Only what has been rewritten works |
| **Run the real Android code in an ordinary process** | The virtual machine and framework from AOSP, Android's open source code, with their surroundings replaced | This is what the project does ([ADR 0001](../../adr/0001-framework-android-real-no-processo.md)) |

The app runs in one macOS process, with two small helper processes beside it. What Android would keep in other processes either lives inside it or is answered by the Mac itself.

## The parts

```mermaid
flowchart TB
    L["Launcher: the Mac .app, one per app"]
    subgraph P["App process"]
        APP["App code: DEX and .so libraries"]
        FW["The real Android framework"]
        ART["ART: the virtual machine"]
        SF["Stand-in services"]
        LD["ELF loader and shims"]
        HOST["Host layer"]
    end
    MAC["macOS: window, network, Keychain, sandbox"]
    CEF["CEF helper processes, only with a WebView"]
    AUX["Two helpers outside the sandbox: links and Mac settings"]
    L --> P
    L -.-> AUX
    APP --> FW
    APP --> LD
    FW --> ART
    FW --> SF
    SF --> HOST
    LD --> HOST
    ART --> HOST
    HOST --> MAC
    P -.-> CEF
```

| Part | What it does | Guide |
|---|---|---|
| **Launcher** | The Mac app, with the Android app's name and icon | [Installing and opening](instalar-e-abrir.md) |
| **ART** | Executes DEX. It is Android 16's virtual machine, ported to macOS | [ART on macOS](art-no-macos.md) |
| **Framework** | The real `android.*` classes, from AOSP, already compiled ([ADR 0006](../../adr/0006-origem-do-framework.md)) | [The framework without the system](framework-sem-o-sistema.md) |
| **Stand-in services** | Answer in place of the system services, inside the process | [The framework without the system](framework-sem-o-sistema.md) |
| **Loader and shims** | Load the app's `.so` files and translate the functions they call | [Native libraries](bibliotecas-nativas.md) |
| **Host layer** | The only part that talks to macOS | [Window and frames](janela-e-quadros.md) |
| **Page engine** | CEF, which is Chromium as a library, backs `WebView` | [WebView on CEF](webview-sobre-cef.md) |

The set of parts that serves every app is called the **Runtime** and is installed once. One app's copy, with its data, is called an **Installation** ([glossary](../../../GLOSSARY.md)).

## The launch, step by step

The example is Orca Mobile, a public app built with React Native. The project picked it as its **anchor app**: the app that has to work for the first release to count as done.

### 1. The click opens the Launcher

The icon in the applications folder is an ordinary `.app` bundle. Its executable is small and does almost nothing: it reads where the Runtime and the Installation are, loads a library from the Runtime and hands the process over to it ([`lancador.c`](../../../glue/processo/lancador.c)).

The process you opened **becomes** the app's process. Only two small helpers are spawned beside it, in the next step. That is why the Dock shows the right name, and why the Keychain, the Mac's password store, can tell the apps apart ([ADR 0027](../../adr/0027-lancador-fino-por-app-com-o-processo-no-runtime.md)).

### 2. The process prepares the ground and locks itself in

Before any Android code runs, the launch does what can only be done from the outside ([`lancamento.rs`](../../../crates/host/src/lancamento.rs)):

1. Locks the Installation, so the same app can't be opened twice.
2. Finishes an interrupted update, if there is one.
3. Reads the certificate authorities the Mac trusts.
4. Reads from the Keychain the key that protects the app's credentials.
5. Creates two small processes that stay outside the sandbox: one reads the Mac's language and settings ([`idioma.rs`](../../../crates/host/src/idioma.rs)), and the other opens links in the browser ([`acompanhante.rs`](../../../crates/host/src/acompanhante.rs)). The test window doesn't create them, and the memory measurements don't count them.
6. Swaps the environment variables for Android's.
7. Applies the **sandbox**, the macOS rule that limits what the process can reach.

From step 7 on, the process can't read the user's home folder or other apps, and there is no undoing it. The order matters: almost everything on the list would be refused afterwards ([isolation and secrets](isolamento-e-segredos.md)).

### 3. The Mac keeps the main thread, and the VM gets another

macOS only accepts windows and keyboard input on the process's main thread. The launch gives that thread to the window's event loop and creates the virtual machine on another one, which becomes Android's UI thread ([`processo_do_app.cpp`](../../../glue/processo/processo_do_app.cpp)). The window therefore stays responsive even when Java is busy.

### 4. ART comes up

ART starts executing DEX. It stores object references in 32 bits and expects objects to sit in the first 4 GiB of memory, a range that macOS on Apple Silicon won't let anyone use. The port puts them in a 4 GiB window high up in memory ([ART on macOS](art-no-macos.md#objects-live-in-a-4-gib-window-high-up-in-memory)).

From here on, Android code only sees Android paths. When it opens `/system/fonts/Roboto-Regular.ttf`, the **system facade** translates the path to a Runtime folder ([ADR 0012](../../adr/0012-caminhos-do-android-no-processo-inteiro.md)).

### 5. The framework believes it is on a device

The Runtime registers the stand-in services, reads the APK with Android's own parser and calls `ActivityThread.main`, the same starting point as any app on a phone ([`ProcessoDoApp.kt`](../../../services/src/main/kotlin/apkruntime/servicos/ProcessoDoApp.kt)).

The framework asks: which app is this? What screen is there? Is there a network? A stand-in service answers each question the app needs to ask. Whatever isn't supported fails with the name of the service and method, instead of pretending to have worked; the few calls accepted without effect are decided one by one. That rule is what makes it possible to add support one app at a time.

### 6. The app loads its native code

React Native asks for the `.so` libraries. The macOS loader can't open that format. The Runtime's loader puts them in memory, fixes up the addresses and binds each function to a **shim**, which behaves like Android's libc and does the work through macOS ([native libraries](bibliotecas-nativas.md)).

The instructions run directly on the processor, with no translation, because the Mac and the phone are both arm64. What differs are the conventions: where arguments go, what each constant is worth, how big each structure is.

### 7. The screen is drawn

The framework lays out the screen and Skia, Android's drawing library, paints it on the CPU, straight into a block of memory that the Mac window displays without a copy ([window and frames](janela-e-quadros.md)). The window appears with the first frame.

Orca Mobile reaches its complete home screen in 1.34 s, with the files already in memory ([measurement](../../pesquisa/desempenho-do-java.md#comparação)). A minimal Kotlin app shows its first frame in 0.77 s ([measurement](../../medicoes/degrau-1.md)).

### 8. When there is a page, Chromium steps in

Orca Mobile's terminal is a web page inside the app. At the first `WebView`, the page engine starts in the same process, with two helpers outside it. The page lives in a layer behind the app window, which cuts a hole for it ([WebView on CEF](webview-sobre-cef.md)).

### 9. Closing ends everything

The close button becomes the normal end of an Activity, and the app saves what it has to save. The window disappears at once. The process exits after the page engine has written what the pages stored. No Runtime process is left alive afterwards ([Step 1](../../roadmap/degrau-1-app-kotlin-em-janela.md#d110-fechar-a-janela-encerra-o-processo)).

## The three ideas that hold up the rest

**Replace what surrounds the framework, not the framework.** Almost all the code the app calls is Android's. The changes are small patches, one subject per file, with the reason in the header ([`patches/`](../../../patches/README.md)).

**Translate at the boundary, in one place.** Paths, error numbers, constants and clocks hold Android values throughout the process and turn into the Mac's at the last step. Whenever the translation was scattered, some spot was always missed.

**Fail by name.** A function that doesn't exist, a service that isn't supported and a missing symbol all stop with the name of what was missing. An empty function returning zero would hide the defect until far from its cause.

## What doesn't work

- Camera, microphone, audio and notifications: the permission is denied.
- Apps that depend on Google Play Services are told that it isn't installed.
- Video and games: Android's native graphics APIs (OpenGL ES, Vulkan) aren't there.
- An app with a second Activity of its own: opening the second one fails with the name of what is missing.
- Moving a React Native app to a monitor with another scale while it is open: text changes size and some icons are cut off. Close the app and open it again on the monitor where it will stay ([Step 6 measurements](../../medicoes/degrau-6.md)).
- APKs of unknown origin: the isolation wasn't built to contain a malicious app.
- Windows and Linux: there is a study, and nothing has run ([Windows and Linux](windows-e-linux.md)).

## Pitfalls

The [pitfalls page](armadilhas.md) collects the defects that were hardest to find, across all subjects.

## Measured numbers

On a MacBook with an Apple M4. Details and conditions are in [performance](desempenho.md).

| What | Value | Where it was measured |
|---|---|---|
| Orca Mobile to its home screen, files in memory | 1.34 s | [Study](../../pesquisa/desempenho-do-java.md#comparação), 2026-12-24 |
| Orca Mobile's memory with one terminal open, all processes | 451 MB | [Step 6](../../medicoes/degrau-6.md), 2026-12-23 |
| Scrolling | 60.0 frames per second | [Study](../../pesquisa/desempenho-do-java.md#comparação), 2026-12-24 |
| Size of the Runtime on disk | 480 MB, of which 280 MB is CEF | [Step 4](../../medicoes/degrau-4.md), 2026-12-23 |

## Still unanswered

- **How many apps would run.** The project has tested the apps it wrote itself, the React Native template and one public app. Each new app asks for new things.
- **How much a cold launch varies**, right after the Mac is turned on. There is a single measurement, of [2.26 s](../../medicoes/primeira-entrega.md#a-abertura-a-frio).
- **Another macOS version.** Everything was tested on macOS 26.
- **Distribution.** Nothing has been published. The Mac download will be one line in the Terminal, without an Apple account ([what is missing](instalar-e-abrir.md#what-is-missing-for-distribution)), and some licences are still to be confirmed ([licences](licencas.md)).

## Read more

- [Guide index](README.md).
- [Architecture](../../arquitetura.md), the parts and the boundaries between them.
- [Glossary](../../../GLOSSARY.md), the terms used here.
- [Roadmap](../../roadmap/README.md), the order in which everything was done.
