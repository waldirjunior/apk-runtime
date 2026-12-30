# Guides by subject

These guides record what the project learned while making an Android app run as a native Mac app, with no emulator and no virtual machine. Each one covers a subject: the problem, what was tried, what worked and why, the pitfalls, the numbers and what is still unanswered.

They are for people who can program and don't know the project. Every technical claim leads to the code, patch, test or measurement behind it.

## Where to start

- To understand the whole: [overview](visao-geral.md).
- If you have a similar bug: [pitfalls](armadilhas.md), a table of symptom, cause and fix.
- To find out whether it is fast: [performance](desempenho.md).

## The guides

| Guide | The question it answers |
|---|---|
| [Overview](visao-geral.md) | What happens between clicking the icon and the first frame? |
| [ART on macOS](art-no-macos.md) | How does Android's virtual machine, garbage collector included, run on a Mac? |
| [The framework without the system](framework-sem-o-sistema.md) | How do the Android classes work without the Android services? |
| [Native libraries](bibliotecas-nativas.md) | How does an Android `.so` file load into a macOS process? |
| [Window, drawing and frames](janela-e-quadros.md) | How does the app's screen reach the window, and why was 60 frames per second hard? |
| [WebView on CEF](webview-sobre-cef.md) | How does Chromium back Android's `WebView`? |
| [React Native and Hermes](react-native-e-hermes.md) | What does a React Native app ask of Android? |
| [Isolation and secrets](isolamento-e-segredos.md) | What separates an app from the rest of the computer, and where do its passwords live? |
| [Network and certificates](rede-e-certificados.md) | How does the app use the Mac's network, and whom does it trust? |
| [Installing and opening](instalar-e-abrir.md) | How does an APK become a Mac app, and how is it updated? |
| [Building and publishing a version](publicar-uma-versao.md) | What goes on a version's page, and in what order? |
| [Performance](desempenho.md) | What does it cost, how was that measured, and which measurement mistakes were made? |
| [Testing a runtime](testar-um-runtime.md) | How do you know it is right without an Android next to it? |
| [Licences](licencas.md) | What was left out, and why? |
| [Agents in parallel](agentes-em-paralelo.md) | How was the project built with coding agents? |
| [Windows and Linux](windows-e-linux.md) | What can be reused on other systems? |
| [Pitfalls](armadilhas.md) | Which bugs cost the most, and how do you recognise them? |

## How to read them

- A **Step** (*Degrau*) is a stage of the project. Its file records what happened, in the order it happened. The guide sums up the subject and points to the record ([roadmap](../../roadmap/README.md)).
- An **ADR** is an architecture decision, with the options that were turned down ([`docs/adr/`](../../adr)).
- The project's terms are in the [glossary](../../../GLOSSARY.md).
- Every guide opens with a **Status** line saying what works today. The **Still unanswered** section says what hasn't been proven.
- The numbers come from a MacBook with an Apple M4, on the date each table gives.

## When a link leads to Portuguese

The project is written in Portuguese. These guides exist in both languages ([in Portuguese](../../guias/README.md)); only the guides are bilingual, and everything they link to is in Portuguese only: the ADRs, the Steps, the measurements, the research, the reports, the glossary, the patch headers and the names in the code. The guides are meant to be enough on their own: you follow a link to check a claim, and the numbers, commands, symbols and tables there read the same in any language.

These are the terms you will meet on the other side of a link:

| In these guides | In the Portuguese documents and the code |
|---|---|
| Step, Ladder | Degrau, Escada |
| Anchor app | App âncora |
| Installation, Installer | Instalação, Instalador |
| Launcher | Lançador |
| Stand-in service | Serviço falso |
| Host layer | Camada de hospedeiro |
| System facade | Fachada de sistema |
| Native window, app window | Janela nativa, Janela do app |
| Layer | Camada |
| Frame | Quadro |
| Isolated process | Isolado |
| Local check | Verificação local |
| Stop rule | Critério de parada |
| Gate | Portão |
| Track | Frente |
| Measurement | Medição, medida |
| Evidence | Evidência |

## Keeping them up to date

When a change lands in `main` and alters something a guide states, the guide changes with it, in both languages. `./verificar` fails when a guide changes in only one of them, and `scripts/guias_nas_duas_linguas.py --gravar` records the new versions once they have been checked. The performance numbers live in a single table, in [performance](desempenho.md#todays-numbers). A guide doesn't repeat the Step's record, and doesn't replace it.
