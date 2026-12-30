# APK Runtime

[Português](README.pt-BR.md)

**Runs an Android app in a macOS window, as an ordinary macOS app, on Android's own runtime (ART) and framework.** No guest OS, no system image, no emulator.

**Where the Android code comes from:** ART and the boot classpath (`java.*` and its companion libraries) are compiled from AOSP source. The framework classes (`android.*`) are not compiled here: they come already compiled in Robolectric's `android-all` jar, built from AOSP, and the build converts them to DEX ([ADR 0006](docs/adr/0006-origem-do-framework.md), in Portuguese).

It is an experiment in giving an Android app its own window, Dock icon and sandbox on the Mac, without booting Android. The official [Orca Mobile](https://github.com/stablyai/orca) app installs, pairs with its desktop program and runs a terminal.

<p align="center">
  <img src="docs/imagens/rn-template.webp" width="270" alt="A React Native app in a macOS window: three clicks on a counter, text typed in a field, a list scrolling and a square that starts to spin">
  <img src="docs/imagens/hello-kotlin.webp" width="270" alt="A Kotlin app built on Android Views in a macOS window, after one click and some typing">
  <img src="docs/imagens/hello-webview.webp" width="270" alt="An app with a WebView in a macOS window: a page drawn by Chromium under a bar of Android Views">
</p>

*Three of our sample apps on macOS: [React Native 0.88 with Hermes](apps/rn-template), in real time, [Kotlin with Views](apps/hello-kotlin) and [WebView](apps/hello-webview). Their text is in Portuguese. [How the images were made](docs/imagens/README.md).*

> **Experimental. Before you try it:**
>
> - **One Mac tested** (Apple M4), with a handful of apps. Most Android apps will not run yet.
> - **Never reproduced on another Mac.** A clean clone has reached the open window only on the Mac the project is developed on.
> - **No binaries yet.** You build it from source.
> - **Only run APKs you trust.** The sandbox was not designed to contain hostile code.
>
> `apk-runtime` is a working name.

## What is different about it

- **Real ART, real framework.** The app's DEX runs on Android 16's ART, ported to macOS arm64. The framework is Android's, not a rewrite: the `framework.jar` classes come precompiled, the build only strips the message queue's trace calls from them, and the framework's native half is compiled from AOSP source, with patches.
- **The app runs in one process.** System services are answered inside it. Two small native helpers run beside it, outside the sandbox: one opens links in the browser, and one reads the Mac's language settings. Apps with a WebView add two Chromium processes. All of them exit with the app.
- **The app's own native libraries.** Its arm64 `.so` files are loaded by an ELF loader and linked to a bionic layer on top of the macOS libc.
- **Sandboxed.** Each app can write only to its own data. It cannot read your home folder or other apps' files. It can read the clipboard and reach any network service, including ones on your Mac.

### Measured

Apple M4, 10 cores, 16 GB, macOS 26.7.5. Test window of 360 x 640 points at 60 Hz and 1x scale, without the two helpers. A Retina window has four times the pixels. Since 2026-12-28 the runtime also compiles the most used Java methods while the app runs, with ART's JIT. The last two apps in the table were measured with it, on 2026-12-28. The first two are from before, with a slower interpreter that is now only a fallback.

**The readings in a column are not all alike.** The small print under each number says when it was read and what it adds up. Do not compare a peak with a reading 30 s after opening or with an idle sum.

| App | Memory | Launch, files cached | Scrolling | CPU when idle |
|---|---|---|---|---|
| Kotlin and Views (`hello-kotlin`) | [71 MB](docs/medicoes/degrau-1.md)<br><sub>peak · app process</sub> | [0.77 s](docs/medicoes/degrau-1.md)<br><sub>to first frame · median of 5 · old interpreter</sub> | not measured | [0.00%](docs/medicoes/degrau-1.md)<br><sub>10 s window, idle · app process</sub> |
| WebView (`hello-webview`), all 3 processes | [172 MB](docs/medicoes/degrau-4.md)<br><sub>idle · sum of 3 processes · median of 3 (peaks add up to 284.7 MB)</sub> | not measured | not measured | [0.36%](docs/medicoes/degrau-4.md)<br><sub>60 s idle, page field focused · sum of 3 processes · median of 3</sub> |
| React Native 0.88 (`rn-template`) | [137 MB](docs/medicoes/degrau-3.md)<br><sub>30 s after opening · all app processes · one run · JIT</sub> | [0.63 s](docs/medicoes/degrau-3.md)<br><sub>to full screen · median of 5 · JIT</sub> | [59 fps](docs/medicoes/degrau-3.md)<br><sub>one 10 s run · JIT</sub> | [6.6 million instructions/s](docs/medicoes/degrau-3.md)<br><sub>60 s idle, one run · all app processes · JIT</sub> |
| Orca Mobile 0.0.78, an Expo app we did not write: home screen, not paired | [181 MB](docs/medicoes/degrau-5.md)<br><sub>30 s after opening · all app processes · one run · JIT</sub> | [0.85 s](docs/medicoes/degrau-5.md)<br><sub>to full screen · median of 5 · JIT</sub> | [60 fps](docs/medicoes/degrau-5.md)<br><sub>one 10 s run · JIT</sub> | [8.7 million instructions/s](docs/medicoes/degrau-5.md)<br><sub>60 s idle, one run · all app processes · JIT</sub> |

Memory is the physical footprint. CPU is a share of one core. Each number comes from its own run, so read the linked page before comparing rows. What the table does not show:

- **Real use costs much more.** Paired, Orca Mobile took [451 MB in a test and 547 MB in one reading of real use](docs/medicoes/degrau-6.md). Both add up the app and its auxiliary processes: the first with a terminal open, the second right after pairing. With a terminal open in real use, the app process alone took 15% to 17% of a core, still on the old interpreter. In a test that uses the terminal without a break for ten minutes, now with the JIT, the memory of all the processes [reached 754 MB and went back to 524 MB](docs/medicoes/primeira-entrega.md#o-app-em-uso) thirty seconds later.
- **The most expensive screen is a list of agents at work**, with an indicator spinning on each one. In real use it took about 1,200 million instructions per second, a quarter of a core. Since `nterp` and a fix that redraws only what moved, that list takes [832 million in a test with ten indicators, and the Feed, with three, 331 million](docs/medicoes/degrau-6.md#2026-12-24-a-lista-com-agentes-trabalhando). With the JIT, the same list takes [492 million, and the Feed, 231 million](docs/medicoes/degrau-j.md#2026-12-28-a-lista-com-agentes-o-feed-e-o-terminal-com-e-sem-o-jit). Most of what is left is React Native's own work on each frame.
- Our idle target is [25 million instructions per second](docs/plano.md). Orca Mobile and the React Native sample meet it since `nterp`.
- Orca Mobile's page transitions run at [59 fps](docs/medicoes/degrau-5.md), below its scrolling.
- The first launch after installing the runtime took [17.5 s on a busy machine](docs/medicoes/degrau-6.md#2026-12-24-a-primeira-abertura-depois-de-instalar-um-runtime), while macOS checked every library. `runtime instalar` now has that check done beforehand: installing took 18.2 s, and the first launch, 1.07 s. Launch after a reboot has not been measured.

## What works and what does not

| Works today | Does not work |
|---|---|
| Kotlin and Java apps built on Views, with dialogs, menus and text selection | Apps that open a second Activity of their own |
| React Native, new architecture, with Hermes and Expo modules | Started and bound services, toasts, publishing notifications, push |
| arm64 native libraries built for 16 KB pages, through JNI | Native libraries aligned to 4 KB, which many existing APKs have, and x86 or 32-bit ones |
| Drawing with Skia on the CPU | OpenGL, Vulkan and `SurfaceView`, so no games or video |
| WebView, on Chromium through CEF | Remote URLs in a WebView: only content the app itself serves |
| HTTPS and WebSocket, trusting the Mac's certificates | Listening on a port |
| Typing with accents, clipboard, trackpad, window resizing | Camera, microphone, audio, Bluetooth, location |
| SQLite, and `AndroidKeyStore` for AES-GCM keys | RSA and elliptic-curve keys, biometrics |
| Installing, updating and rolling back an APK, with a Dock icon | Play Services, Play Store, split APKs |

**Not tested:** Jetpack Compose, Flutter, any Mac other than the M4, displays above 60 Hz. Intel Macs are not supported.

**Not started:** Windows and Linux. There are studies, experimental probes and [a document that says where to begin](docs/roadmap/continuar-no-windows-e-linux.md), in Portuguese, and no port.

**Do not run APKs you do not trust.** The sandbox separates apps from each other and from your files. It was not designed to contain hostile code, and it uses a macOS interface that Apple marks as deprecated.

## How it works

```mermaid
flowchart TB
    L["Launcher .app<br/>one per installed app"] --> P
    subgraph P["App process, sandboxed"]
        direction TB
        A["App code: DEX and JavaScript"] --> F["Android framework, from AOSP"]
        A --> N["App .so files"]
        F --> S["System services<br/>answered in the process"]
        F --> R["ART, ported to macOS"]
        N --> E["ELF loader and bionic layer"]
        F --> K["hwui and Skia, on the CPU"]
        S --> H["Host layer: window, input,<br/>network, Keychain"]
        E --> H
        K --> H
        R --> H
    end
    P -. "only with a WebView" .-> C["Two Chromium processes"]
    L -. "outside the sandbox" .-> X["Two small helpers:<br/>links and Mac settings"]
    H --> M["macOS"]
```

1. The launcher starts the two helpers, applies the sandbox, then loads ART and the framework into its own process.
2. Android normally keeps its system services in another process, behind binder. Here they are objects in the same process, written in Kotlin.
3. When the app asks for something no service implements, the call fails with the name of the method. The few calls accepted without effect are [decided one by one](GLOSSARY.md).
4. The framework draws with its own `hwui`, into a buffer that macOS shows in the window without a copy.
5. Our own code keeps its macOS calls in the host layer. The ports of ART and libcore still call macOS directly, and would need porting again for another system.

The [overview guide](docs/en/guides/visao-geral.md) follows one app from the click to the first frame. The rest are in the [guide index](docs/en/guides/README.md). Only the guides are in both languages: the design notes, the code comments and the messages of the tools are in Portuguese.

## Try it

You build it from source. You do not need an Apple Developer account.

**There is nothing to download yet.** The first version will install with one line pasted in the Terminal, free of charge: it fetches the APK Runtime from this repository's releases, checks it, puts it in your Applications folder and opens it, with no password and no `sudo`. It will not be a DMG to download with the browser, because the app is not notarized by Apple, and macOS blocks what a browser downloads without that. [What the script does, and whom you trust when you run it](docs/en/guides/instalar-e-abrir.md#installing-with-one-line-in-the-terminal).

**You need** an Apple Silicon Mac with these:

| Tool | Tested with |
|---|---|
| Xcode Command Line Tools | Apple clang 21 |
| From [Homebrew](https://brew.sh) | `cmake` 4.5.1, `ninja` 1.13.2, `gradle` 9.9.4, `openjdk@17`, `openjdk@21` |
| Rust, through [rustup](https://rustup.rs) | 1.92 |
| Android SDK | platform 36 and build-tools 36.0.0, exactly |

```sh
brew install cmake ninja gradle openjdk@17 openjdk@21
brew install --cask android-commandlinetools
export JAVA_HOME="$(brew --prefix openjdk@17)/libexec/openjdk.jdk/Contents/Home"
sdkmanager --sdk_root="$HOME/Library/Android/sdk" "platforms;android-36" "build-tools;36.0.0"
```

`sdkmanager` asks you to accept Google's SDK license.

The commands and scripts have Portuguese names:

| Command or script | What it does |
|---|---|
| `scripts/conferir-ferramentas` | Check the tools. `--tudo` (everything) also checks what only the tests need |
| `scripts/preparar-arvore` | Prepare the tree: download the sources |
| `scripts/compilar-art` | Compile ART |
| `scripts/compilar-boot-classpath` | Compile the Java libraries under the framework |
| `scripts/compilar-framework` | Convert the precompiled framework to DEX |
| `scripts/compilar-servicos` | Compile the system services |
| `scripts/compilar-cef` | Build the engine behind WebView |
| `scripts/empacotar` | Package the runtime |
| `scripts/compilar-hello-kotlin` | Build the Kotlin sample app |
| `apk-runtime instalar` | Install an APK |
| `apk-runtime executar` | Run an installed app |
| `apk-runtime origem` | Link an installed app to its GitHub releases, and update it from there when asked |
| `apk-runtime remover` | Remove an installed app |
| `--raiz` | Root: the folder that holds the installed apps |
| `./verificar` | Verify: run the project's checks. `--rapida` is the quick part |

```sh
git clone https://github.com/waldirjunior/apk-runtime.git apk-runtime
cd apk-runtime
scripts/conferir-ferramentas
```

The last command checks the tools, says how to install what is missing, and which variable to set if you keep one somewhere else.

**Download the sources**: about 0.8 GB, 4 minutes on our connection. Every commit and SHA-256 is checked.

```sh
scripts/preparar-arvore
```

**Build the runtime and a sample app.** The first step, ART, is the long one: 15 minutes on our M4. All the steps together took about 20. The build runs at low priority on up to 6 cores.

```sh
scripts/compilar-art
scripts/compilar-boot-classpath
scripts/compilar-framework
scripts/compilar-servicos
scripts/compilar-cef
scripts/empacotar
scripts/compilar-hello-kotlin
```

**Install and open the app.** The messages of the tools are in Portuguese.

```sh
saida/pacote/apk-runtime --raiz "$PWD/saida/apps-instalados" instalar saida/apps/hello-kotlin/hello-kotlin.apk
saida/pacote/apk-runtime --raiz "$PWD/saida/apps-instalados" executar apkruntime.hello
```

A window titled Hello Kotlin opens. To remove the app:

```sh
saida/pacote/apk-runtime --raiz "$PWD/saida/apps-instalados" remover apkruntime.hello
```

**What we have checked:** all of these commands, from the clone to the open window, on the Mac the project is developed on, in a new folder with an empty home and empty caches. The project's full test suite passed there too. The tools were already installed. Nobody has tried a second Mac yet.

These steps leave the folder at 8 GB. With every sample app and test built, it takes 12 GB. The build and the installed app keep everything in the project folder, so deleting it removes them. Without `--raiz`, the app is installed for your user, with an icon in `~/Applications` and a key in your Keychain, and `apk-runtime remover apkruntime.hello` removes all of it.

## What the CI does not test

The Linux checks on each pull request run formatting and lint, most of the project's rules, a secret scan, a set of Python tests, the Rust tests of two small crates and of the installer's window logic, and a compile check of four crates for Linux and Windows, and of the installer for Windows. They do **not** build or run the runtime: no ART, framework, window or sandbox, no other tests of the installer, none of the loader, no Kotlin or C++ tests, no integration test and no license check of the Maven modules. A green check there does not mean it works on a Mac. That takes `./verificar` on a Mac.

## Alternatives

If you need to run an Android app today, one of these is probably a better choice. Checked on 2026-12-24, from each project's own documentation, except droidsim, which is from apksim's comparison page.

| Project | How it runs the app | Better than this project at | Where it differs |
|---|---|---|---|
| [Android Emulator](https://developer.android.com/studio/run/emulator) | A full Android in a virtual device | Compatibility, Play Services, sensors, any screen or API level. The reference for testing | Boots a whole system; Google recommends 16 GB of RAM |
| [apksim](https://github.com/aglose/apksim) (Apache-2.0) | One process on macOS. Turns DEX into JVM bytecode and runs it on HotSpot | Compose, early Flutter, 120 fps, UI testing, CI on Linux, installing with Homebrew. Its own figures show faster launches | Runs on a JVM, not on ART. Made for development and testing |
| [Waydroid](https://github.com/waydroid/waydroid) (GPL-3.0) | A full Android system in a Linux container | Compatibility, with direct access to the hardware | Linux only, one Android system shared by the apps |
| [Android Translation Layer](https://gitlab.com/android_translation_layer/android_translation_layer) (GPL-3.0) | ART on Linux, with the Android API reimplemented | Native games: its README shows Angry Birds and Beat Saber | Linux only. Rewrites the framework, where we use AOSP's |
| [WineDroid](https://github.com/sohzm/winedroid) (GPL-3.0) | Its own DEX engine, with a JIT, and its own framework, in Rust | macOS, Linux and the browser from one code base, and a public compatibility list | Describes itself as very early, with limited compatibility |
| [droidsim](https://apksim.dev/latest/apksim-vs-droidsim/), in Google's Android CLI | A preview simulator. We found no description from Google of how it runs an app | Made by Google, and installs in one command | A preview, hidden behind a setting |

apksim is the closest one, and it is further along. Part of our ELF loader comes from it. What we explore is how far ART and AOSP's own framework go as the base for treating one Android app as a desktop app. droidsim is started by a command also called `apksim`, and the two are unrelated.

## What we learned

- **macOS will not map memory below 4 GiB, and ART depends on it.** ART stores object references in 32 bits and expects the heap at the bottom of the address space. We keep the heap in a 4 GiB window aligned to 4 GiB, so the low 32 bits still work as the reference. [ART on macOS](docs/en/guides/art-no-macos.md)
- **The same CPU is not the same ABI.** Android and Apple pass variadic arguments differently and pack stack arguments differently. NDK libraries also read their stack canary from a register that macOS keeps for itself, so the loader rewrites that instruction: 19,330 times in one app. [Native libraries](docs/en/guides/bibliotecas-nativas.md)
- **An idle React Native app is not idle.** It asks for a callback on every frame, even with nothing to draw. The same idle work showed up as anything from 0.8% to 3.1% of a core, depending on the clock speed macOS chose. We now count instructions. [Performance](docs/en/guides/desempenho.md)
- **A default macOS timer can cost half a frame.** Switching two waits to precise timers took one app's scrolling from 56 to 60 fps, and a button animation from 30–44 to 60. [Window and frames](docs/en/guides/janela-e-quadros.md)
- **Loading Chromium into a running process can crash it.** It replaces the allocator for the whole process and assumes there is one thread. With a VM already running, 5 of 70 launches crashed. The fix is the one Chrome uses: install a placeholder before the first thread starts. [WebView on CEF](docs/en/guides/webview-sobre-cef.md)
- **Without a developer certificate, changing one byte of a program loses its Keychain items.** macOS identifies an ad hoc signed program by its hash. The launcher is a tiny program meant never to change, and everything that does change stays outside its signature. If it does change, even by being rebuilt with other tools, saved credentials no longer open. [Isolation and secrets](docs/en/guides/isolamento-e-segredos.md)

## Where it is going, and how to help

ART's fast interpreter, `nterp`, came in on 2026-12-24 and cut the instructions an idle Orca Mobile runs [by 54%](docs/medicoes/degrau-j.md). The JIT, on by default since 2026-12-28, cut what was left by another 45%. Next are Windows and Linux.

If you work with a coding agent, [`AGENTS.md`](AGENTS.md) tells it the rules of the project. Good places to start:

| Task | Size | Where |
|---|---|---|
| Run it on another Mac and report what breaks, with the model and macOS version | Small | [Try it](#try-it) |
| Download the Android projects a few at a time instead of one by one | Small | `scripts/baixar-aosp` |
| Load libraries that use `DT_RELR` relocations | Medium | `crates/loader` |
| Show a toast | Medium | `ServicoDeNotificacoes.kt`, `SessaoDeJanela.kt` |
| Write a small Jetpack Compose app and list what it asks for | Medium | `apps` |
| Open a second Activity of the same app | Large | `ServicoDeTarefas.kt` |
| Show the content of a `SurfaceView` | Large | [ADR 0015](docs/adr/0015-camada-da-janela-e-superficie-do-runtime.md) |

`./verificar` runs the formatting, tests and rules the project uses. It needs a few more tools, which `scripts/conferir-ferramentas --tudo` lists. `git config core.hooksPath .githooks` runs its quick part on every commit. To send a change, read [CONTRIBUTING](CONTRIBUTING.md) and open a pull request to `main` from a branch. Report vulnerabilities [in private](SECURITY.md). It is merged after `./verificar` passes on a Mac. The [project docs](docs/README.md), in Portuguese, explain how the work is organised. Most of the code was written by coding agents working in parallel, and [a guide](docs/en/guides/agentes-em-paralelo.md) tells how.

## License

Our code is [MPL-2.0](LICENSE). You can use it in any project, including a closed one. If you distribute changed versions of our files, you must make their source available to whoever receives them.

The patches, and the files adapted from other projects, keep the license of what they change. [`NOTICE`](NOTICE) lists them. [`fontes.json`](fontes.json) lists what the build downloads, and [`THIRD_PARTY.md`](THIRD_PARTY.md) has the notices a binary has to show.

A built runtime also contains code under other licenses, including GPLv2 with the Classpath Exception (Android's Java library) and LGPL (inside CEF). Read the [license guide](docs/en/guides/licencas.md) before you distribute binaries.

## Independence

This project is not affiliated with, endorsed by or sponsored by Google, Apple or the makers of Orca. Android is a trademark of Google LLC. Other names belong to their owners.
