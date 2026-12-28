# Testing a runtime

This guide explains how to test a program that runs other people's apps: how to know that the virtual machine, the translations and the window do what Android would do, on a working machine, without stealing the keyboard from the person using it.

Status: in `main`, a single command runs formatting, unit tests, ART's own tests, tests with a real window and the integration of the completed Steps, on a MacBook.

## The problem

The Runtime executes an APK (the package of an Android app) as a macOS process, with the real ART (Android's virtual machine) and framework. There is no Android next to it to compare with. A translation error usually doesn't bring anything down: it returns a wrong number, an array full of garbage or a frame with its colours swapped. A frame is a complete image of an app window.

The tests also compete for the machine: they open windows, use the keychain and run alongside other work. A failure may come from the Runtime, from the test or from a slow machine.

## The local check is one command

The project's continuous integration runs on Linux, and neither builds nor runs the runtime. The [`verificar`](../../../verificar) script checks that, on a Mac, and exits at the first failure ([rules](../../qualidade.md)). This guide calls that command the local check.

```mermaid
flowchart LR
  A["Formatting and lint"] --> B["Unit tests: cargo, ctest, Gradle, scripts"]
  B --> C["Guardrails and secret scan"]
  C --> D["Integration of the completed Steps"]
  D --> E["Disk and leftover processes"]
```

A Step is one app in a sequence of increasing difficulty. Its integration installs the app and uses it end to end, usually three times in a row, and only joins the local check once the Step is marked as completed. Guardrails are project rules checked by a script, such as "no APK under version control". They have tests too: [`violacoes.sh`](../../../tests/preparacao/violacoes.sh) creates copies with a deliberate violation and requires the check to refuse them.

The last stage looks for processes left alive after everything. A runtime creates children, and a test that passes and leaves a child running is wrong. A test's timeout kills the whole process group. At first the timeout only killed the script that called the VM, and a hung program left the VM alive ([Step 0, D0.6](../../roadmap/degrau-0-art-macos.md#d06)).

The slow part takes a lock, so that there is one heavy job at a time on the machine ([agents in parallel](agentes-em-paralelo.md)).

## ART's own tests run outside the AOSP build

AOSP (Android's open source code) comes with thousands of tests, but its build system doesn't work on macOS. The project chose a closed list of 28 gtests (C++ tests) and 92 run-tests (Java programs with expected output), with the exclusion criteria written down ([list](../../../tests/degrau-0-art-macos/subconjunto-d0.7.txt), [criteria](../../pesquisa/inventario-art-darwin.md#subconjunto-de-testes-do-art-para-d07)).

The [`subconjunto_art.py`](../../../scripts/subconjunto_art.py) runner repeats what AOSP's scripts do in the standard case: it compiles with `javac` and `d8` (the converter to DEX, Android's bytecode), runs the `Main` class and compares standard output and standard error. For the gtests, it builds a folder tree that imitates AOSP's.

Two lessons came out of it:

- **Standard error is part of the test.** Every run-test failed with the right standard output, because of two lines on standard error: ICU (the Unicode library) was being initialised twice, and there was no time zone database ([D0.7](../../roadmap/degrau-0-art-macos.md#d07)). Both were defects in the port.
- **An adapted assertion has to keep its intent.** Four cases in one gtest require an address below 4 GiB, which macOS doesn't allow. They now require "inside the reference window", on macOS only, without turning off any case ([patch 0027](../../../patches/art/0027-mem-map-test-na-janela.patch)). See [ART on macOS](art-no-macos.md).

The list has a known limit. It didn't exercise a large array reused after a collection, and the defect that came from that stayed invisible since the start of the port. Nor did it have a native call with many arguments ([patches 0086](../../../patches/art/0086-objeto-grande-liberado-zerado-no-macos.patch) and [0031](../../../patches/art/0031-argumentos-de-pilha-na-abi-da-apple.patch)).

## Translations are tested by table

An app's native libraries were compiled for bionic, Android's C library. In the Runtime, the shims (the project's functions, with the same name and behaviour) answer for it. The rule is one case per type, constant or function translated, including limits such as a null pointer and a buffer smaller than needed ([rules](../../qualidade.md#regras-de-teste)).

There are two layers of tests:

- **The table against its source.** [`teste_tabela_de_constantes.py`](../../../scripts/teste_tabela_de_constantes.py) checks every Android number in the constants table against Android's Java code and the headers of the NDK (the native toolkit). A test that only compares the table with itself won't find a mistyped value.
- **A real library.** The [conformance library](../../../tests/degrau-2-biblioteca-nativa/conformidade/casos.h) is C compiled with the NDK, like an app's. It calls every function that the anchor app (Orca Mobile) imports and compares with what Android returns. The [runner](../../../crates/shims/tests/conformidade.rs) also requires proof that each listed function really was called.

For defects in the port, the habit is to watch the test fail without the fix, taking the patch out and putting it back ([D0.3](../../roadmap/degrau-0-art-macos.md#d03)).

## The test window doesn't show up or take focus

The host layer (the only part that talks to macOS) has three modes: user window, test window and no window ([`hospedeiro.rs`](../../../crates/host/src/hospedeiro.rs)). With no window, frames go to ordinary memory, which is enough for many things. The test window exists to exercise the real path through AppKit, macOS's interface library. This is how it behaves ([`macos.rs`](../../../crates/host/src/hospedeiro/macos.rs)):

- the process comes in as an accessory, and the window is placed behind the others;
- the window is transparent, doesn't receive the user's mouse and has "Teste do APK Runtime" in its title, because it used to show up on the desktop of whoever was using the Mac, and one measurement stopped halfway with the app closed in an orderly way;
- the clipboard is one private to the process, so as not to touch the user's;
- the appearance is fixed to light, so that the image doesn't depend on the Mac's theme;
- it is the test, not the system, that reports the window as covered.

The tests ask macOS which app is in front and fail if it is one of their processes ([`teste_janela.py`](../../../scripts/teste_janela.py)). Those that open a native window run one at a time. One of them escaped that queue by running per module, and each took the focus from the other. The runner now reads the tests' code and fails if that happens again ([`rodar_testes.py`](../../../scripts/rodar_testes.py)).

### Synthetic input

Synthetic input is the click, key or window change that the app process itself makes during the test. The test creates the event and delivers it straight to the window's view. It asks for no accessibility permission and doesn't move the user's mouse. Even the dead key was tested this way: an event that is created and never sent to the system goes through macOS's composition, and `´` followed by `a` gives `á` ([Step 1](../../roadmap/degrau-1-app-kotlin-em-janela.md)).

The price is a part with no automated test. A window without focus keeps the first click for activating itself, so the event goes straight to the view. The path between the window server and the view is only exercised in a manual script ([Step 4](../../roadmap/degrau-4-conferencia-manual.md)). The details of the window are in [window and frames](janela-e-quadros.md).

On a page, the target can move between reading its position and tapping it. The test only accepts a position that repeated with a frame drawn in between, and then checks which element the click landed on ([`AppPorComandos.kt`](../../../services/src/testeNoRuntime/kotlin/apkruntime/servicos/AppPorComandos.kt)). Before that, a tap on the wrong row showed up as "the terminal didn't respond" ([proof](../../../evidencias/degrau-6/toque-na-lista-que-se-move.txt)).

The screen's scale is synthetic too. The WebView tests only ran on a scale-1 monitor, and on a Retina display the app saw the page scrolled twice as far. They now run at scales 1 and 2, whatever the monitor ([Step 4](../../roadmap/degrau-4-webview.md)).

## An isolated test server

A network test shouldn't depend on the internet or change what the Mac trusts. [`servidor_de_teste.py`](../../../scripts/servidor_de_teste.py) generates the certificate authorities and certificates on the spot (a good one, an expired one, one with another name, and others) and brings up a local server. The Runtime takes that folder in place of the system's trust settings, and nothing goes into the keychain ([network and certificates](rede-e-certificados.md)).

The end-to-end test needs a real program on the other side: Orca, which the public app Orca Mobile pairs with. The developer uses Orca on that same Mac. So the test clones the installed server into a temporary folder, with its own `HOME` and data, under a sandbox profile that denies the user's files, what they installed in `/opt` and `/usr/local`, the keychain, other processes and any port but its own ([`servidor.py`](../../../tests/degrau-6-primeira-entrega/orca/servidor.py), [profile](../../../tests/degrau-6-primeira-entrega/orca/isolamento.sb)). Without Orca installed, the test is skipped with a notice. It belongs to a Step not yet completed, so the local check doesn't run it.

The keychain gets the same care. The test keychain locked itself after 5 minutes or when the Mac slept, and the next command would open a dialog on the screen. Now it is created without a lock, and a locked keychain makes the test fail before the command ([`chaveiro_de_teste.py`](../../../scripts/chaveiro_de_teste.py)).

## Compare the screen with a declared tolerance

The test photographs the window from its layers, with no screen recording permission, and compares it with an image under version control. The tolerance is written in the test, and changing the reference image requires a justification.

| What is compared | Per-channel difference that counts as equal | Pixels allowed beyond that |
|---|---|---|
| Views drawn on the CPU ([test](../../../services/src/testeNoRuntime/kotlin/apkruntime/servicos/TestesDaJanelaNativa.kt)) | 2 levels out of 255 | 0.1% |
| Page drawn by Chromium on the GPU ([test](../../../scripts/teste_cef.py)) | 3 levels out of 255 | 0.1% |

On the CPU, the drawing comes out identical byte for byte, and the slack only covers a change in the rasterisation path.

The image also depends on the instant. `rn-template`, the React Native test app, leaves a square at whatever angle the animation stopped. With the machine loaded the click came late, the angle changed and the picture differed. The fix was to photograph before the animation, not to raise the tolerance.

## Wait for a marker, never for a time

The integration test makes assertions about log lines the app emits. The shared runner reads the output line by line and matches each one against an expression, in order ([`app_em_teste.py`](../../../scripts/app_em_teste.py)). Waiting "two seconds" fails on a slow machine and wastes time on a fast one.

The marker has to mean what the test thinks it means. Some real cases:

- Chromium discards clicks and keys until the document's first paint. The script clicked when loading finished, and on a busy machine the click was lost. The tests now wait for the page to report the paint.
- React Native's "first frame" marker went out with the screen still empty. The test now waits for the frame with the title and compares it ([Step 3](../../roadmap/degrau-3-react-native.md)).
- One test asked the app to end before the thread it wanted stuck had stopped. Now it waits for it to stop.

## One failure in every five runs is a defect

The project's rule: an intermittent test is a defect in the Runtime until proven otherwise, and isn't rerun until it passes ([rules](../../qualidade.md#regras-de-teste)). The cases below show why: several were in the product.

| Observed rate | What it was | How it was found |
|---|---|---|
| 5 in 72 pairings | A new Java array with another one's garbage | Repeating the pairing; then a direct test, with 199 to 240 dirty arrays in every 240 ([report](../../../evidencias/degrau-6/relatorio-do-pareamento.md#o-que-se-achou)) |
| 1 in 4 | A network drop didn't close the write side of a half-closed connection | The connection test in [`teste_rede.py`](../../../scripts/teste_rede.py) |
| 5 in 70 launches | Chromium replaced the memory allocator with the VM running | Opening the app dozens of times ([report](../../../evidencias/degrau-4/relatorio-webview.md#defeitos-achados-por-repetição)) |
| 6 in 100 | The page was born before the window existed | same |
| 3 in 150 | The test page measured zero columns | same; this one was in the test app |
| 1 in 34 | A late error page announced that it had finished | A new test reproduces it 5 times out of 6 without the fix and in none of 6 with it ([report](../../../evidencias/degrau-4/relatorio-webview.md)) |
| 2 in 210 | A test assumed a descriptor number that another thread could free | Repeating the suite; a defect in the test |

The method that keeps coming back:

1. Repeat until you have a rate. Without one, there is no way to know whether the fix did anything.
2. Reduce it to a test that almost always fails. The 1 in 34 case became a 5 in 6 one, and the arrays case became one that always fails.
3. Work out what the green runs prove. After the arrays were fixed, 21 pairings without a failure wouldn't have been enough on their own: the proof was the direct test.
4. When the cause can't be found, record it. A terminal opening went back to the list once, and didn't recur in 281 attempts. The report lists the hypotheses ruled out and what the test now logs for the next time ([report](../../../evidencias/degrau-6/relatorio-do-pareamento.md#o-terminal-que-voltou-à-lista)).

Another trap is the result of a single run. In the JIT prototype (the run-time compiler), all 90 run-tests passed in one run and one failed in each of the next four. The first version of the study said they passed, on the strength of the one good run ([record](../../../evidencias/desempenho/testes-do-art.txt)).

## The Mac sleeps in the middle of the test

Someone closes a laptop's lid. The process freezes, the timeouts expire and the run goes red without a defect. The local check holds off idle sleep with `caffeinate`, which doesn't work with the lid closed.

To know whether there was sleep, [`suspensao.py`](../../../scripts/suspensao.py) subtracts two macOS clocks: the one that counts suspended time and the one that doesn't. If a test failed after going through a sleep, [`repetir_apos_suspensao.py`](../../../scripts/repetir_apos_suspensao.py) runs it exactly once more, and both runs stay in the log. A failure without sleep stays red. In `cargo` the unit repeated is the test executable, and in Gradle it is the whole command, which is weaker.

## Measuring and investigating without a debugger

Without macOS's developer mode, `lldb` can't open the process. The project uses what works without it:

- **A native stack printed by ART itself** on a crash ([patch 0024](../../../patches/art/0024-pilha-nativa-no-macos.patch)).
- **`sample`**, a tool that samples the stacks of a live process. It showed that the VM "stuck" on its first boot was sweeping memory with no chance of finding a spot ([D0.5](../../roadmap/degrau-0-art-macos.md#d05)).
- **macOS crash reports**, also useful for ruling out hypotheses: no report at that time means the process didn't crash.
- **`proc_pid_rusage`** for CPU time, because `ps` rounds to 10 ms, which already gave 0.2% on an idle app ([`teste_janela.py`](../../../scripts/teste_janela.py)).
- **Instructions executed** instead of CPU percentage, which changes with the core's frequency. See [performance](desempenho.md).

Measuring isn't testing. The frame threshold in the animation test went down from 40 to 10 in 2 seconds, because it only proves that the animation runs and stops.

## Pitfalls

| Symptom | Cause | Fix |
|---|---|---|
| A hung program leaves the VM alive after the timeout | The timeout only killed the parent process | A process group of its own, killed as a whole ([D0.6](../../roadmap/degrau-0-art-macos.md#d06)) |
| A keychain dialog in the middle of the run | The test keychain locked itself | [`chaveiro_de_teste.py`](../../../scripts/chaveiro_de_teste.py) |
| An error only on Retina displays | Tests only at scale 1 | Run at both scales |
| A patch test gives the old result | The copy preserves dates and nothing is recompiled | Rebuild when the tree is recreated ([D0.3](../../roadmap/degrau-0-art-macos.md#d03)) |
| A failure blamed on sleep when the Mac slept after it | The runner read the line after the simulated sleep | The sleep waits for the line to be read ([`teste_suspensao.py`](../../../scripts/teste_suspensao.py)) |

## Measured numbers

| What | Value | Where it was measured |
|---|---|---|
| Script tests in the local check (2026-12-24) | 362 tests in 256 s, 2.0 cores on average | [MacBook, arm64 macOS](../../../evidencias/degrau-6/pilha-7-verificacao-local.log) |
| ART subset, cold and warm (2026-12-19) | 87 s and 53 s | [10-core MacBook](../../medicoes/degrau-0.md) |
| Incremental local check, wall time only (2026-12-19) | from 3 min 43 s to 4 min 38 s | [MacBook](../../medicoes/degrau-b.md) |
| ART rebuilt from scratch within the local check (2026-12-19) | 11 to 13 min | [MacBook](../../medicoes/degrau-b.md) |

The last two numbers predate a good part of today's tests.

## Still unanswered

- There is no automated comparison with a real Android. The expected results come from the specification, AOSP's tests, the headers and reading the framework.
- Of AOSP's tests, only the ART subset runs. The table in [`qualidade.md`](../../qualidade.md) mentions `libcore` tests, and there is no runner for them.
- Rerunning after a suspension was tested with simulated sleep. The [report](../../../evidencias/degrau-6/relatorio-produto.md) records that a real one was still to be done.
- Clicks, keyboard and trackpad coming from the system, changing monitors with the window open and the real clipboard depend on manual checking.
- Code coverage isn't measured.

## Read more

- [Quality](../../qualidade.md), the levels of testing and the definition of done.
- [`scripts/testar`](../../../scripts/testar), what the test stage runs.
- [Step 1](../../roadmap/degrau-1-app-kotlin-em-janela.md), window and synthetic input.
- [WebView report](../../../evidencias/degrau-4/relatorio-webview.md), the hunt by repetition.
- [Pitfalls](armadilhas.md), the defects of the whole project.
