# How the project was built with agents in parallel

This guide explains how one person and several coding agents built the Runtime on a single machine: how the work was divided, what keeps one agent from getting in another's way, who checks, and what went wrong.

Status: the method below is the one in force in `main`; part of the rules is checked by a program and part depends on review.

## The problem

A coding agent is a language model that reads and writes files and runs commands. It works fast and writes with the same confidence when it is right and when it is wrong. Three risks appear when several work together:

- An agent declares finished what isn't.
- Two agents touch the same place, or compete for the same machine.
- A decision only a person can make goes by without that person seeing it.

There was one more condition here. The machine is a 10-core laptop in use by the project owner, who asked for it not to be made slow ([plan](../../plano.md#2-premissas-e-como-cada-uma-é-cobrada)).

## The work is a ladder of apps

The plan isn't a list of components. It is a sequence of apps, each harder than the last, called the **Ladder**. Each app is a **Step** ([roadmap](../../roadmap/README.md)).

| Step | App | What it proves |
|---|---|---|
| 0 | Loose Java programs | Android's virtual machine runs on macOS |
| B | Minimal Kotlin app, no window | The framework comes up without the Android system |
| 1 | The same app, in a window | Drawing and input |
| 2 | An app with a native library | The loader and the system functions |
| 3 | React Native template | A large framework on top of everything |
| 4 | An app with a WebView | The page engine |
| 5 and 6 | Orca Mobile, the anchor app | A real public app, all the way to pairing and using the terminal |

This helps agents in a practical way. "Implement Binder" has no clear end. "The app prints `onResume`" does. Each Step is divided into goals, and each goal has a result and the check that proves it.

Every Step has a time limit and a **stop rule**: when it goes past twice the limit, work stops and the project owner decides. No Step came close. The ART port had 12 weeks and was closed the day after it began ([record](../../roadmap/degrau-0-art-macos.md)). The estimates served to order the work, and got its size wrong.

## Who decides what

| Role | What it does | What it doesn't do |
|---|---|---|
| Project owner | Accepts architecture decisions, licences, spending and the gates | |
| Coordinator, an agent | Divides the work, runs the final check, writes the governance documents | Doesn't accept licences or spending |
| Track, one agent per subject | Implements its subject's goals | Doesn't declare a Step completed or change a rule |
| Reviewer, an agent without the author's context | Tries to break the result | Doesn't fix |

A **gate** is a point where the work only goes on with the project owner's decision, such as accepting where the framework comes from or choosing the type of sandbox ([list](../../roadmap/README.md#portões)). Decisions that are hard to reverse become an ADR, a short document with the options turned down and the reason. The question put to the project owner has to be about the effect, not the mechanism. The one about ART's 4 GiB window had to be asked again, because the owner read a memory cost into it ([ADR 0009](../../adr/0009-janela-de-referencias-do-heap-alinhada-a-4-gib.md)).

The rules no agent may break are in a single file ([guardrails](../../guardrails.md)). Each one says whether it is checked by a program or by review. The ones checked by a program run before every commit.

## Tracks at the same time, on one machine

Until Step 1, one agent worked at a time. After that, the work was divided into **tracks**: native libraries, WebView, product, React Native, Orca Mobile and network ([track rules](../../roadmap/README.md#frentes-em-paralelo)).

```mermaid
flowchart LR
    A["Track A: its own tree and branch"] --> T["Heavy work lock"]
    B["Track B: its own tree and branch"] --> T
    T --> V["Full check"]
    V --> I["Integration lock"]
    I --> M["main, fast-forward only"]
```

What makes it work:

- **One git tree per track** (`git worktree`), with its own build output. The Android sources are cloned by the file system, which takes almost no extra disk ([`preparar-arvore`](../../../scripts/preparar-arvore)).
- **A shared lock for heavy work.** Building and testing with more than two cores waits its turn. Whoever waits can see who holds the lock ([`trava.sh`](../../../scripts/lib/trava.sh)). The check releases the lock between stages.
- **Low priority and a core limit** on every build and test. A program fails if a build script doesn't go through those limits ([`ambiente.sh`](../../../scripts/lib/ambiente.sh)).
- **Reserved numbers.** Each track has its own range of ADRs and patches. Two agents never create the same `0042`.
- **Integration through a single command** ([`integrar`](../../../scripts/integrar)). It rebases, runs the check, pushes the branch and opens the pull request with the result. If anything fails, nothing leaves the machine.
- **A backup** of uncommitted work, in git, at least every 30 minutes.

One full check per goal became expensive as the tracks grew. In a new tree, with everything still to compile, it took 88 minutes, some 30 of them waiting for the lock ([report](../../../evidencias/degrau-6/relatorio-produto.md#árvore-nova-do-zero)). The way out was to stack the finished commits of several tracks and check the stack once.

## Reviewers who try to break the result

What paid off most was asking another agent to prove that the work was wrong. The reviewer gets the code, not the author's conclusion. Each finding becomes a test that fails **before** the fix.

| What was reviewed | What turned up |
|---|---|
| Window and input | A key stuck after a shortcut, a dialog behind the window, and a test that passed with a blank window ([fixes](../../roadmap/degrau-1-app-kotlin-em-janela.md#correções-da-revisão)) |
| Loader and shims | Twelve points: nine were defects and three didn't hold up. The tests written to check them found four more, one of them serious ([report](../../../evidencias/degrau-2/revisao-loader-e-shims.md)) |
| WebView | Eleven points, two of which didn't hold up ([report](../../../evidencias/degrau-4/relatorio-webview.md#revisão-independente)) |
| Key vault | Seven defects in the first version. In the worst, the vault wouldn't have opened in real use, and the tests couldn't see it ([report](../../../evidencias/degrau-6/relatorio-produto.md#o-que-deu-errado)) |
| Network | A server certificate became an authority, and dead connections stayed open ([report](../../../evidencias/degrau-6/relatorio-da-rede.md#revisão-da-rede-2026-12-23)) |

Two lessons come out of the table. Reviewers get things wrong too: some of the points fell when someone wrote the test. And the test written to check one point often finds another defect next to it.

The rule that holds this up is simple: **whoever does the work doesn't declare it done**. The coordinator runs the check and shows the output to the project owner ([quality](../../qualidade.md#definição-de-concluído-comum-a-todos-os-degraus)).

## What went wrong

**Uncommitted work vanished.** The computer restarted while work was being split into commits. The only complete copy was in `/tmp`, which macOS clears at startup. Part of it was recovered from the record of the agent's conversation. That is where the rule of backing up inside git itself comes from ([rule 6](../../roadmap/README.md#frentes-em-paralelo)).

**Two tracks did the same thing.** React Native's and WebView's wrote scrolling at the same time, and one was thrown away ([report](../../../evidencias/degrau-4/relatorio-webview.md#decisões-em-adrs-propostos)). Two also fixed the same [signal defect](../../../patches/art/0055-sinal-ignorado-no-fim-da-vm.patch), with patches that didn't apply together.

**A decision came in underneath someone's work.** The sandbox reached `main` while the WebView track was moving forward, and the WebView stopped opening inside it. Integrating more often shows this early.

**The tests bothered the person using the machine.** A diagnostic may have shown a password prompt on the screen for about two seconds. A test server left a crash report in the user's folder. Today the tests use their own keychain, clipboard and folders ([testing a runtime](testar-um-runtime.md)).

**A test talked to the internet.** The anchor app looks for a new version when it opens, and the rule was that no test leaves the machine ([report](../../../evidencias/degrau-5/relatorio-orca.md#regras-quebradas)). The fix wasn't to ask for care: the tests now run without an outside network by construction ([network and certificates](rede-e-certificados.md)).

**The computer slept in the middle of the check**, and nobody knew whether the failures were real. The check now measures sleep ([report](../../../evidencias/degrau-6/relatorio-produto.md#o-que-deu-errado)).

**A conclusion came from a single run**, in more than one study. The JIT case is in [performance](desempenho.md#the-measurement-mistakes-we-made), and the Windows one in [Windows and Linux](windows-e-linux.md#pitfalls).

## What to copy from this method

1. Define each goal by the check that proves it.
2. Put the rule in a program whenever you can. The one about no test leaving the machine only really held once it became code.
3. Give each agent a tree of its own, and all of them a shared lock for whatever is heavy.
4. Ask another agent to break the result, and require a test that fails before the fix.
5. Keep the raw output. Several conclusions were corrected by rereading it.
6. Ask for the report to say what wasn't verified. Every track's report has that section.
7. Leave licences, money, publication and acceptance to a person.

## Pitfalls

| Symptom | Cause | Fix |
|---|---|---|
| A check started in the background never ends | With `&`, the script is born with a signal ignored, and the VM was waiting for it | [Patch `art/0055`](../../../patches/art/0055-sinal-ignorado-no-fim-da-vm.patch) |
| The commit hook fails in a secondary tree | git passes `GIT_DIR` to the hook, and commands in other folders obey it | Remove the `GIT_*` variables ([`guardrails.py`](../../../scripts/guardrails.py)) |
| The same app gives 16 or 61 frames per second | The test ran at low priority and with another app open alongside | Measure at normal priority ([report](../../../evidencias/degrau-5/relatorio-orca.md#para-o-degrau-6)) |
| A test passes alone and fails with the others | Two tests opened a window at the same time, and one took the focus from the other | A single queue for the screen ([`rodar_testes.py`](../../../scripts/rodar_testes.py)) |
| Replacing the build folder breaks the installed apps | The apps opened the Runtime in the build folder | A Runtime installed separately ([ADR 0047](../../adr/0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md)) |

## Measured numbers

| What | Value | Where |
|---|---|---|
| Steps 0, B, 1 and 2: from start to completion | 1, less than 1, 3 and 1 day, against limits of 12, 4, 3 and 4 weeks | [Roadmap](../../roadmap/README.md), 2026-12-18 to 23 |
| Preparing a new tree | 178 s | [Report](../../../evidencias/degrau-6/relatorio-produto.md#árvore-nova-do-zero) |
| Full check, with the build ready | 5 min, with 259 script tests | Same |
| Full check, everything to compile | 88 min, some 30 waiting for the lock | Same |

The days are calendar days, with one or more agents working.

## Still unanswered

- **The cost in tokens and money** isn't measured in the project's documents.
- **How much the division into tracks sped things up.** There was no comparison with the same work done in sequence.
- **Whether the code stands up without the agents that wrote it.** The ADRs, the reports and these guides exist for that, and nobody from outside has tested them yet.
- **Outside collaboration.** The method assumes a single machine and local git. An open project would need another way of checking.

## Read more

- [Roadmap](../../roadmap/README.md), the Ladder, the gates and the track rules.
- [Guardrails](../../guardrails.md) and [quality](../../qualidade.md).
- [Testing a runtime](testar-um-runtime.md).
- Track reports: [loader](../../../evidencias/degrau-2/relatorio-loader.md), [shims](../../../evidencias/degrau-2/relatorio-shims.md), [WebView](../../../evidencias/degrau-4/relatorio-webview.md), [Orca Mobile](../../../evidencias/degrau-5/relatorio-orca.md), [network](../../../evidencias/degrau-6/relatorio-da-rede.md) and [product](../../../evidencias/degrau-6/relatorio-produto.md).
