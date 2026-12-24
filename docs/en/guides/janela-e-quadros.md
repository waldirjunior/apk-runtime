# Window, drawing and frames

This guide explains how an Android app's screen appears in a macOS window, how input reaches the app, and what it took to get to 60 frames per second.

Status: apps open in a native window, draw on the CPU, take clicks, scrolling, keyboard and accented text, and resize; page transitions in Orca Mobile, the public app the project uses as its target, are still a few frames per second short.

## The problem

On Android, an app doesn't draw on the screen. It draws into a `Surface`, a queue of buffers, and another process, SurfaceFlinger, puts together the buffers of all the apps. `system_server`'s window manager says where each window goes. Input comes from the kernel through a dispatcher. None of these parts exists on macOS.

macOS has rules of its own. AppKit, the window library, only accepts windows and events on the process's main thread, and its loop never returns. A `CALayer` is the unit the system composes on the screen. An `IOSurface` is a block of memory that a `CALayer` displays without a copy.

The project puts everything that talks to the system behind one interface, the host layer ([`hospedeiro.rs`](../../../crates/host/src/hospedeiro.rs), [ADR 0014](../../adr/0014-camada-de-hospedeiro-da-janela.md)). It has a macOS implementation and a windowless one, for tests. How the framework gets as far as `onResume` is in [the framework without the system](framework-sem-o-sistema.md).

## AppKit keeps the main thread and the VM gets another

The process of an app with a window is an executable of its own ([`processo_do_app.cpp`](../../../glue/processo/processo_do_app.cpp)). It starts the host layer on the main thread, creates the VM on a second thread and leaves the main one in AppKit's loop. The second thread becomes Android's UI thread.

That thread's stack is 8 MiB. A new thread on macOS is born with 512 KiB, too little for the interpreter.

Running the VM on the main thread was turned down: the window would freeze whenever Java was busy.

```mermaid
flowchart LR
    subgraph P["Main thread"]
        W["NSWindow, menus, events"]
        L["CALayer with the IOSurface"]
    end
    subgraph U["UI thread"]
        F["Framework: input, layout, Choreographer"]
    end
    subgraph R["RenderThread"]
        S["Skia on the CPU"]
    end
    W -- "event queue" --> F
    F -- "display list" --> S
    S -- "frame in the IOSurface" --> L
```

## Skia draws on the CPU, straight into the IOSurface

The framework draws with `libhwui`, which uses Skia, Android's 2D drawing library. AOSP has a host `libhwui` with a CPU-only path, made for generating images. It took a buffer once and never delivered the result.

[Patch 0003](../../../patches/frameworks/base/0003-pipeline-de-cpu-entrega-quadros-a-janela.patch) makes that path take a buffer per frame, draw into it and deliver it. Not one line of drawing changes. The patch also reports the buffer's age, that is, how many frames ago it was used. With that, the framework only redraws the area that changed.

The buffer is an `IOSurface`. Delivering a frame means setting the `IOSurface` as the contents of the `CALayer`, on the main thread ([`macos.rs`](../../../crates/host/src/hospedeiro/macos.rs)). No pixel is copied between Skia and the window. There are up to three buffers per surface. A buffer is only reused once another has taken its place in the window and the system is no longer reading it.

For `libhwui` to reach those buffers, the Runtime implements `ANativeWindow`, the native interface of a `Surface` ([`superficie.cpp`](../../../glue/jni/superficie.cpp)). It also implements `SurfaceControl` and `BLASTBufferQueue`, the parts that on Android talk to SurfaceFlinger ([ADR 0013](../../adr/0013-fronteira-de-composicao-no-surfacecontrol.md)). Here the buffer goes straight to the window.

The project doesn't use the GPU to draw the app. Measurement showed that drawing isn't the bottleneck ([below](#getting-to-60-frames-per-second-was-hard)).

### Colours

A pixel in an Android `Bitmap` is RGBA, and the apps' native libraries read it in that order. On macOS, Skia uses BGRA by default. The build pins Skia to RGBA (`SK_R32_SHIFT=0` in [`CMakeLists.txt`](../../../compilacao/CMakeLists.txt)), and the `IOSurface` uses the same format. Nothing has to convert the frame, and Skia stays on its fast path ([ADR 0015](../../adr/0015-camada-da-janela-e-superficie-do-runtime.md)). Alpha is premultiplied.

## Each app window is a Layer

An Android app asks for several windows: the Activity's, dialogs, menus, the cursor handle. In the Runtime there is a single native window, and each app window is a Layer inside it ([`janelas.rs`](../../../crates/host/src/hospedeiro/janelas.rs)). Core Animation composes the Layers, without the Runtime redrawing.

The framework's own `WindowLayout` calculates where each one goes. Touches go to the right window by the rules of Android's input dispatcher. Opening an `NSWindow` for each dialog was turned down, because focus and touch would then follow macOS's rules.

This part wasn't planned. Clicking a field with text in it opens the cursor handle, which is a second window, and the app crashed ([Step 1](../../roadmap/degrau-1-app-kotlin-em-janela.md#janelas-por-cima-da-activity)).

A WebView's page is a Layer behind the window that contains it ([ADR 0023](../../adr/0023-camada-da-pagina-atras-da-janela-do-app.md), [WebView on CEF](webview-sobre-cef.md)). `SurfaceView` leaves its area empty, and the app carries on.

## Input

Everything the window receives goes into a single queue, in order of arrival ([`eventos.rs`](../../../crates/host/src/hospedeiro/eventos.rs)). The UI thread watches that queue the way Android watches the input channel.

**Clicks and scrolling.** The left button becomes a touch. AppKit counts the Y axis from the bottom up, in points, and the Runtime converts to pixels from the top. The `MotionEvent` and `KeyEvent` objects are AOSP's, compiled from `libinput` with a [small patch](../../../patches/frameworks/native/0001-input-sem-parcel-no-macos.patch). Rewriting the roughly 50 native methods of `MotionEvent` was turned down. The wheel and the trackpad become mouse scrolling, with macOS's inertia.

**Text and keys take two paths.** Each key goes through macOS's text input system, which composes the accent and returns the finished text. The Runtime delivers the text to the focused View through `InputConnection`, as an Android keyboard would ([`ServicoDeEntradaDeTexto.kt`](../../../services/src/main/kotlin/apkruntime/servicos/ServicoDeEntradaDeTexto.kt)). Enter, Backspace, arrows and shortcuts go as `KeyEvent`. With no editor in focus, text turns into keys. Nothing arrives by both paths.

Three defects turned up. An accent waiting for its letter swallowed Enter and the arrows. Releasing Command before the letter left the key stuck. And when the app cleared the field after sending, the text typed right afterwards was lost.

**Shortcuts and menus.** On the Mac you copy with Command, and on Android with Ctrl. Command with A, C, X and V reaches the app as Ctrl. Other Command shortcuts arrive with the Meta key. The macOS menu bar is minimal: quit, close and minimise. The app's own menus are app windows.

**Clipboard.** The fake clipboard service talks to `NSPasteboard` ([`ServicoDeAreaDeTransferencia.kt`](../../../services/src/main/kotlin/apkruntime/servicos/ServicoDeAreaDeTransferencia.kt)). The framework's questions about the contents don't read them. Text from another app is only read when the app pastes. The tests use a pasteboard of their own.

## The frame clock

On Android, the `Choreographer` asks for a vsync (the signal for each screen refresh) only when there is something to do. The Runtime provides that signal with a `kqueue` timer, at multiples of the screen's period ([`quadros.rs`](../../../crates/host/src/quadros.rs)). With no request, the timer stays disarmed. An idle Kotlin app produces no frames at all, and the [D1.5](../../roadmap/degrau-1-app-kotlin-em-janela.md#d15-quadros-só-quando-algo-muda) test checks that.

`RenderThread`, which does the drawing, has a timer of its own for animations that run without the UI thread, such as the touch effect on a button. The host `libhwui` didn't animate. [Patch 0005](../../../patches/frameworks/base/0005-callbacks-de-quadro-no-renderthread-de-hospedeiro.patch) brought in Android's callbacks.

## Getting to 60 frames per second was hard

The goal is 60 frames per second in scrolling and animation. Part of the gap was a defect in the Runtime, and part was in the measurement.

**What the first reading showed.** The React Native template gave 58.5 scrolling and 59.5 animating ([Step 3](../../medicoes/degrau-3.md#fluidez)). Orca Mobile gave 50.8 scrolling and 56.8 in page transitions ([Step 5](../../medicoes/degrau-5.md#fluidez)). Drawing on the CPU fitted comfortably within the 16.7 ms. The suspicion recorded in Step 3 was the load on the machine.

**Measurement mistakes.**

- The template's animation couldn't go above 59.5. On every turn, 360 degrees and 0 degrees give the same image, and there is no new frame to deliver.
- The scrolling test reversed direction, and the list stopped for an instant.
- In Orca Mobile, scrolling hit the end of the page and stopped. The test was adjusted.
- CPU as a percentage depends on the processor's frequency. The same work gave anything from 0.76% to 3.13% ([performance](desempenho.md)).

**A defect in the clock.** The Runtime was asking macOS for an ordinary timer. macOS coalesces timers to save power, and delays them by up to half a frame. The `NOTE_CRITICAL` option asks for precision. With it, Orca Mobile went from 55.8 to 59.9 and the template from 53.2 to 59.1 ([study](../../pesquisa/desempenho-do-java.md#o-que-já-foi-corrigido)). With the window covered, the slack stays.

**A defect in RenderThread.** It waited for frame time on a `condition_variable`, which macOS also delays. The touch effect on a button ran at 30 to 44 frames per second. [Patch 0066](../../../patches/frameworks/base/0066-espera-precisa-no-renderthread.patch) replaces that wait with the host layer's queue, which has the precise timer. The button reached 60.

**What was left.** On 2026-12-24, scrolling in Orca Mobile hit 60.0. The template's was at 58.95, and page transitions were at 57.4. A prototype of a faster interpreter recovers part of the page transitions, and doesn't change the template ([The missing frames](../../pesquisa/desempenho-do-java.md#os-quadros-que-faltam)). That interpreter, nterp, landed in `main` after those measurements.

**Why not Skia on Metal.** The plan was to move drawing to the GPU if the goal was missed. In a scale-2 window covering almost the whole screen, with 4.9 million pixels, drawing on the CPU had a median of 2.9 ms. A game or a map could change that answer.

Several of the project's numbers were taken with the machine under load, and the measurements say so.

## Covered window: the clock slows down

React Native asks for a callback on every frame while the Activity is in front, whether or not there is something to draw. JavaScript's `setTimeout` calls fire from it ([React Native and Hermes](react-native-e-hermes.md)).

Pausing the Activity when the window is covered would make the app close connections. Stopping the clock would stop the timers. The choice was to tick once every 250 ms while nobody can see the window, without changing the lifecycle ([ADR 0032](../../adr/0032-relogio-de-quadros-lento-com-a-janela-coberta.md)). The signal comes from the `NSWindow`'s `occlusionState`.

The first version only slowed down the `Choreographer`, and an endless animation on `RenderThread` kept running at 60 ([patch 0065](../../../patches/frameworks/base/0065-ritmo-da-janela-no-renderthread.patch)). The process also declares an activity to macOS, to stay out of App Nap, which loosens the timers of hidden apps.

## Resizing

The `NSWindow` reports the new size or scale, and the event goes into the window's queue. A size the app hasn't read yet gives way to the newest one. The Runtime builds the new configuration and sends it to the app in a transaction, as Android does ([`ServicoDeTarefas.kt`](../../../services/src/main/kotlin/apkruntime/servicos/ServicoDeTarefas.kt)).

The framework's own rule decides whether the Activity is recreated. When it is, the app loses whatever it only had in memory, as on an Android with free-form windows. Until the app draws at the new size, the previous frame stays in the top left corner, unstretched, and the rest shows the theme's background colour.

The density is 160 dpi per macOS point, so 1 dp is 1 point. The window opens at 360 x 640 points and won't shrink below 240 x 320 ([Step 1, D1.8](../../roadmap/degrau-1-app-kotlin-em-janela.md#d18-redimensionar-e-densidade)).

## Fonts

The package ships only Roboto. For other scripts, the host layer asks Core Text, macOS's text library, which font it uses for each of 27 scripts. It adds those fonts to Android's font map ([`fontes.rs`](../../../crates/host/src/fontes.rs)). The files are read in place, without a copy.

PingFang, macOS's Chinese font, stores its outlines in a format that FreeType, Android's rasteriser, can't read. The ideographs came out blank. The Runtime checks whether the font can be drawn and, if it can't, uses another one from macOS itself.

## Pitfalls

| Symptom | Cause | Fix |
|---|---|---|
| Scrolling drops frames on an idle machine | macOS coalesces and delays ordinary timers | `NOTE_CRITICAL` in [`quadros.rs`](../../../crates/host/src/quadros.rs) |
| Touch effect at 30 to 44 frames per second | `condition_variable` delayed in `RenderThread` | [Patch 0066](../../../patches/frameworks/base/0066-espera-precisa-no-renderthread.patch) |
| Touch effect stuck on its first frame | The host `RenderThread` ignored frame callbacks | [Patch 0005](../../../patches/frameworks/base/0005-callbacks-de-quadro-no-renderthread-de-hospedeiro.patch) |
| Animation at 60 with the window covered | `RenderThread` had a clock of its own | [Patch 0065](../../../patches/frameworks/base/0065-ritmo-da-janela-no-renderthread.patch) |
| Whoever asks for a `PixelCopy` waits forever | The host `Readback` ignored the request | [Patch 0006](../../../patches/frameworks/base/0006-pixelcopy-de-hospedeiro-responde-com-erro.patch) |
| The first touch on a list crashes the app | The native `VelocityTracker` was missing | Compiled from AOSP ([Step 1](../../roadmap/degrau-1-app-kotlin-em-janela.md#janelas-por-cima-da-activity)) |
| A dialog opened in `onCreate` ends up behind the Activity | Arrival order became Layer order | The Activity's window always stays at the bottom ([`janelas.rs`](../../../crates/host/src/hospedeiro/janelas.rs)) |
| After a Ctrl+C, the next copy is ignored | The key release was matched against the modifiers held at that moment | Release by key position ([`eventos.rs`](../../../crates/host/src/hospedeiro/eventos.rs)) |
| A green test with a blank window | The test read the last buffer delivered, not what the window was showing | Photograph the Layers ([review fixes](../../roadmap/degrau-1-app-kotlin-em-janela.md#correções-da-revisão)) |
| Up to half a core spent in a text field | AppKit kept trying to offer passwords and the sandbox kept refusing | `NSAutoFillHeuristicsEnabled` turned off in [`macos.rs`](../../../crates/host/src/hospedeiro/macos.rs) |

## Measured numbers

| What | Value | Where it was measured |
|---|---|---|
| Command line to first frame, Kotlin app | 0.77 s | arm64 MacBook, 2026-12-22, [Step 1](../../medicoes/degrau-1.md) |
| From the click to the frame with the effect | 30.5 ms | [Step 1](../../medicoes/degrau-1.md) |
| From the key to the frame with the letter | 14.6 ms | [Step 1](../../medicoes/degrau-1.md) |
| Frames per second while dragging the edge, Kotlin app | 59.5 | [Step 1](../../medicoes/degrau-1.md) |
| Scrolling in Orca Mobile | 60.0 frames per second | Apple M4, macOS 26.7.5, 2026-12-24, [study](../../pesquisa/desempenho-do-java.md#comparação) |
| Scrolling in the React Native template | 58.95 frames per second | Same |
| Page transitions in Orca Mobile | 57.4 frames per second | Same |
| Drawing on the CPU, Orca Mobile at scale 2, 360 x 640 points | median 2.7 ms, 95th percentile 3.2 ms | [The missing frames](../../pesquisa/desempenho-do-java.md#os-quadros-que-faltam) |
| Drawing on the CPU, template at 1440 x 850 points, scale 2 | median 2.9 ms, 95th percentile 5.1 ms | Same |
| CPU of the template with the window covered | 0.10% of a core | Apple M4, [ADR 0032](../../adr/0032-relogio-de-quadros-lento-com-a-janela-coberta.md) |

## Still unanswered

- The frame clock is a timer, with no link to the screen's real vsync. The phase effect between the two hasn't been measured.
- The `IOSurface` is created with no declared colour space. Fidelity on a wide-gamut display hasn't been checked.
- Two displays with different scales have only been tested with events made by the process itself.
- The right button, pointer movement with no button pressed, and dragging files into the window don't reach the app.
- Text being composed in Asian languages doesn't appear in the field until it is confirmed. The candidate window doesn't follow the cursor ([`macos.rs`](../../../crates/host/src/hospedeiro/macos.rs)).
- The open and close animation of dialogs, toasts and the contents of a `SurfaceView` don't exist.
- Only the macOS implementation exists, and the queue and clock use `kqueue` ([Windows and Linux](windows-e-linux.md)).
- CPU use with Orca Mobile idle and visible is still high for something that draws nothing ([performance](desempenho.md)).

## Read more

- [Step 1: a Kotlin app in a window](../../roadmap/degrau-1-app-kotlin-em-janela.md).
- [ADR 0014](../../adr/0014-camada-de-hospedeiro-da-janela.md), the host layer and input.
- [ADR 0015](../../adr/0015-camada-da-janela-e-superficie-do-runtime.md), Layers and surface.
- [ADR 0032](../../adr/0032-relogio-de-quadros-lento-com-a-janela-coberta.md), the covered window.
- [Study of Java performance](../../pesquisa/desempenho-do-java.md).
- [The macOS host layer](../../../crates/host/src/hospedeiro/macos.rs).
