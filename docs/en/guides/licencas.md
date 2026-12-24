# Licences: what went in, what was left out, and why

This guide explains which third-party code the Runtime uses, which similar projects were set aside because of their licence, and how the rule is checked on every change.

Status: the list of accepted licences is closed and checked by a program; what is missing is a lawyer's review and the decision on redistributing `framework.jar`.

Nothing here is legal advice. It is the technical reading the project did and recorded.

## The problem

Almost everything an Android runtime needs has already been written by someone. Android is open, and there are projects that run Android apps on Linux, Windows and macOS. That the code is published doesn't mean it can go into another product. The licence says under which conditions it can.

The project decided early on that no code under the GPL or AGPL goes into the Runtime ([ADR 0002](../../adr/0002-zero-gpl-no-runtime.md)). Those licences ask that a program incorporating the code be distributed under the same licence. Code with no declared licence stays out too: without one, nobody has given permission to use it.

That meant rewriting parts that already existed. In exchange, the project was free to choose its own licence.

## The project's own licence

The project's code is open, under the Mozilla Public License 2.0 ([ADR 0048](../../adr/0048-projeto-aberto-sob-a-mpl.md), [`LICENSE`](../../../LICENSE)). Whoever distributes a version with the project's files changed publishes those changes. The rest of the program those files go into stays under whatever licence its author chooses.

Two parts of the repository are not under the MPL:

- **What was adapted from another project** stays under the licence it came with. [`NOTICE`](../../../NOTICE) lists each file.
- **A patch** follows the licence of the file it changes ([`patches/README.md`](../../../patches/README.md)). Those for Android's Java library stay under GPLv2 with Classpath Exception.

## What can go in

Code under Apache-2.0, BSD, MIT, ISC, zlib, Unicode-3.0 or in the public domain can go in ([guardrails, G1](../../guardrails.md)). There are exceptions, and each one applies only to the project named:

| Exception | Licence | Why it was accepted |
|---|---|---|
| `libcore/ojluni`, Android's Java library, and `openjdkjvm`, the part of ART that serves it. Both derive from OpenJDK | GPLv2 with Classpath Exception | Without it there is no framework. The exception allows code under another licence to be linked to this code ([ADR 0002](../../adr/0002-zero-gpl-no-runtime.md)) |
| FreeType, which reads and draws fonts | FreeType License, and never the GPLv2 alternative | Android's text depends on it |
| libpng and libjpeg-turbo, which read images | Each one's own licence | The same |
| `org.w3c.dom`, in `libcore`, and `apache-xml` | The W3C software licence, from 2002 | They are part of the Java library. The text ships with the product ([`third_party/w3c`](../../../third_party/w3c/LICENSE)) |
| CEF, the embeddable Chromium, unaltered and as a separate library | BSD, with parts under LGPL and MPL inside the package | There is no WebView without a page engine ([guardrails, G1](../../guardrails.md#g1-licenças)) |

The notices these licences ask for are in [`THIRD_PARTY.md`](../../../THIRD_PARTY.md), with each project's origin and commit.

## Why CEF is a different case

CEF's official package is a single library, 234 MB, with all of Chromium in it. The inventory found parts under LGPL (Blink, which is the page engine, FFmpeg and libusb) and under MPL (Symphonia and hunspell) ([inventory](../../pesquisa/webview-cef.md#o-que-está-fora-do-g1)).

Building CEF without FFmpeg wouldn't solve it. Blink has files under LGPL, and there is no CEF without Blink. The decision was to redistribute the official package, changing nothing in it, and to do what the licences ask:

1. Show the CEF and Chromium notices.
2. Offer the source of every version distributed, from a copy of our own.
3. Let the user replace the library with a modified one.
4. Not forbid modification in the product's terms.

The third item runs into a macOS obstacle. With the protection Apple requires for distribution (the hardened runtime), a process only loads libraries signed by the same team. Either the Runtime keeps the entitlement that relaxes this, or it explains to the user how to re-sign the package ([report](../../../evidencias/degrau-4/relatorio-webview.md#o-que-as-próximas-etapas-precisam-saber)). The choice was left for when there is a distribution.

## What was left out

### Projects that solve the same problem

The project neither copies nor adapts code from any of these ([guardrails, G1](../../guardrails.md)). The licences were surveyed on 2026-12-17 ([public sources](../../pesquisa/fontes-publicas.md)) and, for Windows, on 2026-12-24 ([study](../../pesquisa/windows.md#o-que-já-existe)).

| Project | Reason |
|---|---|
| [ATL](https://gitlab.com/android_translation_layer/android_translation_layer), [WineDroid](https://github.com/sohzm/winedroid), [Waydroid](https://github.com/waydroid/waydroid) | GPL-3.0 |
| Anzu, Mac.apk, Shiraz | GPL-3.0 or AGPL-3.0 |
| `bionic_translation`, from ATL | No licence declared |
| libhybris | Mixed licence, not confirmed |
| ARM to x86 translators (`libhoudini`, `libndk_translation`) | Closed, with terms that don't cover this use ([research](../../pesquisa/traducao-arm64-x86_64-windows.md)) |

`bionic_translation` shows why it pays to check. An early note in the project said it was MIT. Checking the repository showed that there is no licence file, and that it derives from another project that has none either ([correction](../../pesquisa/fontes-publicas.md#correções-a-notas-anteriores)).

### HotSpot, the plan B

There was a shorter way to run Java on macOS: translating DEX, Android's format, into the bytecode of HotSpot, OpenJDK's virtual machine. An open project already does this. HotSpot is GPLv2, and by the project's reading the Classpath Exception applies to the class library, not to the virtual machine. It was kept as plan B, and adopting it would have meant revising the rule ([ADR 0003](../../adr/0003-art-portado-em-vez-de-hotspot.md)). The ART port worked, and plan B wasn't needed.

### Parts of Android itself

AOSP also has parts that don't pass the rule:

| Part | What it is | What the Runtime loses |
|---|---|---|
| Adobe's DNG SDK, and `piex` | Reading RAW photos in Skia | RAW photos ([patch](../../../patches/external/skia/0001-codec-raw-fora-no-macos.patch)) |
| `libultrahdr` and `image_io` | JPEG with a gain map, under Adobe terms | `YuvImage`, used by cameras ([patch](../../../patches/frameworks/base/0002-yuvimage-fora-do-registro-de-hospedeiro.patch)) |
| Linux kernel headers (`linux/input.h`) | GPL-2.0 with the syscall note | Nothing: the key table is generated from the NDK headers ([ADR 0010](../../adr/0010-binder-parcel-e-fila-de-mensagens-dentro-do-processo.md#keycharactermap)) |
| Android's certificate authorities | A licence outside the list | Nothing: the app uses macOS's ([network and certificates](rede-e-certificados.md)) |
| The SDK's system image | Its terms forbid redistribution | Nothing: the framework comes from another package ([ADR 0006](../../adr/0006-origem-do-framework.md)) |

A native that depends on one of these parts doesn't become an empty function. It isn't registered, and the call fails with the method's name.

### Parts of an accepted project

Even in an accepted project, not every file has the same licence. FreeType comes with build scripts under the GPL, and libpng with examples under the GPL. The project downloads only the folders it compiles, with the reason for what was left out in [`fontes.json`](../../../fontes.json).

## What was taken from others

| Project | Licence | What came from it |
|---|---|---|
| [`tiann/art-darwin`](https://github.com/tiann/art-darwin) | Apache-2.0 | The starting point of the ART port. Each derived patch cites the commit it came from ([`patches/`](../../../patches/README.md)) |
| [`aglose/apksim`](https://github.com/aglose/apksim), which isn't Google's tool of the same name | Apache-2.0 | A reference for the loader and the shims ([`third_party/apksim`](../../../third_party/apksim/NOTICE)) |
| bionic, Android's libc | BSD-2-Clause | Algorithms and tables in the shims ([`THIRD_PARTY.md`](../../../THIRD_PARTY.md)) |

## How the rule is checked

A program runs in the local check, the single command that checks every change, and also before every commit ([`guardrails.py`](../../../scripts/guardrails.py)). It fails when it finds:

- a Rust or Java dependency with a licence outside the list;
- a folder in `third_party/` without its origin, commit and licence recorded;
- a file with the text of the GPL outside the expected place;
- a downloaded binary with no record, or with a SHA-256 different from the one recorded;
- a code file without its licence notice;
- an exception licence used by a project other than its own.

The full check also verifies the licence of every file the build actually compiled ([`licencas_do_build.py`](../../../scripts/licencas_do_build.py)). The other rules look at what was downloaded or declared, and this one looks at what goes into the Runtime.

The last item on the list matters. Accepting the FreeType licence for FreeType doesn't clear it for the next project that turns up with it.

What the program can't see is where an idea came from. Someone who reads a GPL project and then writes the same function may end up copying. For that there is a working rule: every change that imports or adapts code declares where it came from.

## Pitfalls

| Symptom | Cause | Fix |
|---|---|---|
| A project seems to have a permissive licence and has none | The note came second-hand | Open the licence file in the repository, and also that of the project it derives from |
| A patch to `ojluni` is blocked by the GPL scan | The diff carries the original file's GPLv2 header | The rule accepts the text only in `patches/libcore/`, and only for a file designated for the Classpath Exception ([ADR 0002](../../adr/0002-zero-gpl-no-runtime.md)) |
| JUnit can't go into the tests | EPL, outside the list | The Kotlin tests use TestNG ([`build.gradle.kts`](../../../services/build.gradle.kts)) |
| A package's licence doesn't describe its contents | A package brings together parts of several projects | A table by part, like the one in [ADR 0006](../../adr/0006-origem-do-framework.md#licença-de-cada-peça) |

## Still unanswered

- **The terms of the Android SDK.** The build uses SDK tools, such as `d8`, to put the Runtime itself together. What the SDK's terms allow in that case hasn't been confirmed.
- **No lawyer has reviewed any of this.** The documents ask for that review before any distribution.
- **Can `framework.jar` be redistributed?** Today it comes from Robolectric's package, which declares Apache-2.0. Nothing from it is redistributed until there is a decision. The safe way is to build the framework from source once, on a Linux machine ([ADR 0006](../../adr/0006-origem-do-framework.md)).
- **Does removing files from the CEF package count as modifying it?** The Runtime leaves out the languages it doesn't use. The project's reading is that it doesn't, and that reading awaits confirmation ([report](../../../evidencias/degrau-4/relatorio-webview.md#o-que-as-próximas-etapas-precisam-saber)).
- **`d3dcompiler_47.dll` in CEF for Windows** is Microsoft's and doesn't appear in the package's credits ([Windows and Linux](windows-e-linux.md)).

## Read more

- [ADR 0002](../../adr/0002-zero-gpl-no-runtime.md), the rule and the exception for the Java library.
- [ADR 0048](../../adr/0048-projeto-aberto-sob-a-mpl.md), the project's licence and the ones turned down.
- [ADR 0006](../../adr/0006-origem-do-framework.md), the licence of each part of the framework.
- [`THIRD_PARTY.md`](../../../THIRD_PARTY.md), the record and the notices.
- [Licences in the CEF package](../../pesquisa/webview-cef.md#parte-2-licenças-do-pacote-do-cef).
- [What has already been published](../../pesquisa/fontes-publicas.md), project by project.
