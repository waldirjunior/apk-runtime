# Performance: what was measured, with which tool, and with which mistakes

This guide explains what it costs to run an Android app on this Runtime, how each number was measured, where the time goes, and which measurement mistakes the project made.

Status: in `main`, Java is interpreted by nterp, ART's fast interpreter, and memory, leftover processes and CPU with Orca Mobile idle meet their goals; the JIT compiler is in progress outside `main`.

## The problem

The Runtime runs ART, Android's Java virtual machine, in an ordinary macOS process. On Android, ART compiles the system's code at the factory and the app's on the device. Here, everything that is Java goes through an interpreter, nterp ([how](art-no-macos.md#nterp-with-the-c-interpreter-in-reserve)). The C++ code of the app, of React Native and of the JavaScript engine runs directly on the processor.

The project owner set two conditions at the start: don't make the computer slow, and leave room to grow with performance. They became a budget, with a goal per measure ([plan](../../plano.md#5-orçamento-de-desempenho)):

| Measure | Goal |
|---|---|
| Memory, adding the app and its helpers, with one terminal open | up to 700 MB |
| CPU with the app idle on its home screen and the window visible | up to 25 million instructions per second |
| Cold launch, after restarting the Mac | up to 3 s |
| Scrolling and animation | 60 frames per second |
| Processes with the app closed | zero |

**Orca Mobile**, a public React Native app, is the anchor app: the one that has to work for the first release to count as done. The numbers below are its own, except where the text says otherwise.

## Today's numbers

This is the table to update when the JIT lands in `main`. All of them are from a MacBook with an Apple M4 and macOS 26.7.5. The Step J rows are with nterp; memory is still from the `switch` interpreter, from before.

| What | Value | Meets the goal? | Where it was measured |
|---|---|---|---|
| Memory with one terminal open | 451 MB; in a one-off reading, in real use, 547 MB | Yes | [Step 6](../../medicoes/degrau-6.md), 2026-12-23 and 24 |
| Memory on the home screen, unpaired | 185 MB | Yes | [Step 5](../../medicoes/degrau-5.md), 2026-12-23 |
| Idle on the home screen | 17.5 million instructions per second; with `switch`, 37.7 | Yes | [Step J](../../medicoes/degrau-j.md), 2026-12-24 |
| Launch, with the files already in memory | 1.00 s; with `switch`, 1.38 | Not what the goal measures | [Step J](../../medicoes/degrau-j.md#tempo-e-quadros), 2026-12-24 |
| Cold launch | not measured | | |
| Scrolling | 59.9 frames per second | Yes, within the variation between runs | [Step J](../../medicoes/degrau-j.md#tempo-e-quadros), 2026-12-24 |
| Page transitions | 59.1 frames per second; with `switch`, 58.1 | **No** | [Step J](../../medicoes/degrau-j.md#tempo-e-quadros), 2026-12-24 |
| Processes 5 s after closing | 0 | Yes | [Step 5](../../medicoes/degrau-5.md), 2026-12-23 |

A minimal Kotlin app, without React Native, costs far less: 0.77 s from the command line to the first frame, 71 MB idle and 0.00% CPU ([Step 1](../../medicoes/degrau-1.md)). What Orca Mobile costs while idle comes from what the app asks for, as the next section shows.

## Where the time goes

### The idle app works 60 times a second

React Native asks for a notice on every beat of the screen while the app is in front, whether or not there is something to draw. Orca Mobile adds an animation library that does the same. That makes 60 rounds a second, without a single new pixel. The bill by owner: 28% for the animation library, 22% for React Native, 13% for the timers and the rest of the app, and 37% for the framework, which delivers the beat ([report](../../../evidencias/degrau-6/relatorio-do-pareamento.md#a-cpu-parada)).

The same happens on Android. The difference is the price of each round, because here every Java instruction is interpreted:

| Operation, in machine instructions | `switch`, until 2026-12-24 | nterp, today |
|---|---|---|
| Calling a virtual method | 1,095 | 216 |
| A call from Java to native code (ordinary JNI) | 2,079 | 786 |
| One message in Android's queue | 94,351 | 44,632 |
| One frame with an empty notice | 391,761 | 149,960 |

The `switch` values are from the [study](../../pesquisa/desempenho-do-java.md#para-onde-vão-as-700-mil-instruções), and the nterp ones from [Step J](../../medicoes/degrau-j.md#custo-de-cada-operação). The `switch` frame was measured before tracing was removed, as described below.

### Drawing isn't the bottleneck

Skia, Android's drawing library, runs on the CPU. In a scale-2 window covering almost the whole screen, with 4.9 million pixels, the median was 2.9 ms per frame, in a period of 16.7 ms ([measurement](../../pesquisa/desempenho-do-java.md#os-quadros-que-faltam)). The plan was to switch to the GPU if frames were missing. Measuring showed that the switch wouldn't bring them back.

## What made the Runtime faster

Each row is a change in `main`. Unless the row names another source, the before and after are from the [same study](../../pesquisa/desempenho-do-java.md#o-que-já-foi-corrigido).

| Change | Before | After |
|---|---|---|
| The frame clock asks macOS for a precise timer ([`quadros.rs`](../../../crates/host/src/quadros.rs)) | 55.8 frames per second while scrolling | 59.9 |
| The drawing thread waits on the same timer ([patch](../../../patches/frameworks/base/0066-espera-precisa-no-renderthread.patch)) | 30 to 44 frames per second when touching a button | 60 |
| Checking the message queue without waiting no longer goes through a timer ([`fila.rs`](../../../crates/host/src/fila.rs)) | 10,000 instructions | 1,716 |
| Android 16's tracing, turned off but still called, is taken out of the message queue ([record](../../../patches/frameworks/rastreamento-fora-da-fila-de-mensagens.md)) | 154,850 instructions per message | 94,351 |
| The system classes aren't verified again on every launch ([patch](../../../patches/art/0066-verificar-so-as-classes-do-app.patch)) | 1.42 s to launch | 1.32 s |
| Java runs on nterp instead of `switch` ([ADR 0033](../../adr/0033-nterp-com-a-base-da-janela-no-x20.md), [measurement](../../medicoes/degrau-j.md)) | 37.7 million instructions per second with the app idle | 17.5 million |
| With the window covered, the clock ticks every 250 ms ([ADR 0032](../../adr/0032-relogio-de-quadros-lento-com-a-janela-coberta.md)) | 1.1% to 1.4% of a core, in the React Native template | 0.10% |

A memory change counts too. macOS wasn't giving back the memory ART freed, and the whole heap stayed resident. The fix took the test set's peak from 261 to 124 MB ([Step 0](../../medicoes/degrau-0.md), [patch](../../../patches/art/0030-zerar-e-devolver-memoria-no-macos.patch)).

## What is missing: the JIT

ART has three modes. `switch` is the C++ interpreter, the slowest. **nterp**, today's, is an interpreter written in assembly, which generates no code. The **JIT** compiles the most used methods while the app runs. A prototype measured all three with Orca Mobile, before nterp landed ([study](../../pesquisa/desempenho-do-java.md#recomendação)):

| | `switch` | nterp, prototype | nterp and JIT, prototype |
|---|---|---|---|
| Launch, files in memory | 1.34 s | 0.99 s | 0.88 s |
| Idle, instructions per second | 42 million | 19 million | 13 million |
| Page transitions, frames per second | 57.4 | 58.7 | 59.0 |

nterp delivered close to three quarters of the gain. The JIT carries a bigger risk: a compiler bug gives a wrong result, not just slowness. In the prototype, compiling everything, one of ART's 90 tests failed in four runs out of five ([detail](../../pesquisa/desempenho-do-java.md#o-nterp-e-o-jit-no-macos)). The project owner decided to do both. nterp is in `main`, the JIT is going on outside it, and these numbers belong to the prototype, not to the product.

## How to measure

| What | Tool | Why |
|---|---|---|
| CPU work | Instructions executed, from macOS's `proc_pid_rusage` ([`comparar.py`](../../../tests/desempenho-do-java/comparar.py)) | Doesn't change with the processor's frequency. Varies by less than 1% between identical runs |
| Cost of a Java operation | The same reading around a loop ([`medir_custo_do_java.py`](../../../tests/desempenho-do-java/medir_custo_do_java.py)) | Separates the interpreter from the rest of the app |
| Memory | Physical footprint (`Physical footprint` in `vmmap`) | Resident memory counts file pages that the system discards whenever it likes |
| Time per frame | `FrameMetrics`, from the framework itself ([Step 1](../../medicoes/degrau-1.md)) | Separates the UI thread from drawing and delivery |
| Launch | From the command to the frame that shows the screen, confirmed by image ([Step 3](../../medicoes/degrau-3.md#abertura)) | React Native's "content on screen" notice goes out before there is content |
| Two versions of the Runtime | Runs alternating between them, on the same machine ([`comparar.py`](../../../tests/desempenho-do-java/comparar.py)) | The machine's load weighs the same on both |

Two rules helped. The first is to record the machine's load along with the number. The second is not to measure responsiveness at low priority: the project's tests run with reduced priority, and there the same app gave 16 to 17 frames per second, against 61 at normal priority ([report](../../../evidencias/degrau-5/relatorio-orca.md)).

## The measurement mistakes we made

**CPU percentage was measuring the processor.** The same app, idle, gave 3.13%, 1.99% and 0.76% in three consecutive stretches, with the same number of instructions ([measurement](../../medicoes/degrau-5.md#cpu-parado)). When the machine is quiet, macOS puts the app on a slow core, and the same work shows up as more CPU. The 1% goal was replaced by a ceiling on instructions.

**Resident memory varied with no change in the app.** It went from 124 to 177 MB over five identical runs ([Step 1](../../medicoes/degrau-1.md)). The project switched to the physical footprint.

**The test got into the bill.** The thread driving the app in the test reread a file every 20 ms and by itself spent 5% to 7% of a core ([report](../../../evidencias/degrau-6/relatorio-do-pareamento.md#a-cpu-parada)). Now it sleeps until it gets a command.

**The scrolling script wasn't scrolling all the time.** It hit the end of the page and stopped, and with no change on the screen there is no new frame. The template's animation had another ceiling: on every turn, 360 degrees and 0 degrees give the same image, and the most it could reach was 59.5 ([Step 3](../../medicoes/degrau-3.md#fluidez)).

**The machine's load took the blame.** The first smoothness measurements missed the goal with the machine busy, and that was the suspicion recorded. There was also a defect in the Runtime: macOS's ordinary timer delayed each frame by up to half a period. It only came to light when someone measured the delay, instead of waiting for an idle machine.

**One good run became a conclusion.** The first version of the JIT study said that all 90 tests passed in "compile everything" mode. It was the only good run out of five ([detail](../../pesquisa/desempenho-do-java.md#o-nterp-e-o-jit-no-macos)).

**Energy looked like a good goal.** It came out of two 15-second runs. In five 60-second runs, it varied too much ([measurement](../../pesquisa/desempenho-do-java.md#a-meta-de-cpu-parada)).

**The first run of a fresh copy was mistaken for a cold launch.** It takes 5.38 s, against 1.48 s in the same measurement with the files in memory. Of the extra 3.9 s, 3.7 s go by before the app begins ([Step 5](../../medicoes/degrau-5.md#abertura)). The likely cause is macOS checking every file it has never seen. That happens once per installation of the Runtime.

**One phase of the launch came out with negative time.** The app had started writing its log in its own time zone, and the measuring tool compared it with the Mac's time ([Step 5](../../medicoes/degrau-5.md#abertura)).

## Pitfalls

| Symptom | Cause | Fix |
|---|---|---|
| Idle CPU changes from one measurement to the next with no change in the app | The percentage depends on the core's frequency | Count instructions |
| Frames dropped with the CPU almost idle | An ordinary timer, which macOS coalesces with others and delays | `NOTE_CRITICAL` in `kqueue`, only with the window visible |
| Memory that grows with `-Xmx`, without the app using it | On macOS, ART was zeroing with `memset` instead of giving the pages back | [Patch `art/0030`](../../../patches/art/0030-zerar-e-devolver-memoria-no-macos.patch) |
| A third of the calls in each message do nothing | Android 16's tracing, turned off, still builds its objects | [Removed while building the framework](../../../patches/frameworks/rastreamento-fora-da-fila-de-mensagens.md) |
| CPU busy after the first key in a field | AppKit kept trying to offer passwords and the sandbox kept refusing | A preference that turns the offer off ([window and frames](janela-e-quadros.md#pitfalls)) |
| A lone 18 s launch | First run of a freshly built package | Discard the first one, and say so ([Step 6](../../medicoes/degrau-6.md)) |

## Still unanswered

- **The cold launch.** It means restarting the Mac three times, and that hasn't been done yet in any mode.
- **Continuous use.** With the terminal open and in use, a one-off reading gave 15% to 17% of a core for the app alone ([Step 6](../../medicoes/degrau-6.md)). No scripted test covers that case.
- **A truly idle machine.** Several measurements were made with other work in progress, and the documents say which.
- **Why the drawing thread gets slower** with nterp and, in the prototype, with the JIT.
- **Compiling at install time.** It has only been studied on paper. macOS doesn't execute code from an unsigned file, and that changes the design ([study](../../pesquisa/desempenho-do-java.md#compilar-na-instalação-aot)).
- **Other Macs.** All the measurements are from a single machine.

## Read more

- [Java performance in the Runtime](../../pesquisa/desempenho-do-java.md), the full study.
- Measurements by Step: [0](../../medicoes/degrau-0.md), [B](../../medicoes/degrau-b.md), [1](../../medicoes/degrau-1.md), [3](../../medicoes/degrau-3.md), [4](../../medicoes/degrau-4.md), [5](../../medicoes/degrau-5.md) and [6](../../medicoes/degrau-6.md).
- [Performance budget](../../plano.md#5-orçamento-de-desempenho), with the reason for each goal.
- [Window, drawing and frames](janela-e-quadros.md), about the 60 frames per second.
- [Raw outputs of the study](../../../evidencias/desempenho/medicoes.txt).
