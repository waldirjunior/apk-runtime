# The Android framework without the system around it

This guide explains how Android's `framework.jar` runs inside a macOS process, without the rest of Android: where it comes from, who answers in place of the system services, and the path to the first screen's `onResume`.

Status: Android 16's framework opens apps in a window on macOS, with stand-in services for what the app's path asks for, and with Java interpreted only.

## The problem

An Android app calls the framework, the `android.*` Java class library. The framework runs on ART, the Android virtual machine that executes DEX files. The ART port is covered in [ART on macOS](art-no-macos.md).

The framework assumes a whole Android around it:

- A process called `system_server`, which holds the system services (activity manager, package manager, window manager and others).
- Binder, the inter-process call mechanism, which needs a driver in the Linux kernel.
- A native library, `libandroid_runtime`, which implements the `native` methods of the Java classes.
- Files at fixed paths, such as `/system/fonts` and `/data/data/<package>`.
- An app uid, the user number Android gives each app.

None of this exists on macOS. The project's decision is to keep the real framework and replace what surrounds it, with no virtual machine and no rewrite of the framework ([ADR 0001](../../adr/0001-framework-android-real-no-processo.md)). Each open app is one process. `system_server` gives way to Java objects in that same process, the stand-in services.

## Where framework.jar comes from

AOSP's `frameworks/base` doesn't build outside Android's build system, and AOSP doesn't build on macOS. The project uses Robolectric's `android-all` for Android 16, a jar with the classes already compiled, and converts it to DEX with the SDK's `d8` ([ADR 0006](../../adr/0006-origem-do-framework.md), [`framework.py`](../../../compilacao/ferramentas/framework.py)). ART's boot classpath (the `java.*` classes and their kin) is built from source. Shipping `android-all` in a product is covered in [licences](licencas.md).

Three details of the conversion:

- `android-all` includes copies of classes that the boot classpath already defines. They are separated by package, so that no class is defined twice. Of the 57,664 classes, 54,863 end up in `framework.jar` ([Step B, B.1](../../roadmap/degrau-b-framework-sem-janela.md#b1)).
- `d8` writes the DEX compressed. ART extracts compressed DEX into anonymous memory, and maps uncompressed DEX from the file. The project rewrites the jar uncompressed and aligned.
- The build removes the tracing calls from `MessageQueue` and `Looper`, which did nothing and were expensive in the interpreter ([record](../../../patches/frameworks/rastreamento-fora-da-fila-de-mensagens.md)). It is the only change to the framework's Java classes.

## The Java and native halves must be the same version

The framework's `native` methods are registered through JNI, the interface between Java and C++. Each registration has to find the class with the same method and the same signature. The Runtime compiles its own `libandroid_runtime` from `frameworks/base`.

The first attempt used a `frameworks/base` from a newer revision than `android-all`. The process aborted in `JNI_OnLoad`, because the C++ was looking for `ApkAssets.getFlagValuesForNative`, which the Java didn't have. The project compared the sources of three revisions with the classes in the jar. The one from the same release (`android-16.0.0_r1`) had no differences, and the others had 4 and 5 ([ADR 0011](../../adr/0011-par-java-jni-do-frameworks-base-do-mesmo-fonte.md)).

The comparison became a test: [`teste_nativos_do_framework.py`](../../../scripts/teste_nativos_do_framework.py) checks every registered method and every field looked up, and requires the [exact list of differences](../../../tests/degrau-b-framework-sem-janela/jni-sem-par.txt). ART and libcore stay on `android-16.0.0_r4`, where the port was done.

Another thing to watch is `@CriticalNative`, an annotation that makes ART call the method without the `JNIEnv*` and `jclass` parameters. Outside Android, AOSP's headers assume a desktop JVM and pass both. The arguments arrived shifted ([patch 0001](../../../patches/frameworks/base/0001-critical-native-no-macos.patch)).

A `native` method that the path hasn't asked for yet isn't registered. It fails with `UnsatisfiedLinkError` and the method's name.

## Binder, Parcel and the message queue stay inside the process

AOSP's host `libandroid_runtime`, made to run on desktops, only supports `Binder`, `Parcel` and `MessageQueue` on Linux. The project wrote all three ([ADR 0010](../../adr/0010-binder-parcel-e-fila-de-mensagens-dentro-do-processo.md)). The logic is Rust, in the host layer, and the C++ only converts types.

**Binder.** Every binder object is in the process itself. Each framework manager calls `Stub.asInterface`, which finds the local object and makes an ordinary Java method call. There is no transaction.

**Parcel.** `Parcel` is the buffer Android serialises data into (`Bundle`, `Intent`, call parameters). Building AOSP's `Parcel.cpp` without the binder driver was tried: it calls `LOG_ALWAYS_FATAL` in 12 places when writing a binder or a file descriptor, which the framework does all the time. The Runtime's `Parcel` is its own ([`parcel.rs`](../../../crates/host/src/parcel.rs)), with Android's data format.

**Message queue.** `MessageQueue` is the event loop of every Android thread. It sleeps with a deadline, is woken by another thread and watches file descriptors. On macOS that is `kqueue` ([`fila.rs`](../../../crates/host/src/fila.rs)).

The queue depends on the clock being right. On macOS, `SystemClock.uptimeMillis` came from the wall clock and `System.nanoTime` from the monotonic one. The `Choreographer`, which schedules drawing, expires callbacks by one and schedules them by the other. The main thread was stuck forever with a barrier in the queue ([libutils clock patch](../../../patches/system/core/0001-relogios-do-libutils-no-macos.patch)).

## The stand-in services go in without replacing a class

The framework asks `ServiceManager` for a service by name, and that asks an object obtained through a `native` method, `BinderInternal.getContextObject`. That is the way in. The Runtime implements the native and returns a service registry written in Kotlin ([`servicos.cpp`](../../../glue/jni/servicos.cpp), [`RegistroDeServicos.kt`](../../../services/src/main/kotlin/apkruntime/servicos/RegistroDeServicos.kt)). From there on the framework follows its normal path.

```mermaid
flowchart LR
    A["App code"] --> B["Framework manager (ActivityManager, PackageManager...)"]
    B --> C["ServiceManager"]
    C --> D["native BinderInternal.getContextObject"]
    D --> E["RegistroDeServicos (Runtime)"]
    E --> F["Stand-in service, called as a local Java object"]
```

A service that is requested and not registered comes back null, which is Android's contract, and the log gives its name. The framework tolerates the absence of several services.

### An unsupported method fails by name

The `IActivityManager` interface has 267 methods, and the Runtime supports about a dozen. Writing each refusal by hand doesn't scale. A generator reads the framework's classes and creates, for each interface, a base class in which every method throws `MetodoNaoAtendido` ("method not supported"), with the service and method names ([`nao_atendidos.py`](../../../compilacao/ferramentas/nao_atendidos.py), [list of interfaces](../../../services/interfaces-dos-servicos-falsos.txt)). The stand-in service extends that class and overrides only what it supports. A new method in a new Android version is refused from birth.

The rule is never to return success for something the service doesn't do. The failure then shows up with a name, in the right place. Some calls are accepted with no effect, decided one by one, such as `setRenderThread`, which asks for priority for the drawing thread ([`ServicoDeAtividades.kt`](../../../services/src/main/kotlin/apkruntime/servicos/ServicoDeAtividades.kt)).

The set grows with what apps ask for. The minimal Kotlin app asked for 12 service classes ([Step B, B.8](../../roadmap/degrau-b-framework-sem-janela.md#inventário-dos-serviços-falsos-b8)). The React Native template and Orca Mobile, the public app the project uses as its target, brought others, such as clipboard, connectivity, notifications and the key vault. The table of services is in [Step 1](../../roadmap/degrau-1-app-kotlin-em-janela.md#serviços-falsos) and is checked against the code by [`teste_inventario_de_servicos.py`](../../../scripts/teste_inventario_de_servicos.py).

## Resources, the APK and the system facade

### The framework itself reads the APK

The Runtime has no APK reader of its own at run time. It uses the framework's `PackageParser` and `AssetManager` ([`LeitorDeApk.kt`](../../../services/src/main/kotlin/apkruntime/servicos/LeitorDeApk.kt)). That required three things:

- The system resources (`android:string/ok`, themes). `android-all` includes `framework-res`, which the build writes out as `framework-res.apk`. The Runtime loads it the way zygote (the Android process that creates the others) does, with `AssetManager.createSystemAssetsInZygoteLocked` ([`RecursosDoSistema.kt`](../../../services/src/main/kotlin/apkruntime/servicos/RecursosDoSistema.kt)).
- The permission manager, because the parser asks about split permissions.
- The signature verification natives that depend on Linux kernel features. They answer as they would on a file system without those features.

The Installer reads the APK without starting the VM ([installing and opening](instalar-e-abrir.md)).

### The process sees Android paths

The system facade makes the process see `/system`, `/apex` and `/data/data/<package>` in place of the Mac's folders, and an Android uid in place of the macOS user ([ADR 0012](../../adr/0012-caminhos-do-android-no-processo-inteiro.md)).

The first version translated paths in 34 libcore natives. It missed `java.nio.file`, the framework natives that open files, and DEX loading. And since ART kept the path it was given, the Mac path showed up in error messages. The current version translates in a single place, libc: each library built from AOSP links a forwarding layer that defines `open`, `stat`, `getuid` and the rest with hidden visibility ([`repasse.c`](../../../glue/libc/repasse.c)), and the Rust implementation consults a table of roots ([`fachada.rs`](../../../crates/host/src/fachada.rs)). A [test](../../../scripts/teste_libc_de_fachada.py) checks that only the host layer's library imports those functions from the system.

Outside the roots, the answer is `EACCES`. Writing to a read-only root gives `EROFS`. The uid is fixed per Installation, starting at 10000.

The system facade is not the security boundary. Isolation is enforced by the macOS sandbox ([isolation and secrets](isolamento-e-segredos.md)). The app's native libraries take another route ([native libraries](bibliotecas-nativas.md)).

## From ActivityThread.main to Activity.onResume

The Runtime doesn't imitate the lifecycle. It hands the thread to `ActivityThread.main`, the same `main` every Android app runs, and answers what the framework asks ([`ProcessoDoApp.kt`](../../../services/src/main/kotlin/apkruntime/servicos/ProcessoDoApp.kt)).

```mermaid
sequenceDiagram
    participant R as ProcessoDoApp
    participant A as ActivityThread
    participant AM as Fake activity manager
    participant TM as Fake task manager
    R->>R: creates system resources and registers the services
    R->>R: reads the APK
    R->>A: ActivityThread.main
    A->>AM: attachApplication
    AM->>A: bindApplication
    A->>A: handleBindApplication: fonts, class loader, Application.onCreate
    A->>AM: finishAttachApplication
    AM->>TM: launch the entry Activity
    TM->>A: ClientTransaction: LaunchActivityItem and ResumeActivityItem
    A->>A: onCreate, onStart, onResume
```

The work was to run, read the error and supply what was missing. Every stop is recorded ([up to `Application.onCreate`](../../roadmap/degrau-b-framework-sem-janela.md#b5-até-applicationoncreate), [the Activity](../../roadmap/degrau-b-framework-sem-janela.md#b6-a-activity-pelo-caminho-da-janela)). A few surprises:

- `View.<init>` already creates native drawing objects. Inflating a layout required Skia, the text engine and a font before any window existed ([inventory](../../pesquisa/inventario-degrau-b.md)).
- The system font map is built through the framework's own path. On Android, `system_server` delivers the finished map. The fake activity manager delivers `null`, and the framework reads the XML files in `/system/etc` and builds the map itself.
- ART refused to overwrite `Typeface.DEFAULT`. It reads `ro.build.version.sdk` when it is born, and the Runtime loaded the properties afterwards. They now exist before the VM ([libbase patch](../../../patches/system/libbase/0002-propriedades-do-sistema-desde-o-inicio-no-macos.patch)).

What happens after `onResume`, up to the first frame, is in [window and frames](janela-e-quadros.md).

## Permissions, night mode, time zone, language and SQLite

**Permissions.** The Runtime decides each permission by its protection level, without asking the user ([ADR 0038](../../adr/0038-permissoes-decididas-pelo-manifesto-sem-perguntar.md), [`PermissoesDoApp.kt`](../../../services/src/main/kotlin/apkruntime/servicos/PermissoesDoApp.kt)). Normal ones are granted. So are those the app itself defines. Dangerous ones (camera, microphone, notifications) are denied. An app that asks at run time gets the answer immediately, as on a device where the user has denied for good. Without the internet permission in the manifest, the process has no network ([network and certificates](rede-e-certificados.md)).

**Night mode.** The macOS appearance comes in as part of the app's screen and becomes `Configuration.uiMode` ([ADR 0040](../../adr/0040-modo-noturno-pela-aparencia-do-hospedeiro.md), [`Tela.kt`](../../../services/src/main/kotlin/apkruntime/servicos/Tela.kt)). The change follows the path of any configuration change: the Activity is recreated or just notified.

**Time zone and language.** The app saw US English, 12-hour time and GMT. Its native libraries used the Mac's libc and saw the right time zone, so the same app had two times of day. Today both sides use the Mac's time zone, languages and time format, at launch and when they change ([ADR 0041](../../adr/0041-fuso-idioma-e-hora-pelo-hospedeiro.md), [`Fuso.kt`](../../../services/src/main/kotlin/apkruntime/servicos/Fuso.kt), [`Idioma.kt`](../../../services/src/main/kotlin/apkruntime/servicos/Idioma.kt)). The app's sandbox can't read the Mac's preferences, which hold personal data. A helper process reads them and sends only the languages and the format. In tests, all three have fixed values.

**SQLite.** `android.database.sqlite` calls natives on top of Android's SQLite. The alternative of using macOS's SQLite was turned down: it changes with the system and lacks Android's functions. The Runtime builds AOSP's SQLite into `libandroid_runtime` ([ADR 0037](../../adr/0037-sqlite-do-aosp-no-libandroid-runtime.md)). `CursorWindow`, which carries query results, lost the part that uses `libbinder`'s `Parcel` ([patch 0075](../../../patches/frameworks/base/0075-cursorwindow-sem-parcel.patch)).

## Pitfalls

| Symptom | Cause | Fix |
|---|---|---|
| The process aborts in `JNI_OnLoad` while registering `ApkAssets` | The `frameworks/base` C++ is from a different version than the Java | The same tag for both, and a [test for the pair](../../../scripts/teste_nativos_do_framework.py) |
| Shifted arguments in natives, process stuck in `Bitmap.nIsImmutable` | `@CriticalNative` with `JNIEnv*` outside Android | [Patch 0001](../../../patches/frameworks/base/0001-critical-native-no-macos.patch) |
| Process killed when writing a binder to a `Parcel` | `Parcel.cpp` without a binder driver | The project's own [`parcel.rs`](../../../crates/host/src/parcel.rs) |
| The screen never does its first layout and the main thread is stuck | `uptimeMillis` was the wall clock on macOS | [Clock patch](../../../patches/system/core/0001-relogios-do-libutils-no-macos.patch) |
| `SIGSEGV` in `Paint.nGetRunCharacterAdvance` | ART's JNI trampoline used Linux's stack ABI, not Apple's | [Patch art/0031](../../../patches/art/0031-argumentos-de-pilha-na-abi-da-apple.patch) |
| `Can't overwrite value of android.graphics.Typeface.DEFAULT` | The system properties were loaded after the VM | [Patch libbase/0002](../../../patches/system/libbase/0002-propriedades-do-sistema-desde-o-inicio-no-macos.patch) |
| A Mac path in an `UnsatisfiedLinkError` message | macOS's `dlerror` lists the folders it tried | The system facade returns the message of bionic, Android's libc ([`teste_fachada.py`](../../../scripts/teste_fachada.py)) |
| The group of the app's files changes with the Installation's location | On macOS a new file inherits the folder's group | The data folders are created with the process's group ([`configuracao.rs`](../../../crates/host/src/fachada/configuracao.rs)) |
| `TimeZone.getTimeZone("America/Sao_Paulo")` answers GMT | The package didn't have the time zone database at the path libcore reads | [Complete time zone module](../../roadmap/degrau-5-orca-tela-inicial.md#o-que-mais-se-viu-no-runtime) |

## Measured numbers

The project's MacBook (arm64), 2026-12-19, ART interpreting only, no window. More recent numbers, with a window, are in [performance](desempenho.md).

| What | Value | Where it was measured |
|---|---|---|
| Size of the converted `framework.jar` | 98 MB, of which 84 MB is DEX | [Step B](../../medicoes/degrau-b.md) |
| VM startup with the framework, compared with none | about 0.12 s and 72 MB more resident memory, in clean pages | [Step B](../../medicoes/degrau-b.md) |
| Cost of the compressed jar compared with the uncompressed one | 0.2 s and 61 MB more footprint | [Step B](../../medicoes/degrau-b.md) |
| Loading `libandroid_runtime` with the graphics stack | 10 ms and 2.7 MB | [Step B](../../medicoes/degrau-b.md) |
| Building the font map with Roboto alone | 69 ms and 5.2 MB | [Step B](../../medicoes/degrau-b.md) |
| From the command line to `Application.onCreate` | 0.66 s | [Step B](../../medicoes/degrau-b.md) |
| From the command line to `Activity.onResume` | 0.71 s | [Step B](../../medicoes/degrau-b.md) |
| Resident memory while idle after `onResume` | 163.1 MB, at 0.00% CPU | [Step B](../../medicoes/degrau-b.md) |

## Still unanswered

- The framework from the Android 16 release runs on ART and libcore from a later revision. One known difference keeps a class for time zone by mobile network from loading. No app tested has reached it ([Step B, B.1](../../roadmap/degrau-b-framework-sem-janela.md#b1)).
- The set of stand-in services covers the test app, the React Native template and the measured path of Orca Mobile. Another app will ask for methods that fail today.
- Android's `services.jar` is still inside the converted `framework.jar`. No stand-in service uses it, and separating it would mean mapping each class to its source.
- Opening a second Activity of the app fails by name ([`ServicoDeTarefas.kt`](../../../services/src/main/kotlin/apkruntime/servicos/ServicoDeTarefas.kt)). Whatever the manifest puts in another process isn't created.
- A dangerous permission is never granted. Camera, microphone and notifications need a prompt to the user that doesn't exist.
- The effect on these numbers of ART's fast interpreter (nterp), which landed in `main` later, hasn't been measured. Neither has the JIT compiler's.

## Read more

- [Step B: framework without a window](../../roadmap/degrau-b-framework-sem-janela.md), with every stop along the way.
- [Step B inventory](../../pesquisa/inventario-degrau-b.md), the reading done before implementing.
- [ADR 0010](../../adr/0010-binder-parcel-e-fila-de-mensagens-dentro-do-processo.md), Binder, Parcel and message queue.
- [ADR 0012](../../adr/0012-caminhos-do-android-no-processo-inteiro.md), the system facade.
- [Step B measurements](../../medicoes/degrau-b.md).
- [`services/`](../../../services/README.md), the code of the stand-in services.
