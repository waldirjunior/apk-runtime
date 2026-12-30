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

## The key, just once

The versions are signed with a key of the project's, [a single one, with no copy](../../adr/0045-uma-chave-sem-copia-assina-as-versoes.md). It is created before the first version is built, because its public part goes inside the package. **Only the project owner creates it, in the Mac account where the versions will be built.**

1. With the code already in `main` and `./verificar` green on it, create the key:

```sh
saida/cargo/target/release/publicar chave-nova
```

2. It stays in the account's keychain, and the screen shows only the public part, a line of 66 letters and digits. Run again, the command refuses. To see the line once more, replace `chave-nova` (new key) with `chave` (key).
3. Put the line at the end of [`compilacao/pacote/chaves-das-versoes`](../../../compilacao/pacote/chaves-das-versoes) and take the change to `main`, through a pull request.

**macOS only hands over the key without asking to the program that created it,** and recognises it by its content. The `publicar` (publish) that `./verificar` leaves is identical as long as the code doesn't change. One built by hand, with `cargo build`, is already another. When the code changes, macOS asks for the keychain's password at signing time, and someone has to be at the Mac to answer. That request hasn't been seen on screen yet.

## Building

1. Change the number in [`compilacao/pacote/versao`](../../../compilacao/pacote/versao) and take the change to `main`, through a pull request.
2. On that commit, with a clean tree, run `./verificar`. It compiles and tests the package that will be published.
3. Once per Mac, download the source of Chromium and CEF, about 1 GB, with `python3 scripts/juntar_fontes.py --baixar-cef`.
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
- A file that is missing, is extra or belongs to another version. The Runtime in the DMG, the one in the parts and the one in the package are compared file by file, along with the executable mark.
- An `instalar.sh` that isn't, letter by letter, the template filled in for that DMG.
- A DMG with something extra or missing, even a link or an empty folder, with an app whose signature doesn't match, or with a program, an icon or a background that aren't the ones `gerar-dmg` made.
- A list that wasn't signed by one of the package's keys.
- Personal data of whoever built it: the account's name, folder and number, the computer's name, with and without the network's domain, and git's name and e-mail, the clone's and the account's. In the DMG it is searched for on the raw disk, including what was deleted. In the parts and in the sources, in what is compressed, and inside each `.jar`, `.apk` and `.zip`.

**If it refuses a good version because of the account's name.** A name that is a common word, such as `maria`, `daniel` or `admin`, is in the package itself, and the command can't tell the difference. Build in another account on the Mac, with a name that isn't found anywhere. The signing key is kept in the account's keychain: choose the account before creating the key. The same goes for the computer's name, which you change in System Settings.

**What it doesn't see.** If one of those pieces of data is missing, if a `.zip` doesn't open, or if there is a `.gz`, `.xz` or `.bz2`, the command says at the end what it didn't search for. Chromium's `.pak` files aren't opened: a sixth of the resources in the largest one are in Brotli, which macOS's Python can't read. They come ready-made from CEF, and our build only copies them.

## Publishing

**Only with the project owner's authorisation for that version.** The steps run at the project's root and use [`scripts/gh-do-projeto`](../../../scripts/gh-do-projeto) (the project's gh). It calls `gh`, GitHub's tool, always with the project's account and repository. Plain `gh` uses whichever account is active on the Mac, and the version would come out in that account's name. The number in the example is the first one's.

1. **Check the notes and create a draft.** Write the notes in `saida/notas.md`. They are public, and the first command refuses personal data in them. Only the repository's maintainers see it, and the tag is only born when it is published. The commit is the one on the first line of `INDICE.txt`.
2. **Upload the files, and the list last, in a command of its own.** Within one command, `gh` uploads several at once, in no fixed order. If an upload stops halfway, repeat the command with `--clobber` at the end: it replaces what had already arrived.
3. **Check what arrived.** Download everything from the draft to another folder, one that doesn't exist yet, and compare it with the `INDICE.txt` of the one that was built. Every line has to say `OK`. The folder is in `saida/` too: a new file outside it is a change in the tree, and `montar-versao` would then refuse.
4. **Publish it,** as the latest and never as a pre-release.
5. **Run the line on a Mac that never had the project,** before announcing it.
6. **For the first version,** put in the README [the text that is already written](#the-readme-text-for-the-day).

```sh
pasta=saida/versoes/0.1.0
# 1
python3 scripts/conferir_envio.py --texto saida/notas.md && scripts/gh-do-projeto release create v0.1.0 --draft --target COMMIT --title "APK Runtime 0.1.0" --notes-file saida/notas.md
# 2
scripts/gh-do-projeto release upload v0.1.0 "$pasta"/INDICE.txt "$pasta"/AVISOS.txt "$pasta"/instalar.sh "$pasta"/*.dmg "$pasta"/*.parte "$pasta"/*.tar.xz
scripts/gh-do-projeto release upload v0.1.0 "$pasta"/*.lista
# 3
scripts/gh-do-projeto release download v0.1.0 --dir saida/conferencia
awk 'NR > 2 { print $3 "  " $1 }' "$pasta/INDICE.txt" | (cd saida/conferencia && shasum -a 256 --check)
```

**Only go on to 4 if every line says `OK`.** If one says `FAILED`, don't publish: upload that file again, with `--clobber`, and repeat step 3 in another folder. Step 4 is separate because, pasted along with the others, it would publish even with a damaged file.

```sh
# 4
scripts/gh-do-projeto release edit v0.1.0 --draft=false --prerelease=false --latest
```

**Why a draft.** Once published, the version becomes the one that `releases/latest/download/instalar.sh` delivers. If the files were uploaded afterwards, the line would fail until the DMG arrived. With a draft, everything appears at once.

**Why the list goes last even so.** People who already have the APK Runtime find a version through its list. If an upload stops halfway and someone publishes the draft by mistake, without the list the version isn't announced.

**The number doesn't go back.** Each computer keeps the highest number it ever installed and downloads nothing below it. If a version comes out with a number that is too high, like 0.30.0 instead of 0.3.0, deleting it from GitHub doesn't undo that for people who already installed it: the next ones have to go past it. Check the number before uploading the list, which is what announces the version.

**Why never as a pre-release.** To GitHub, the latest is the last one that is neither a pre-release nor a draft, by the date of the commit ([documentation](https://docs.github.com/en/rest/releases/releases#get-the-latest-release)). Marked as a pre-release, the line would keep installing the previous version. The Runtime's own search ignores pre-releases too ([`runtime.rs`](../../../crates/instalador/src/origem/runtime.rs)).

**Immutable releases** are a setting of the repository, and the project owner decides whether to turn it on ([documentation](https://docs.github.com/en/code-security/supply-chain-security/understanding-your-software-supply-chain/immutable-releases)).

- **What they give:** once a version is published, nobody swaps one of its files or its tag.
- **What they don't give:** someone who took over the account could still publish another version, or change which one is the latest. The line follows the latest, so they don't protect it.
- **What they cost:** a forgotten file takes a new version.

**If a version comes out with a defect,** the line keeps installing it for as long as it is the latest. There are two steps:

1. **Stop the delivery.** Mark the bad one as a pre-release, and the previous one as the latest. The line goes back to installing the previous one, and the Runtime's search stops offering the bad one.
2. **Publish another, with a higher number.** That is the only way out for those who installed the bad one: the Runtime doesn't accept a lower number, not even by running the line again.

```sh
scripts/gh-do-projeto release edit v0.2.0 --prerelease
scripts/gh-do-projeto release edit v0.1.0 --latest
```

The first version has no previous one. Marked as a pre-release, the line fails with an error from `curl` and installs nothing, until the next one comes out.

## The README text for the day

Today the README says there is no version to download. On the day of the first one, this text goes before "Try it", and the "No binaries" warning comes out. The README in Portuguese gets the one from the [guide in Portuguese](../../guias/publicar-uma-versao.md#o-texto-do-readme-para-o-dia). Until then, the line in it doesn't work.

```markdown
## Install

On a Mac with Apple Silicon and macOS 14.4 or later, paste this in the Terminal:

    curl --proto '=https' -fsSL https://github.com/waldirjunior/apk-runtime/releases/latest/download/instalar.sh | bash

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
