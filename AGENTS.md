# For coding agents

Read this first, whether you work on the project or are helping someone contribute to it.

## What this is

A runtime that opens one Android app as an ordinary desktop app. It runs Android's real virtual machine (ART) and real framework, from AOSP (ART is compiled from source; the framework classes come precompiled, see [ADR 0006](docs/adr/0006-origem-do-framework.md)), inside a normal process: no emulator, no virtual machine, no system image. It works on macOS with Apple Silicon. Windows and Linux are being started.

- What works and what does not: [`README.md`](README.md).
- How it works, one subject at a time: [guides](docs/en/guides/README.md). Start with the [overview](docs/en/guides/visao-geral.md).
- The words the project uses: [`GLOSSARY.md`](GLOSSARY.md), in Portuguese, with a [table of terms](docs/en/guides/README.md#when-a-link-leads-to-portuguese) in English.
- **You are on a PC, to work on Windows or Linux:** go to [`docs/roadmap/continuar-no-windows-e-linux.md`](docs/roadmap/continuar-no-windows-e-linux.md) now. It says what to do first.

## Rules that are never broken

The full list, with how each one is checked, is in [`docs/guardrails.md`](docs/guardrails.md). If a task can only be finished by breaking one, stop and say so.

1. **No emulator, no virtual machine, no Android image.** Not as a shortcut, not for testing. WSL 2 is a virtual machine: it may be the machine where the Linux port is built and tested ([goals L0.1 to L0.4](docs/roadmap/continuar-no-windows-e-linux.md#se-o-linux-for-o-wsl-2)), and nothing else. On Windows the runtime is a Windows process, and no Windows test passes through WSL.
2. **No fake success.** A function, symbol or service that is not implemented fails with its name. Never write an empty function that returns zero.
3. **In our own code, only the host layer talks to the operating system**: `crates/host`, and `glue/cef` for the page engine.
4. **`unsafe` Rust only in** `crates/host`, `crates/loader` and `crates/shims`.
5. **No test is turned off, loosened or deleted to make a check pass.** A test that fails now and then is a bug until proven otherwise.
6. **No TODO, placeholder or simplified version** in delivered code.
7. **No secrets, and no personal data**: no names, e-mail addresses, home folder paths, serial numbers or IP addresses in code, documents, logs or screenshots.
8. **No third-party APK in the repository.** Downloads come from official sources, pinned by commit or SHA-256 in [`fontes.json`](fontes.json).
9. **Nothing is left running** after a build or a test.

## Where code may come from

- Allowed: Apache-2.0, BSD, MIT, ISC, zlib, Unicode-3.0 and public domain. The few exceptions are named one by one in the [guardrails](docs/guardrails.md#g1-licenças).
- **Never copy or adapt code from** ATL (Android Translation Layer), WineDroid, Waydroid, Anzu, Mac.apk, `bionic_translation`, libhybris, `libhoudini` or `libndk_translation`. The same goes for the projects named in the [Windows study](docs/pesquisa/windows.md#o-que-já-existe).
- Code with no declared licence is not free to use.
- If your change imports or adapts anything, say where it came from in the commit, in [`NOTICE`](NOTICE) and in [`THIRD_PARTY.md`](THIRD_PARTY.md).
- Every new code file starts with the MPL-2.0 notice. `scripts/avisos_de_licenca.py --gravar` adds it.
- A change to AOSP is a small patch in `patches/`, one subject per file, with the reason in the header.

## How to check your work

**On a Mac with Apple Silicon:** `./verificar` runs everything, and `./verificar --rapida` runs only formatting, lint and the project's rules. [`docs/qualidade.md`](docs/qualidade.md) says what "done" means.

**Anywhere else, `./verificar` does not run yet.** What does run is listed in [the document for the PC](docs/roadmap/continuar-no-windows-e-linux.md#o-que-roda-num-pc). Say in your report that the macOS check was not run.

**How a change gets in:** work on a branch and open a pull request to `main`. Nobody pushes to `main` directly. A maintainer runs `./verificar` on a Mac over your branch, and the pull request is merged, under your name, only when it is green.

New code comes with its test in the same change. For a bug, write the test first and watch it fail without the fix.

## How to write

- **Language:** documents, code comments, tool messages and commit messages are in Portuguese. The guides exist in Portuguese and English, and both change together. This file and `README.md` are in English. If you do not write Portuguese, write in English and say so.
- **Commits:** one subject each. The first line says what is now true, in a full sentence, and not what you did: "O app avisa quando a rede cai", not "adiciona aviso". The body says why, when that is not obvious.
- **Decisions:** one that is hard to reverse, surprising, and had real alternatives becomes an ADR in [`docs/adr/`](docs/adr/). It has the status, the decision, the options turned down with the reason, and the consequences. A new one is born `proposed`. Only the project owner accepts it. An accepted ADR is not rewritten: a dated note goes at the end, or a new ADR replaces it.
- **Numbers and claims:** every one points to a measurement, a test, a patch or a source. Say what you measured, what you read and what you are assuming.

## What you do not decide alone

Stop and ask the project owner about:

- accepting an ADR, or changing the guardrails, the definition of done or an accepted decision;
- a new licence, a new dependency, or redistributing someone else's binary;
- spending money, creating an account, or installing anything that needs administrator rights;
- publishing, pushing to `main`, or making a release;
- declaring a Step finished, or going on after its stop rule is reached;
- a change to code that another system already uses, when you cannot run that system's checks.

## How to report

Say what you did, what you found and what is left. Always say what you did not verify. If a test failed, show the output. Never report as done something you did not run.
