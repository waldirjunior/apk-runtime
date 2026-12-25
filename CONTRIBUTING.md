# Contributing

APK Runtime is an experiment. Bug reports and reports from other Macs are the most useful help right now.

## Report something

Use the [issue templates](https://github.com/waldirjunior/apk-runtime/issues/new/choose): a failure, a run on another Mac, or an app you tried. Do not paste secrets, pairing codes, credentials or personal data, and do not attach APKs. Security problems go [in private](SECURITY.md).

## Send a change

1. Read [`AGENTS.md`](AGENTS.md). It has the rules of the project, for people and coding agents alike. The full list is in [`docs/guardrails.md`](docs/guardrails.md), in Portuguese.
2. Work on a branch and open a pull request to `main`. New code comes with its test.
3. Run `./verificar` (verify) on an Apple Silicon Mac if you have one. Without one, say so in the pull request. The CI on Linux covers only [part of the checks](README.md#what-the-ci-does-not-test).

Commit messages and documents are in Portuguese. If you do not write Portuguese, write in English and say so. The guides exist in both languages and change together.

Never copy or adapt code from the projects listed in [`AGENTS.md`](AGENTS.md#where-code-may-come-from), and say where any imported code came from.

Contributions are accepted under the license of the file they change. Our code is [MPL-2.0](LICENSE).
