# WebView on CEF

This guide explains how an Android app's `android.webkit.WebView` shows a page on macOS, without the Android around it. It covers the choice of engine, the connection to the framework, the processes, drawing in the window, the page's network, input and cost.

Status: in `main`, an app with a `WebView` serves its own page by interception, exchanges messages with it, gets keyboard, clicks and scrolling through to it, and follows the window's size; the page can't reach the network.

## The problem

`WebView` is the Android class that shows a web page inside an app. It does almost nothing by itself. The framework (the Java code of the Android API) forwards each method to a **provider**, an object that on a device comes from the WebView package, a system APK with Chromium inside ([research](../../pesquisa/webview-cef.md#como-uma-chamada-chega-ao-provider)).

The Runtime doesn't have that package. It runs the app as a macOS process, with no virtual machine, using the real ART (the machine that executes DEX, Android's bytecode) and framework from AOSP (Android's open source code). The framework classes come precompiled, and ART is compiled from source ([ADR 0006](../../adr/0006-origem-do-framework.md)). Someone has to play the provider's part.

There is one more requirement. The anchor app, Orca Mobile, serves its terminal page by **interception**: the page has an `https` address that doesn't exist on the network, and the app answers its requests. Without interception, the app doesn't work ([Step 4](../../roadmap/degrau-4-webview.md#contexto)).

## Why CEF, and not Android's WebView or macOS's

CEF (Chromium Embedded Framework) is Chromium packaged as a library, to be embedded in another program. Three approaches were compared ([ADR 0005](../../adr/0005-webview-sobre-cef.md)):

| Approach | Why it was chosen or not |
|---|---|
| Chromium's WebView for Android, loaded like the APK's libraries | Turned down. It pulls in Android's native graphics stack (EGL, GLES, hardware buffers), which would greatly widen the translation to macOS |
| `WKWebView`, macOS's embedded browser | Turned down. It can't intercept `https` requests, and it would behave differently on each system |
| CEF, built for the machine's own system | Chosen. It has interception and delivers the page as a GPU texture |

The price is clear. The glue between `android.webkit` and CEF didn't exist publicly and was written in the project. An app with a `WebView` is no longer a single process. Behaviour can differ from Android's WebView in ways that only show up app by app.

## The provider goes in without replacing a framework class

The framework keeps the provider in a private field, `WebViewFactory.sProviderInstance`. If the field is already filled, the framework returns it without looking for any package. The Runtime fills that field, and its neighbour `sPackageInfo`, while preparing the app process ([`WebViewDoRuntime.kt`](../../../services/src/main/kotlin/apkruntime/servicos/WebViewDoRuntime.kt), [ADR 0024](../../adr/0024-provider-de-android-webkit-no-runtime.md)).

What gets registered there is an empty object. It only opens `webview.jar` and the native library on the first call, and an app with no `WebView` loads none of it. `webview.jar` has a class loader of its own, like the WebView APK on Android.

Two alternatives were turned down: replacing `WebView` or `WebViewFactory` with the project's own classes, which would mean redoing the replacement for every Android version; and simulating the whole WebView package, which takes an APK, a service and a special loading path to arrive at the same field.

### AndroidX comes in another way

Many apps don't only call the framework. The `androidx.webkit` library has functions such as `addWebMessageListener`, and it doesn't use the framework's provider. It looks up a class by name in the provider's class loader and talks to it through `InvocationHandler`, a Java object that takes any method call.

Both sides redo the call by the method's name. The Runtime doesn't carry a copy of the AndroidX interfaces ([`PonteDoAndroidX.kt`](../../../services/src/webview/kotlin/apkruntime/webview/PonteDoAndroidX.kt)). It advertises only two features, `WEB_MESSAGE_LISTENER` and `DOCUMENT_START_SCRIPT:1`. AndroidX refuses the others to the app, as it does with an old WebView.

### What isn't supported fails by name

The provider's base classes are generated from the framework. Every method the provider doesn't override throws an error with the API's name. Nothing returns success without doing the work. The list of what is supported came from reading `react-native-webview` 14.0.1 and the anchor app's page module, method by method ([table](../../pesquisa/webview-cef.md#tabela)). `addJavascriptInterface` is refused on purpose: `react-native-webview` only calls it when the message listener is missing, and here it isn't.

## A single message loop, on the main thread

On macOS, the window and the keyboard live on the **main thread**, which runs a loop waiting for events (`[NSApp run]`). CEF also demands that thread. Two loops don't fit on it.

The planned direction was external pump mode (`external_message_pump`), in which the app calls CEF when CEF asks. It failed on two counts. CEF doesn't announce all deferred work, and its sample program makes up for that by polling 30 times a second. And each call can spin for up to 10 ms with nothing to do. Both break the project's rule of spending no CPU while idle.

The solution was to turn it around. At the first `WebView`, the Runtime stops its own loop and calls `CefRunMessageLoop` on the same thread. That loop runs the same `[NSApp run]`, with Chromium's event sources registered in it ([`motor.cc`](../../../glue/cef/motor.cc), [ADR 0022](../../adr/0022-motor-das-paginas-no-processo-do-app.md)). The process's `NSApplication` is created from the start with the subclass Chromium requires, because it can't be swapped later.

CEF's events go to the app through a queue, which an app thread reads by blocking. No CEF thread ever enters ART.

## Three processes instead of seven

In its default configuration, CEF opened seven processes, counting the app's. The Runtime got it down to three ([measurement](../../adr/0022-motor-das-paginas-no-processo-do-app.md#o-que-foi-medido)):

```mermaid
flowchart LR
    subgraph app["App process"]
        art["ART and framework"]
        motor["CEF engine"]
        gpu["Chromium GPU"]
        rede["Chromium network"]
    end
    motor --> pagina["Page helper (renderer)"]
    motor --> arm["Storage helper (StorageService)"]
```

| Configuration | Processes | Memory, engine only |
|---|---|---|
| CEF default | 7 | 219 MB |
| GPU in the app process, no spare process | 4 | 148 MB |
| GPU and network in the app process (the one chosen) | 3 | about 120 MB |

Putting the GPU and network in the app process copies what Android's WebView does. All pages share one helper process, limited by `renderer-process-limit=1`. The storage service has no option to run inside the app.

The switches that turn off Chromium processes and services aren't a stable interface. One of them can vanish in a new version without warning. So the test checks effects, not names: how many processes there are, whether the Keychain was touched, how many connections went out, which files were written and how much CPU is spent ([`teste_cef.py`](../../../scripts/teste_cef.py)). The same list turns off anything that would open a macOS dialog or write outside the app's folder, such as Chromium's Keychain item, notifications and component updates.

Closing the app ends the helpers, after the engine has written what the pages stored ([below](#closing-without-losing-what-the-page-stored)). The pace also drops when nobody can see the page: with the window covered or minimised, it draws 4 times per second, while still being visible as far as the page itself can tell ([`pagina.cc`](../../../glue/cef/pagina.cc)).

## The process's memory allocator gets replaced

When the CEF library loads, Chromium replaces the memory allocator of the whole process. The **allocator** is what serves `malloc` and `free`. On macOS it is a list of **zones**. Chromium takes the system's zone off the list, puts its own at the front, and puts the system's back. It assumes there is only one thread.

In the Runtime, the VM is already running with many threads. If one of them calls `free` in between, the system can't find the owner of the address and the process crashes. The crash appeared in 5 out of 70 launches, always in a `free` or `malloc` on a VM thread. No single run showed the defect ([findings](../../roadmap/degrau-4-webview.md#descobertas)).

Chrome has a way out for itself, which CEF doesn't offer to those who use it. The Runtime repeats it: before creating the second thread, it puts a provisional zone at the front, one that only forwards to the system's and has the name Chromium recognises. When it loads, Chromium replaces that zone, and the system's never leaves the list ([`zona_de_alocacao.rs`](../../../crates/host/src/zona_de_alocacao.rs)). This applies to every app with a window, because at that point there is no knowing whether it will use a `WebView`. The cost is one extra call per allocation.

After the first `WebView`, the process's memory, including that of ART and of Skia (Android's drawing library), comes from Chromium's allocator. Native code that inspects zones needs to know that.

## The page is a Layer behind the window, seen through a cut-out

The app's drawing and the page's drawing are separate. The page doesn't go through the View hierarchy. It is a **Layer** of its own inside the native window, behind the Layer of the app window that holds the `WebView`. The `WebView` opens a transparent cut-out in its place, as `SurfaceView` does on Android. A bar or menu the app draws on top stays on top ([ADR 0023](../../adr/0023-camada-da-pagina-atras-da-janela-do-app.md)). The Layer model is described in [window and frames](janela-e-quadros.md).

CEF draws off screen and delivers each frame in an **IOSurface**, an in-memory image that the GPU shares between processes. The final composition is done by Core Animation, on the GPU.

Three approaches failed or were set aside:

| Attempt | Why not |
|---|---|
| Copying the texture into the app's `Canvas` | The app draws on the CPU. Every frame of the page would redraw the whole window |
| Putting CEF's texture directly in the Layer, without a copy | The texture is only valid during the call, and the next write doesn't wait for the system to let go of it. The window showed half-drawn frames |
| Clipping the page around the app's Views | The Runtime would have to know the shape of every View covering the page |

What works is copying, on the CPU, only the area that changed into a buffer belonging to the page ([`paginas.rs`](../../../crates/host/src/hospedeiro/paginas.rs)). A static page delivers no frames at all. The drop-down list of a `<select>` is another Layer of the same page ([`pagina.cc`](../../../glue/cef/pagina.cc)).

The page can be born before the window. The app creates the `WebView` in `onCreate`, and the window only opens later. The host layer required the window, and the app crashed in 6 out of 100 launches. Now the position and the last frame are kept until it exists.

The cut-out has limits. A `WebView` with a transparent background shows the window's colour, not the Views behind it. Rotation, animated scaling and transparency of the whole `WebView` don't reach the page.

## Request interception

Every request from the page becomes an event for the app. The provider calls `shouldInterceptRequest` on background threads and returns the status, headers and body to the engine, the body in parts. The engine holds at most 1 MiB not yet read, and the page's reading holds back the rest ([`requisicoes.cc`](../../../glue/cef/requisicoes.cc), [`ProvedorDaPagina.kt`](../../../services/src/webview/kotlin/apkruntime/webview/ProvedorDaPagina.kt)).

**The number of threads is unlimited, and it has to be.** With a limit of 12, responses that never finished stopped every `WebView` in the process. Not even the navigation that would cancel them could move forward, because the engine only cancels them when the next document comes in, and that document needed a thread ([report](../../../evidencias/degrau-4/relatorio-webview.md#revisão-independente)).

What the app doesn't intercept fails with `ERR_INTERNET_DISCONNECTED`. There is one exception: `file:///android_asset/` is read from the app's APK, as on Android. Any other `file:` fails with `ERR_ACCESS_DENIED`.

`loadDataWithBaseURL`, a document handed over ready-made in memory, comes through here too. The engine navigates to the base address, and the provider answers that request. A `data:` address would do the same, but Chromium limits it to 2 MB ([`DadosEmMemoria.kt`](../../../services/src/webview/kotlin/apkruntime/webview/DadosEmMemoria.kt)).

### The page can't reach the network

The app's network and the page's network are different paths. Chromium doesn't go through the Runtime's facade libc, where the app's network rules apply. So the page is closed off in every case. Interception refuses whatever the app doesn't serve, and a name resolver rule (`MAP * ~NOTFOUND`) blocks what doesn't pass through it, such as WebSocket and WebRTC. The test counts the process's connections and DNS queries, and there are zero. See [network and certificates](rede-e-certificados.md).

## Messages and start scripts

A **start script** runs in each document before any of the page's scripts. The anchor app depends on this to block the page's network access. The message rules and the scripts run in the page process, when each document's JavaScript context is created, iframes included ([`renderizador.cc`](../../../glue/cef/renderizador.cc)). A load waits for the page process to confirm the rules in force. The origin of each message is checked again in the app process, the more trustworthy side.

What the app reads inside a callback has to be right at that moment. Chromium updates `canGoBack`, `getProgress` and the title after the load-finished notice, and `react-native-webview` reads them during that notice. The engine sets them right before sending it.

## The MIME type map didn't know `svg` or `wasm`

This defect wasn't CEF's. A **MIME type** is the name of a file's format, such as `image/svg+xml`. `MimeTypeMap` and `URLConnection.guessContentTypeFromName` didn't know `svg`, `woff2`, `wasm` or `apk`, in any app. libcore (Android's Java library) ships a minimal map, and on Android the full one is installed by the process startup code (`RuntimeInit`). The Runtime doesn't go through that. Both steps were missing: the framework converter threw away the map's data, and nobody installed the map. Now the app process does the installation ([`ProcessoDoApp.kt`](../../../services/src/main/kotlin/apkruntime/servicos/ProcessoDoApp.kt)).

The lesson goes beyond `WebView`: whatever Android does at process startup has to be tracked down and repeated. There are more cases in [the framework without the system](framework-sem-o-sistema.md).

## Copy and paste with Command

On macOS, copy is Cmd+C. In a terminal, Ctrl+C interrupts the program. The two have to reach the page as different keys. In the first test, Cmd+V arrived as Ctrl+V.

Android's Views receive Cmd+C, V, X and A as Ctrl, so that native fields work. The page receives the key with the Meta modifier, which is Command's ([`VistaDaPagina.kt`](../../../services/src/webview/kotlin/apkruntime/webview/VistaDaPagina.kt)). In Chromium for macOS, the editing shortcuts come from the system menu, which the Runtime doesn't use. So the engine handles A, C, V, X, Z and Y when the page didn't use the key ([`pagina.cc`](../../../glue/cef/pagina.cc)).

Clicks reach the page as touches. Wheel and trackpad scrolling arrives as scrolling. The pointer is macOS's, and the pointer icon the page asks for has no effect.

## Chromium's sandbox inside the app's profile

The **sandbox** is the macOS rule that limits what a process can reach. Chromium puts its helpers in its own. The Runtime puts the whole app in a profile of its own, and macOS won't apply one sandbox on top of another. There are two cases:

- **App opened from an Installation:** the helpers inherit the app's profile, and Chromium's is turned off. The page can reach whatever the app can.
- **Outside the profile:** Chromium's is mandatory. The helper checks which case it is in and won't run with neither ([`auxiliar.cc`](../../../glue/cef/auxiliar.cc)).

Inside the profile, Chromium only found its helpers once its bundle identifier became the **Launcher**'s (the thin macOS app that represents the Android app). Whoever opens the app prepares a minimal bundle with that identifier ([`lancamento.rs`](../../../crates/host/src/lancamento.rs)). The rest of the profile is in [isolation and secrets](isolamento-e-segredos.md).

The page's data stays inside the Installation. Cookies with an expiry date and `localStorage` last from one launch to the next. The cookies are encrypted with a fixed Chromium key, because the Keychain is turned off for it: anyone who can read the Installation can read them.

## Closing without losing what the page stored

Chromium doesn't write straight away. `localStorage` reaches the disk five seconds after the write, and cookies in up to thirty. On Android this never shows: the app's process stays alive after the screen closes. The Runtime used to exit as soon as the Activity finished, and whatever the page had just stored was gone.

Today the window disappears at once, and the process shuts the engine down before exiting ([ADR 0046](../../adr/0046-motor-das-paginas-desliga-depois-de-a-janela-sumir.md)). It writes the cookies, closes the pages, which writes `localStorage`, and ends. This holds for every way of closing, `System.exit` included. The deadline is 3.3 s, and a process that reaches it still keeps `localStorage`: the Runtime ends the page's process, and the storage service, which is another one, writes at once ([`fechamento.rs`](../../../crates/host/src/hospedeiro/fechamento.rs), [`teste_fim_da_pagina.py`](../../../scripts/teste_fim_da_pagina.py)).

The engine only shuts down while the main thread's loop is free. When macOS sends the quit event, AppKit runs another loop inside that one while it waits for the app's answer. So the Runtime handles that event itself ([`macos.rs`](../../../crates/host/src/hospedeiro/macos.rs)).

## Licence and redistribution

CEF's code is BSD, but the official library has parts under LGPL and MPL linked into it, among them part of Blink, the page engine. The Runtime's package redistributes the official CEF binary as a separate library, without altering the library, and leaves out whole files it doesn't use (the languages and software Vulkan). The obligations, and the exception the project made for this, are in [licences](licencas.md).

## Pitfalls

| Symptom | Cause | Fix |
|---|---|---|
| A crash in 5 out of 70 launches, in a `free` on a VM thread | Chromium replaces the allocator assuming a single thread | A provisional zone before the second thread ([`zona_de_alocacao.rs`](../../../crates/host/src/zona_de_alocacao.rs)) |
| The app crashed in 6 out of 100 launches | The page is born in `onCreate`, before the window exists | The page's Layer exists without a window ([`paginas.rs`](../../../crates/host/src/hospedeiro/paginas.rs)) |
| The page's grid broke with zero columns, 3 in 150 | The script runs before the page has a size | The test page waits for the size ([findings](../../roadmap/degrau-4-webview.md#descobertas)) |
| Half-drawn frames in the window | CEF's texture is only valid during the call | Copy the changed area ([ADR 0023](../../adr/0023-camada-da-pagina-atras-da-janela-do-app.md)) |
| Double scrolling on a Retina display | CEF counts in points, but the scroll position comes in pixels | Convert the position, and test at scales 1 and 2 ([findings](../../roadmap/degrau-4-webview.md#descobertas)) |
| Every `WebView` stops | A thread limit for requests, with stuck responses | No limit ([`ProvedorDaPagina.kt`](../../../services/src/webview/kotlin/apkruntime/webview/ProvedorDaPagina.kt)) |
| An `onPageFinished` from an old load, 1 time in 34 | The error page comes up in another process and finishes late | The engine discards the late notice ([`pagina.cc`](../../../glue/cef/pagina.cc)) |
| Crash when the engine shuts down, 35 in 40 with a page that has just loaded | A frame still on its way in the GPU finishes after Chromium has taken down whoever would receive it | One last, empty page: the engine shuts down when its frame arrives ([`motor.cc`](../../../glue/cef/motor.cc)) |
| `localStorage` and cookies just written were gone after closing | The process exited with the engine running, and Chromium writes later | The engine shuts down before the process exits ([`fechamento.rs`](../../../crates/host/src/hospedeiro/fechamento.rs)) |
| Going back didn't call the app | Chromium's back/forward cache keeps the page alive | Cache turned off, as in Android's WebView ([`motor.cc`](../../../glue/cef/motor.cc)) |
| Cmd+V arrived as Ctrl+V | Command was translated to Ctrl in the page as well | Meta for the page, Ctrl for the Views ([report](../../../evidencias/degrau-4/relatorio-webview.md#revisão-independente)) |
| `svg` and `wasm` have no type | The full MIME map wasn't installed | [`ProcessoDoApp.kt`](../../../services/src/main/kotlin/apkruntime/servicos/ProcessoDoApp.kt) |
| The app saw a page with nothing to scroll | CEF's JSON reader returns 0 when asked for a fraction from an integer value | Check the type before reading ([`pagina.cc`](../../../glue/cef/pagina.cc)) |

## Measured numbers

Measured on the project's MacBook (10 cores, arm64), with the 360 x 640 test window at scale 1 and the test app's small page, on 2026-12-23, unless stated otherwise.

| What | Value | Where it was measured |
|---|---|---|
| Idle memory footprint, three processes added up | 171.9 MB | [Step 4](../../medicoes/degrau-4.md) |
| Of which app process, page helper and storage helper | 122.0, 30.8 and 19.1 MB | [Step 4](../../medicoes/degrau-4.md) |
| Sum of each process's peak | 284.7 MB | [Step 4](../../medicoes/degrau-4.md) |
| Idle CPU, with a focused field | 0.36% of a core | [Step 4](../../medicoes/degrau-4.md) |
| All processes gone after closing, on 2026-12-29 | 0.71 s | [Step 4](../../medicoes/degrau-4.md#2026-12-29-o-que-a-página-guarda-ao-fechar) |
| Runtime package and, within it, the CEF folder | 480 MB and 280 MB | [Step 4](../../medicoes/degrau-4.md) |
| Opening, in the 2026-12-24 acceptance check | 1.8 to 3.3 s | [acceptance check](../../roadmap/degrau-4-webview.md#a-conferência-de-2026-12-24) |
| Animation in the page, visible and covered | 9 to 15% and 1.1% of a core | [report](../../../evidencias/degrau-4/relatorio-webview.md#revisão-independente) |

## Still unanswered

- Retina displays: memory was only measured at scale 1. A scale-2 display has four times the pixels. With one terminal open in Orca Mobile, the measured total was 451 MB ([Step 6](../../medicoes/degrau-6.md)).
- Copying on the CPU with the whole page changing all the time hasn't been compared with a copy on the GPU.
- WebGL, video, audio, camera, downloads, site permissions and browsing the open internet are out of scope ([Step 4](../../roadmap/degrau-4-webview.md#fora-do-escopo)).
- Emoji from the macOS panel, trackpad inertia and moving between displays haven't been checked by a person.
- Two history entries with the same address, one handed over ready-made and the other not, both show the newer one. `file:///android_res/` fails, although Android supports it.
- A `WebView` open for a long time inside the profile, with a large page, hasn't been tested.
- The user has to be able to replace the CEF library. With a developer signature, that depends on keeping library validation turned off in the processes that load it ([report](../../../evidencias/degrau-4/relatorio-webview.md#o-que-as-próximas-etapas-precisam-saber)).
- Until a document's first paint with content, Chromium discards touches and clicks. A test that acts at that very instant is talking to the old page.
- An app that is force-quit, or that calls `exit` from a native library, still loses what the page wrote in the last few seconds.

## Read more

- [Step 4](../../roadmap/degrau-4-webview.md): goals, findings and acceptance check.
- [ADR 0022](../../adr/0022-motor-das-paginas-no-processo-do-app.md): the engine, the loop, the processes and the allocator.
- [ADR 0023](../../adr/0023-camada-da-pagina-atras-da-janela-do-app.md): the page behind the window.
- [ADR 0024](../../adr/0024-provider-de-android-webkit-no-runtime.md): the provider.
- [ADR 0046](../../adr/0046-motor-das-paginas-desliga-depois-de-a-janela-sumir.md): closing.
- [APIs and licences](../../pesquisa/webview-cef.md): the table of what is supported.
- [`glue/cef`](../../../glue/cef/motor.cc) and [the provider](../../../services/src/webview/kotlin/apkruntime/webview/Fabrica.kt): the code.
- [`apps/hello-webview`](../../../apps/hello-webview/src/main/kotlin/apkruntime/hellowebview/MainActivity.kt): the test app.
