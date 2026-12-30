# Building and publishing a version

This guide is for whoever maintains the project. It answers what a version of the APK Runtime contains, how it is put together and checked, and how to publish it without leaving anyone with half of it.

Status: `scripts/montar-versao` (build a version) puts everything together on the Mac, checks it and sends nothing. No version has been published, and the key that signs the versions doesn't exist yet: it is created [when the first one is made](../../adr/0045-uma-chave-sem-copia-assina-as-versoes.md).

**Building and publishing are two things.** Building can be done as often as needed. Only the project owner authorises publishing, one version at a time.

## What a version contains

| File | Who it is for |
|---|---|
| `instalar.sh` | People installing for the first time, [with the line in the Terminal](instalar-e-abrir.md#installing-with-one-line-in-the-terminal). It downloads this version's DMG and no other, and has its SHA-256 written inside |
| `APK-Runtime-<version>.dmg` | `instalar.sh` |
| `APK-Runtime-<version>-macos-aarch64-*.parte` | People who already have the APK Runtime and update it |
| `APK-Runtime-<version>-macos-aarch64.lista` | The same. It is the signed list of the parts, and it is what announces the version |
| `apk-runtime-fontes-*.tar.xz`, `cef-*.tar.xz`, `chromium-*.tar.xz` | People who want the source. The licences ask for it to be on the same page as the binary ([licences](licencas.md)) |
| `AVISOS.txt` | The licences and notices of everything the Runtime carries |
| `INDICE.txt` | The name, size and SHA-256 of each of the others |

## Building

1. Change the number in [`compilacao/pacote/versao`](../../../compilacao/pacote/versao) and take the change to `main`, through a pull request.
2. On that commit, with a clean tree, run `./verificar`. It compiles and tests the package that will be published.
3. Once per Mac, download the source of Chromium and CEF, about 1 GB, with `scripts/juntar_fontes.py --baixar-cef`.
4. Build:

```sh
scripts/montar-versao --anterior caminho/da/ultima.lista
```

The list is the one from the last published version: that is how the command knows the new number is higher. For the very first version, `--primeira` goes in its place.

macOS may ask for the password of the keychain that holds the signing key. Everything shows up at once in `saida/versoes/<version>/`, after being checked. If something fails, the folder doesn't appear.

**What the command refuses** ([`montar-versao`](../../../scripts/montar-versao), [`conferir_versao.py`](../../../scripts/conferir_versao.py)):

- A tree with uncommitted changes, or a package from another commit or changed after it was made.
- A number that isn't higher than the last version's, or a key the package itself wouldn't accept.
- A component whose licence is still undecided.
- A file that is missing, is extra or belongs to another version. The Runtime in the DMG, the one in the parts and the one in the package are compared file by file.
- Personal data of whoever built it: the account's name and folder, the computer's name, the e-mail and the account number. In the DMG it is searched for on the raw disk, including what was deleted. In the sources, inside the compressed file.

## Publishing

**Only with the project owner's authorisation for that version.** The steps use `gh`, GitHub's tool, in the folder of the version that was built. The number in the example is the first one's.

1. **Create a draft.** Only the repository's maintainers see it, and the tag is only born when it is published. The commit is the one on the first line of `INDICE.txt`.
2. **Upload the files, and the list last,** in the order of `INDICE.txt`.
3. **Check what arrived.** Download everything from the draft to another folder and compare it with `INDICE.txt`.
4. **Publish it,** as the latest and never as a pre-release.
5. **Run the line on a Mac that never had the project,** before announcing it.
6. **For the first version,** put in the README [the text that is already written](#the-readme-text-for-the-day).

```sh
# 1
gh release create v0.1.0 --draft --target COMMIT --title "APK Runtime 0.1.0" --notes-file notas.md
# 2
gh release upload v0.1.0 INDICE.txt AVISOS.txt instalar.sh *.dmg *.parte *.tar.xz
gh release upload v0.1.0 *.lista
# 3
gh release download v0.1.0 --dir outra-pasta
# 4
gh release edit v0.1.0 --draft=false --prerelease=false --latest
```

**Why a draft.** Once published, the version becomes the one that `releases/latest/download/instalar.sh` delivers. If the files were uploaded afterwards, the line would fail until the DMG arrived. With a draft, everything appears at once.

**Why the list goes last even so.** People who already have the APK Runtime find a version through its list. If an upload stops halfway and someone publishes the draft by mistake, without the list the version isn't announced.

**Why never as a pre-release.** To GitHub, the latest is the last one that is neither a pre-release nor a draft, by the date of the commit ([documentation](https://docs.github.com/en/rest/releases/releases#get-the-latest-release)). Marked as a pre-release, the line would keep installing the previous version. The Runtime's own search ignores pre-releases too ([`runtime.rs`](../../../crates/instalador/src/origem/runtime.rs)).

**Immutable releases are worth turning on** in the repository's settings. Once a version is published, not even someone who took over the account could swap a file or the tag. In exchange, a forgotten file takes a new version ([documentation](https://docs.github.com/en/code-security/supply-chain-security/understanding-your-software-supply-chain/immutable-releases)). It is the project owner's decision.

**If a version comes out with a defect,** publish another, with a higher number. An installed Runtime doesn't accept a lower one, and deleting the bad version doesn't take it away from those who have it.

## The README text for the day

Today the README says there is no version to download. On the day of the first one, this text goes before "Try it", and the "No binaries" warning comes out. The README in Portuguese gets the one from the [guide in Portuguese](../../guias/publicar-uma-versao.md#o-texto-do-readme-para-o-dia). Until then, the line in it doesn't work.

```markdown
## Install

On a Mac with Apple Silicon and macOS 14.4 or later, paste this in the Terminal:

    curl -fsSL https://github.com/waldirjunior/apk-runtime/releases/latest/download/instalar.sh | bash

The script downloads the APK Runtime from this page, checks it, puts it in the Applications folder
and opens its window. It asks for no password and doesn't use sudo. It is a 174 MB download and takes
511 MB on disk. The guide tells how to read the script first and how to remove everything later:
docs/en/guides/instalar-e-abrir.md.

The APK Runtime isn't notarised by Apple: the project doesn't pay for its developer account. That is
why the way in is the Terminal, and not a DMG downloaded by the browser, which macOS would refuse to
open.
```

## Still unanswered

- No version has gone through these steps. The `gh` commands come from its own help and from GitHub's documentation, and were never used here.
- Nobody has run the line on a clean Mac.

## Read more

- [Installing and opening](instalar-e-abrir.md): what happens to people who receive the version.
- [`crates/publicar`](../../../crates/publicar/src/main.rs): the program that signs.
- [`juntar_fontes.py`](../../../scripts/juntar_fontes.py): the sources that go along.
- [`teste_montar_versao.py`](../../../scripts/teste_montar_versao.py): a version built with a test key and installed, all the way to an open app.
