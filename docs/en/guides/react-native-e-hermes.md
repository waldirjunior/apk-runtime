# React Native and Hermes on the Android framework, on macOS

This guide explains what a React Native app asks of Android, what the Runtime was missing for one to reach its first screen and respond to touch and typing, and how much that costs.

Status: in `main`, the React Native 0.88 template and the official Orca Mobile open, draw and respond to clicks, scrolling and text, and Orca Mobile pairs and uses the terminal; Java runs on ART's fast interpreter, and the JIT compiler is not in `main`.

## The problem

React Native is a library for writing apps in JavaScript that draw with the system's native components. In an Android APK it has three parts:

- **Hermes**, the JavaScript engine. The app ships its program already compiled to Hermes bytecode.
- **C++ code**, in `.so` libraries: **Fabric** (the system that builds the component tree on screen), **JSI** (the interface through which JavaScript calls C++ directly, without serialising messages) and **TurboModules** (native modules loaded when used).
- **Java and Kotlin code**, which creates the Android Views and talks to the system services.

The Runtime reimplements none of the three. It runs the real ART (Android's Java virtual machine) and framework from AOSP (Android's open source code) in one process per app, with no virtual machine or emulator ([overview](visao-geral.md)). The framework classes come precompiled, and ART is compiled from source ([ADR 0006](../../adr/0006-origem-do-framework.md)). The work lies in giving that code what it expects around it: loadable libraries, system services, a window, a frame clock and input.

```mermaid
flowchart LR
    JS["JavaScript in Hermes"] -->|"JSI"| CPP["Fabric and TurboModules in C++"]
    CPP -->|"JNI"| J["Views and modules in Java"]
    J --> FW["AOSP framework"]
    FW --> SF["Stand-in services in the same process"]
    FW --> H["Host layer: window, input, frames"]
```

A stand-in service is an object in the process itself that answers in place of an Android system service. It supports only what the app's path asks for and fails by name on the rest. The host layer is the part of the Runtime that talks to macOS.

## What came first: the libraries and SoLoader

SoLoader is React Native's native library loader. It looks for files in Android folders, reads each one's dependencies and only then asks for the load. In a test done early in the project, with a tool that already existed, the anchor app died at this point, because there was no `libdl.so` file ([ADR 0018](../../adr/0018-nomes-e-arquivos-das-bibliotecas-nativas.md)). The anchor app is the one that defines the project's first release, Orca Mobile.

The Runtime has its own ELF loader, stand-in files in `/system/lib64` and shims for the system functions ([native libraries](bibliotecas-nativas.md)). Step 2 built all that, and Step 3, the React Native one, didn't have to change anything in the loader or the shims ([what was missing](../../roadmap/degrau-3-react-native.md#o-que-faltou-na-ordem-em-que-apareceu)). A Step is one app in a sequence of increasing difficulty that the Runtime has to run.

Three details of SoLoader matter:

- **Merged libraries.** React Native combines several libraries into `libreactnative.so` and `libhermestooling.so`. The app's SoLoader calls each one's `JNI_OnLoad` through a native method that the merged library registers ([findings](../../roadmap/degrau-2-biblioteca-nativa.md#o-loader)).
- **The first folder is enough.** SoLoader tries the extracted libraries folder first, and then the inside of the APK. The Runtime's loader doesn't load from inside the APK.
- **Cascading failure.** When a library doesn't load, SoLoader extracts everything again and retries. The reason is in the first `dlopen failed` message in the log ([loader report](../../../evidencias/degrau-2/relatorio-loader.md#o-que-as-próximas-etapas-precisam-saber)).

## What Hermes needs

Hermes is a C++ library like the others, and what it asks for are bionic functions (Android's libc). In the survey of the anchor app's libraries ([Android surface](../../pesquisa/orca-mobile-superficie-android-completo.md)), it uses semaphores, `sigaction`, `setjmp`, `getrusage`, the time zone through `tzset`, `madvise` and files in `/proc/self`. Two points:

- The shims refuse `sigaction` for the signals ART handles. Hermes sets `SIGPROF`, which isn't one of them ([ADR 0019](../../adr/0019-shims-de-bionic-em-duas-camadas.md#consequences)).
- In Hermes, `Date` uses libc and `Intl` uses Java. Both have to answer with the same time zone. Java only knew GMT, because the time zone database wasn't where Android 16 looks for it, and that was fixed ([Step 5](../../roadmap/degrau-5-orca-tela-inicial.md#o-que-mais-se-viu-no-runtime)).

The React Native and Hermes libraries in the official template have the same build-id (the binary's identification) as those in the anchor app ([the app](../../roadmap/degrau-3-react-native.md#o-app)). What the template proved holds for the binary the anchor app uses.

## Fabric and JSI needed no adaptation; the framework around them did

JSI and Fabric are C++ inside the app's libraries. They call Java through JNI, and that goes through the loader's bridge. Not a line of React Native or of the app was changed for the Runtime ([the app](../../roadmap/degrau-3-react-native.md#o-app)).

What got stuck was the framework and the services around it. In the template, in the order it appeared ([full table](../../roadmap/degrau-3-react-native.md#o-que-faltou-na-ordem-em-que-apareceu)):

- The AppCompat library asks the package manager for component information from the manifest.
- `ViewRootImpl`, the root of each window, asks for manifest properties and for priority for RenderThread (the thread that draws).
- React Native queries the `uimode` service, and each touch on a `Pressable` asks the `audio` service for the touch sound.
- A text field asks to show the on-screen keyboard. The Runtime refuses, because there is no on-screen keyboard.
- The clipboard needed a service on top of macOS's.

Code that asks for a service and accepts its absence carries on without an error. `connectivity`, `autofill` and `accessibility` were on that list in Step 3. How the framework runs without a complete Android system is in [the framework without the system](framework-sem-o-sistema.md).

## The first screen: React Native's own notice is misleading

Step 3 marked the first frame by React Native's `CONTENT_APPEARED` notice. Checking by image showed an empty window. The notice goes out when the root receives its first View, and the `SafeAreaProvider` component only mounts its children once it knows the screen's margins. A frame is a complete image of an app window, delivered for display.

The marker became the frame delivered after the screen's title goes into it, and the test compares the image with a reference ([what the first frame is](../../roadmap/degrau-3-react-native.md#o-que-é-o-primeiro-quadro), [test](../../../tests/degrau-3-react-native/integracao_do_app.py)). Anyone measuring React Native startup in a new environment should check the image, not just the event.

How the frame gets to the macOS screen is in [window and frames](janela-e-quadros.md).

## Touch, scrolling and typing

The host layer converts macOS events into Android events. What the tests and the app asked for:

- **Shift, Ctrl and Alt as keys.** Selecting text with Shift and the arrows didn't work in any field. The framework counts on the event of the Shift key itself.
- **Scrolling.** The trackpad gives points, and the mouse wheel gives lines. The Runtime delivers whole pixels in a mouse scroll event and keeps the fraction. The inertia is macOS's, because the mouse the Runtime declares doesn't turn on Android's inertia ([scrolling](../../roadmap/degrau-3-react-native.md#d35-rolagem)).
- **Clipboard.** Only pasting reads the contents. "Is there text?" questions use the types, without reading. Cmd+A, C, X and V reach the app as Ctrl ([clipboard](../../roadmap/degrau-3-react-native.md#d37-área-de-transferência)).
- **Pointer.** On every mouse event, the framework asks for an input channel token and a pointer icon. The Runtime provides the token and refuses the icon: the pointer is still the macOS arrow.

The tests produce the input from inside the app process itself, with no system permission and without taking focus. They type "ação é útil", delete, select and replace ([testing a runtime](testar-um-runtime.md)).

The anchor app's terminal screen is a page in a WebView, not a React Native component ([WebView on CEF](webview-sobre-cef.md)). Control keys, pasting and resizing in it were tested against a test server ([pairing report](../../../evidencias/degrau-6/relatorio-do-pareamento.md)), and the project owner accepted them with the real Orca ([Step 6](../../roadmap/degrau-6-primeira-entrega.md)).

## Expo modules and Orca Mobile

Expo is a set of tools and modules on top of React Native. Orca Mobile uses Expo SDK 58. Its modules are libraries and Java classes that ask for things a template doesn't. The official APK opens with no change to it and no code in the Runtime specific to it ([Step 5](../../roadmap/degrau-5-orca-tela-inicial.md#descobertas)).

What the modules and Firebase asked for ([full table](../../roadmap/degrau-5-orca-tela-inicial.md#d54-o-que-o-app-pediu)):

| Who asks | What was missing | The Runtime's answer |
|---|---|---|
| `expo-task-manager` | The application's `meta-data`; without it the app quit | Read from the manifest |
| Firebase, ML Kit, `androidx.startup` | Content providers published before `Application.onCreate` | Delivered by the activity manager |
| `expo-secure-store` | The `AndroidKeyStore` key vault | A vault on top of the Keychain ([isolation and secrets](isolamento-e-segredos.md)) |
| AsyncStorage | Android's SQLite | AOSP's SQLite, built into the Runtime ([ADR 0037](../../adr/0037-sqlite-do-aosp-no-libandroid-runtime.md)) |
| `expo-notifications`, Firebase | Permissions and notifications | Decided from the manifest, without asking ([ADR 0038](../../adr/0038-permissoes-decididas-pelo-manifesto-sem-perguntar.md)) |
| The app's theme | The system's night mode | The macOS appearance |

Play Services, Google's set of services, is reported as absent. The Runtime doesn't imitate it.

Two cases call for care. The `libexpo-modules-v2.so` library only loads through the app's code: its `JNI_OnLoad` looks up a class that asks for a merged library, and a direct `System.load` kills the process, as it would on Android ([findings](../../roadmap/degrau-2-biblioteca-nativa.md#o-loader)). And `expo-secure-store` deletes the value when the framework answers that the key doesn't exist. That is why a vault that won't open throws a different exception ([ADR 0030](../../adr/0030-cofre-de-chaves-com-chave-mestra-no-keychain.md)).

## What it costs: Java doesn't come compiled

Java starts in nterp, ART's fast interpreter, and the JIT compiles what runs most while the app runs ([study](../../pesquisa/desempenho-do-java.md), [performance](desempenho.md)). Nothing comes compiled from installation, as it would on Android. React Native's C++ code and Hermes don't depend on that.

Two consequences show up in an idle React Native app:

- React Native asks for a callback on every frame while the Activity is resumed, even with nothing to mount. JavaScript's `setTimeout` calls depend on that callback too ([idle CPU](../../roadmap/degrau-3-react-native.md#cpu-parado)). Android does the same, and here each round costs more.
- With the window covered or minimised, the frame clock ticks every 250 ms, and the app stays resumed. Pausing the Activity would make the app close connections, as if it had gone to the background ([ADR 0032](../../adr/0032-relogio-de-quadros-lento-com-a-janela-coberta.md)). The price is that a timer can be late by up to about 265 ms.

Class verification was costly too. Android verifies the system classes when it builds the boot image, which the Runtime doesn't have. A patch skips verification only for the classes on the boot classpath, the set of system classes that sits in the Runtime's folder, where the app can't write ([`art/0066`](../../../patches/art/0066-verificar-so-as-classes-do-app.patch)). What decides is the DEX file (Java bytecode) the class comes from. The first version decided by class loader, and an app can also define a class in the system's loader.

## Pitfalls

| Symptom | Cause | Fix |
|---|---|---|
| Empty window at the "first frame" | `CONTENT_APPEARED` goes out before `SafeAreaProvider` mounts its children | Mark it by the content ([Step 3](../../roadmap/degrau-3-react-native.md#o-que-é-o-primeiro-quadro)) |
| Selecting with Shift and arrows doesn't work | Shift wasn't arriving as a key | The host layer sends the key ([Step 3](../../roadmap/degrau-3-react-native.md#o-que-faltou-na-ordem-em-que-apareceu)) |
| `NullPointerException` while the anchor app launches | `getApplicationInfo` without `metaData` | Read it from the manifest ([Step 5](../../roadmap/degrau-5-orca-tela-inicial.md#d54-o-que-o-app-pediu)) |
| `onConfigurationChanged` never runs | `ActivityThread` discards a configuration with no sequence number | The Runtime sends the number ([Step 5](../../roadmap/degrau-5-orca-tela-inicial.md#o-que-mais-se-viu-no-runtime)) |
| The app rejects the page the server sends, about 1 in every 14 pairings | A large Java array came with garbage after a collection: macOS's `madvise` doesn't zero | [`art/0086`](../../../patches/art/0086-objeto-grande-liberado-zerado-no-macos.patch) |
| A core 31% to 41% busy after the first key in a field | AppKit was trying to offer saved passwords, and the sandbox blocked the process that lists them | Turn the offer off ([`macos.rs`](../../../crates/host/src/hospedeiro/macos.rs)) |
| Scrolling below 60 frames per second | macOS was delaying the frame clock's ordinary timer | A precise timer ([fixes](../../pesquisa/desempenho-do-java.md#o-que-já-foi-corrigido)) |

## Measured numbers

The numbers are from a MacBook with an Apple M4 and macOS 26.7.5, with the JIT, on the package from `b3485a1`.

| What | Value | Where it was measured |
|---|---|---|
| Opening the template, files already in memory, to React Native's frame | 0.63 s | 2026-12-28 ([Step 3](../../medicoes/degrau-3.md)) |
| Opening Orca Mobile, files already in memory, to the home screen | 0.85 s | 2026-12-28 ([Step 5](../../medicoes/degrau-5.md)) |
| First run of a fresh copy of Orca Mobile | 5.00 s | 2026-12-28 ([Step 5](../../medicoes/degrau-5.md)) |
| Memory 30 s after opening: template and Orca Mobile | 137 MB and 181 MB | 2026-12-28 ([Step 3](../../medicoes/degrau-3.md), [Step 5](../../medicoes/degrau-5.md)) |
| Idle, in view: template and Orca Mobile | 6.6 and 8.7 million instructions per second; the goal is at most 25 million | 2026-12-28 ([Step 3](../../medicoes/degrau-3.md), [Step 5](../../medicoes/degrau-5.md)) |
| Scrolling: Orca Mobile and template | 60.0 and 59.4 frames per second | 2026-12-28 ([Step 5](../../medicoes/degrau-5.md), [Step 3](../../medicoes/degrau-3.md)) |
| Page transitions in Orca Mobile | 59.3 frames per second | 2026-12-28 ([Step 5](../../medicoes/degrau-5.md)) |
| UI thread per frame in the template, median: scrolling and animation | 1.5 ms and 0.9 ms | 2026-12-28 ([Step 3](../../medicoes/degrau-3.md)) |
| Delay of a 1 s `setTimeout` with the window covered | 56 to 74 ms | 2026-12-28 ([Step 3](../../medicoes/degrau-3.md)) |

## Still unanswered

- A cold launch, after restarting the Mac, was measured only once, in Orca Mobile: 2.26 s, for a limit of 3 ([First delivery](../../medicoes/primeira-entrega.md#a-abertura-a-frio)).
- Steps 3 and 5 are still "In progress": the manual check is missing, in the [acceptance script](../../roadmap/aceite-da-primeira-entrega.md).
- The anchor app's screen hasn't been compared with a real Android. The project owner accepted the look as it is.
- Camera, QR reading, audio and push notifications are outside the first release. The camera permission comes back denied.
- Posting a notification fails, and `CursorWindow` across processes doesn't exist.
- React Native without the New Architecture, and versions other than 0.88, haven't been tested.
- Once, opening the terminal went back to the project list, and the cause isn't known ([report](../../../evidencias/degrau-6/relatorio-do-pareamento.md#o-terminal-que-voltou-à-lista)).

## Read more

- [Step 3: React Native template](../../roadmap/degrau-3-react-native.md)
- [Step 5: Orca Mobile on its home screen](../../roadmap/degrau-5-orca-tela-inicial.md)
- [Java performance](../../pesquisa/desempenho-do-java.md)
- [The Step 3 app](../../../apps/rn-template/App.tsx) and [the Step 5 test](../../../tests/degrau-5-orca-tela-inicial/integracao_do_app.py)
- [ADR 0032: slow clock with the window covered](../../adr/0032-relogio-de-quadros-lento-com-a-janela-coberta.md)
- [Native libraries](bibliotecas-nativas.md)
