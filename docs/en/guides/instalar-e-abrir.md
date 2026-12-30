# Installing, updating and opening as a Mac app

This guide explains how an APK file becomes an app with a name and an icon on macOS, how it is updated without losing its data, how it opens and closes, and what is missing before it can be distributed.

Status: in `main`, the `apk-runtime` command and a window install, update, roll back and remove an APK; the Installer creates a macOS app for each one and keeps the Runtime in a folder of its own; `scripts/gerar-dmg` makes the file to download and the script that installs it, which have not been published yet; nothing is signed with an Apple certificate or notarised.

## The problem

An **APK** is an Android app's file. On a device, the system checks who signed it, stores the app and its data separately, shows the icon and controls the life of the process. In the Runtime there is no Android system. There is a Mac, and the user expects an ordinary app from it: with an icon in the Dock, that opens with a click and closes with Cmd+Q.

The project splits this into three parts:

- The **Runtime**: the engine installed once on the machine, with ART (the machine that executes the app's code), the Android framework and the page engine.
- The **Installation**: the copy of one APK and its data, one folder per app.
- The **Launcher**: a small macOS `.app`, one per APK, which the user sees as the app itself.

What creates and removes Installations is the **Installer** ([`crates/instalador`](../../../crates/instalador/src/lib.rs)), through the `apk-runtime` command or its [window](#the-installers-window).

```mermaid
flowchart LR
    l["Launcher (the app's .app)"] -->|"abertura.plist"| atual["'atual' link"]
    atual --> v["Folder of one Runtime version"]
    l -->|"abertura.plist"| i["Installation: APK, libraries and data"]
    l --> k["Master key in the Keychain"]
```

## What is in an Installation

The folder is named after the package (the app's identifier, such as `dev.orca.app`). Inside it ([architecture](../../arquitetura.md#instalação)):

| Item | What it is |
|---|---|
| `base.apk` and `anterior.apk` | The APK in use and the previous version's |
| `lib/` | The native libraries extracted from the APK |
| `dados/` and `dados-de-aparelho/` | What the app sees as its data folders |
| `cofre/` | Names, rules and salt of the app's keys, with no secrets |
| `instalacao.json` | Package, uid, name, version, who signed it and where the Launcher is |
| `origem.json` | Where the new version comes from, if the user linked the app to an address |
| `em-uso` | A file the app process locks while it runs |
| `fechando` | A file it also locks, once it starts closing |

The Installation is put together in a temporary folder next to it and appears whole, through a rename. Removal goes the other way: it takes the name away before deleting. One command at a time works on the root of the Installations, thanks to a lock on the folder itself. That lock also guarantees a different **uid** (the user number Android gives each app) per app.

The app owns its data folders, and can leave things there that not even the Mac's owner can delete without changing permissions first. Removal takes those protections away ([`pastas.rs`](../../../crates/host/src/pastas.rs)). If something still stays, the other apps don't wait for it: whoever asked for the removal is told where it is, and the next command tries again.

## The APK's signature is checked in Rust

Every APK is signed by whoever made it. Android doesn't require an authority: it requires the new version to have the same key as the installed one. The Runtime needs the same rule, or any file with the same package name would inherit the app's data and passwords.

The Installer checks the signature against the contents, in Rust, with no system API ([`assinatura.rs`](../../../crates/instalador/src/assinatura.rs), [ADR 0028](../../adr/0028-assinatura-do-apk-e-troca-atomica-na-atualizacao.md)). Android has four **signature schemes** that matter here. The newest one present that suits the Runtime's API level is used: 3.1, 3 and then 2.

- Scheme 1, the one for JAR files, is refused when it comes alone. It doesn't protect the whole file.
- An APK from which the scheme 3 signature has been stripped is refused, thanks to a marker that scheme 2 keeps.
- The algorithms supported are the ones `apksigner` (Android's signing tool) writes: RSA PKCS#1 with SHA-256 or SHA-512, and ECDSA P-256 with SHA-256.
- The signer is the SHA-256 of the certificate, kept in `instalacao.json`.

The copy that goes into the Installation comes from the very bytes that were checked, not from a second read of the file.

The APK is a stranger's before and after that check. A small file can claim billions of items, or point thousands of times at the same stretch. So every reader has a ceiling on memory and work, taken from the size of the file ([`recursos.rs`](../../../crates/instalador/src/recursos.rs), [`zip.rs`](../../../crates/instalador/src/zip.rs), [`bibliotecas.rs`](../../../crates/instalador/src/bibliotecas.rs)). The text it brings, such as the app's name, is shown clean and short, and in quotes inside the Installer's own sentences ([`de_fora.rs`](../../../crates/instalacao/src/de_fora.rs)).

## An APK that wouldn't open is refused

Android refuses to install an app that wouldn't work on the device. The Installer does the same, from the manifest and without starting the VM ([`apk.rs`](../../../crates/instalador/src/apk.rs)):

- **Part of a split app.** Many apps are published in pieces: a main APK and others with the libraries, the images and the languages. A piece on its own is not the app. The files that bundle the pieces (`.apks`, `.xapk`, `.apkm`) are refused too.
- **Native libraries only for another architecture.**
- **An Android newer than 16**, going by the minimum version the app asks for. The version it was tested against doesn't get in the way.
- **A device library the app says is required.** The Runtime has none. The ones Android 16 itself ignores, such as the old Google maps one, don't count.

The message says what to look for instead. `voltar` skips this check: the APK it puts back was already installed.

## Updating: one rename makes it take effect

A **manual update** replaces the APK with a newer one the user supplies. The rules are Android's: same package, same key, same or higher version. With the app open, it is refused.

The problem is the middle. Replacing the APK, the libraries and the record takes several operations, and the process can stop between them.

```mermaid
flowchart TD
    a["Writes everything to '.troca-incompleta', through to disk"] --> b["Renames it to 'troca'"]
    b --> c["Moves each item into place"]
    c --> d["Deletes 'troca'"]
```

The rename in the second step is the instant the new version takes effect. Stopping before it leaves the old one intact. Stopping after it is no problem: the next command, or the next launch of the app, finishes the job ([`troca.rs`](../../../crates/instalador/src/troca.rs), [`uso.rs`](../../../crates/instalacao/src/uso.rs)). `dados/` is not opened, moved or copied. `lib/` is part of every swap, even when empty, so that an old APK's libraries aren't left behind.

Swapping the whole Installation folder was turned down, because it would move the app's data ([alternatives](../../adr/0028-assinatura-do-apk-e-troca-atomica-na-atualizacao.md#considered-options)).

`voltar` ("go back") puts `anterior.apk` in use, after checking it again, and keeps the one that came out. Going back once more undoes it. It is the only way to install an older version. Installing the same version again leaves `anterior.apk` alone.

The Launcher is rebuilt after the APK has already been swapped. If that fails, the command says both things: what took effect and what is left to redo.

The Installer runs outside the sandbox (the macOS rule that limits what the app can reach), and the app writes to part of the Installation. So the Installer refuses symbolic links inside it: a link left by the app could divert the write to somewhere else.

## The new version can come from GitHub, when asked

People who publish an app on GitHub put out versions that the user would have to find, download and hand to the command. `apk-runtime origem ligar` takes the address of one version and stores where the next ones come from ([`origem.rs`](../../../crates/instalador/src/origem.rs), [ADR 0049](../../adr/0049-instalador-para-baixar-com-janela-e-origem-de-versoes.md)).

**The signature decides, and never the address.** The downloaded APK goes through the same examination and the same update as a chosen file: same package, same key, equal or higher version. That is why the first installation, which fixes the key, is always from a file.

Whoever takes over the repository doesn't have the key, but does have the APKs the author already published, and can give one of them any number. So the tag's number doesn't count on its own: the downloaded APK has to say it is that version, and that version has to be newer than the installed one. What doesn't pass is refused with the reason and isn't offered again, unless the file changes. A made-up number therefore can't hide the next version. A later search says that this version exists and why it won't do, not that there is none: that is how the user learns that the author changed keys. An app that numbers itself one way in the APK and another in the tags can't use this, and the message says so.

What the address says, and why the search isn't for the repository's "latest release":

- **The repository can hold several products.** The address gives the start of the tag, such as `android-v`, and only tags with it are searched. The repository's address alone is refused, because it doesn't say which app it is.
- **The order is that of the number**, not of the text: `0.0.100` comes after `0.0.75`.
- **A version marked as a pre-release counts.** Some apps only publish that way.
- **The file name is remembered without the number.** With more than one APK, the one with the same name wins, then the only one for this processor. If there is still doubt, the command asks for the name.

Nothing happens without a request: `procurar` (search) doesn't download, and only `atualizar` (update) does. [The window](#the-installers-window) works the same way, but while it is open it also searches by itself, at most once a day per app. A version the user went back from doesn't get that sign: only a search they ask for offers it, and a higher one is announced again. The request carries no account, cookie, language or system version, which macOS would add by itself.

Everything that comes from the network is from a stranger. The response has a maximum size, and a redirect is only followed to GitHub addresses. The download goes to a file that is born without a name on disk, and disappears even if the process is killed. The size and the SHA-256 that GitHub publishes are checked, to say "the download came out wrong" instead of "invalid signature".

The network is the system's, with one file per system in `host` ([`transferencia.rs`](../../../crates/host/src/transferencia.rs)). Today it only exists on macOS. The rest of the logic is the same everywhere.

## The Launcher: why one small program per app

In the Dock and the Finder, macOS shows the bundle of the executable whose process opened the window. The Keychain (macOS's password store) separates items by that program's code identity. Hence the choice ([ADR 0027](../../adr/0027-lancador-fino-por-app-com-o-processo-no-runtime.md)):

| Approach | Result |
|---|---|
| An `.app` with a script that calls the Runtime | Turned down. The process would be the Runtime's, with its name and icon in the Dock, and a single Keychain owner for all the apps |
| The whole Runtime inside each `.app` | Turned down. It was 197 MB per app at the time, and updating the Runtime would mean rebuilding them all |
| A small executable that loads the Runtime inside its own process | Chosen |

The Launcher's program is a few lines of C and links only CoreFoundation ([`lancador.c`](../../../glue/processo/lancador.c)). It reads from the bundle's resources where the Runtime and the Installation are, loads `libhost` (the host layer, the part that talks to macOS) and calls one function. That function's signature is stable, so that an old Launcher can open a new Runtime. The process the user opened becomes the app's process.

The launch, by now inside `libhost`, locks the Installation, finishes an interrupted swap, reads the certificates and the master key, sets up Android's environment, applies the sandbox and only then loads the rest ([`lancamento.rs`](../../../crates/host/src/lancamento.rs)). The order matters: whatever the app mustn't reach is read before the sandbox. The sandbox and the vault are in [isolation and secrets](isolamento-e-segredos.md), and the certificates in [network and certificates](rede-e-certificados.md).

`apk-runtime executar` goes through the same path. There is no way to open an installed app without the sandbox.

### The identity can't change

Without an Apple certificate, the signature is **ad hoc**: local, with no developer name. The identity of a program like that is the digest of what was signed. If the digest changes, the Keychain stops handing over the key the app stored.

So the Installer signs only the executable and an `Info.plist` with what never changes for that app, and puts the rest in the resources **afterwards** ([`lancador.rs`](../../../crates/instalador/src/lancador.rs)):

| Signed | Outside the signature |
|---|---|
| Executable and `Info.plist`, with the identifier `apkruntime.app.<package>` | Name, icon, path to the Runtime and to the Installation |

Updating the app changes the name and icon, and doesn't change the identity. The price: `codesign --verify` complains about the extra resources, and tampering with them isn't detected.

The executable is a copy of the same program for every app, and the copy carried the same internal UUID. macOS uses it to remember the local network permission. The Installer writes a UUID derived from the identifier before signing ([ADR 0044](../../adr/0044-rede-local-e-o-uuid-de-cada-lancador.md)).

The generator also removes from the Launcher the **quarantine** mark, which macOS puts on downloaded files and which would make the system refuse an app that isn't notarised (notarisation being the check Apple performs before distribution).

### Icon and name

The icon is drawn by the Android framework itself, inside the Runtime, without loading any of the app's code ([`IconeDoApp.kt`](../../../services/src/main/kotlin/apkruntime/servicos/IconeDoApp.kt)). It therefore works for bitmaps, vectors and adaptive icons, which are two-layer icons with a mask. Writing decoders of our own would repeat, less faithfully, what the framework already does.

The drawing belongs to whoever made the APK, and may never finish. It is done before anything changes, in a temporary folder and without holding up other commands, with a limit of 30 s and 1 GB of memory ([`icones.rs`](../../../crates/instalador/src/icones.rs)). The user can give up halfway. Without the icon, the Launcher keeps the one it had.

The Launcher's contents are swapped in two renames. Stopping between them leaves an empty app, which macOS doesn't show, and the next command finishes the swap ([`lancador.rs`](../../../crates/instalador/src/lancador.rs)).

The name is the APK's label. If a Mac app already uses it, the Launcher is called "Name (Android)", so that the user can tell apart, for example, the desktop app and the phone app of the same product. The comparison looks at the user's and the system's application folders, by file name and by displayed name, ignoring case, accents and invisible characters. A Launcher the user has renamed or moved stays as they left it.

## The Runtime has a place of its own, with one folder per version

At first, the Launcher opened the Runtime in the build folder. A new build, or a deleted project folder, broke the installed apps. Today `apk-runtime runtime instalar` copies the Runtime into the user's `Application Support`, in one folder per version ([ADR 0047](../../adr/0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md), [`runtimes.rs`](../../../crates/instalador/src/runtimes.rs)).

- The copy comes out without the quarantine mark, which it would inherit from a package downloaded from the internet. With the mark, macOS may refuse each of the Runtime's libraries.
- The version's name is the package's commit plus a digest of the contents. The digest tells apart two builds of the same commit, and shows whether the folder was tampered with after installation.
- A link called `atual` ("current") says which version is in force. The Launchers point to the link. Renaming a new link over the old one switches them all at once.
- Before the version comes into force, the command makes macOS check its code, without running any of it. macOS checks each file the first time it is loaded, and without this it was the user who waited: the first opening of Orca Mobile drops from 17.5 s to 1.1 s ([measurements](../../medicoes/degrau-6.md#2026-12-24-a-primeira-abertura-depois-de-instalar-um-runtime)).
- An open app resolves the link to the real path and holds a lock on the version's folder. A version is only deleted if nobody is holding it and it is neither the current nor the previous one.
- `runtime voltar` puts the kept version back in force.
- The window holds the version it was loaded from in the same way, until it closes. To rebuild that version in place, it lets go only for the moment of the swap.

Swapping the contents of a single folder was turned down: an open app finds its classes and libraries by path, and would start mixing two versions.

A new Runtime can bring a different Launcher program. Rebuilding the Launcher would change the identity. So an app that already has keys in the vault keeps the executable and signature it has, even when the rest of the Launcher is rebuilt.

## One process per app, closed through the lifecycle

Each open app locks the Installation's `em-uso` file, and the lock lasts as long as the process lives. While the app is open, it can't be opened again, updated or removed ([`teste_instalador.py`](../../../scripts/teste_instalador.py)).

On Android, the app is told before it ends and saves what it needs to. The **lifecycle** of an `Activity` (one screen of the app) goes through `onPause`, `onStop` and `onDestroy`. In the Runtime, closing the window, Cmd+Q, ending the macOS session, `SIGTERM` and Ctrl+C in the terminal all become the same request ([`fechamento.rs`](../../../crates/host/src/hospedeiro/fechamento.rs)). If the app doesn't finish within 3 s, the Runtime ends the process and says why: the UI thread never read the request, or the lifecycle didn't complete. The test checks that what the app writes in `onStop` is on disk ([`teste_fechamento.py`](../../../scripts/teste_fechamento.py)).

The window disappears on the request. If the app has a page open, the process carries on without a window until the page's engine has written everything, up to 3.3 s from the request ([ADR 0046](../../adr/0046-motor-das-paginas-desliga-depois-de-a-janela-sumir.md)).

**Opening it again in that interval works.** The old process holds the Installation until it exits, and locks the `fechando` file. Whoever wants the Installation sees that the app is closing, not open, and waits for it. This also holds for updating and removing ([`uso.rs`](../../../crates/instalacao/src/uso.rs)). From the Finder or the Dock, macOS hands the request to the old process instead of creating another. It passes the request on to `acompanhante`, which opens the app again ([`acompanhante.rs`](../../../crates/host/src/acompanhante.rs)).

## If the Runtime disappears

**On opening**, the Launcher says that the Runtime isn't there, or what is missing from it. Opened from the Finder or the Dock, it shows an alert, because there is no error output there for the user to see.

**With the app open**, it can't carry on: the next class or library won't be found. The first attempt was for the app to say so in its own window. It crashed a few milliseconds after the folder vanished, before the message appeared. Today a small Runtime process, `acompanhante`, watches the version's folder, asks the app to close with `SIGTERM` and tells the user the reason and that the data is still there ([`acompanhante.rs`](../../../crates/host/src/acompanhante.rs), [`teste_runtime.py`](../../../scripts/teste_runtime.py)). The app can still crash before responding and lose what it hadn't saved.

## The Installer's window

It does what the command does, for people who don't use the terminal ([ADR 0049](../../adr/0049-instalador-para-baixar-com-janela-e-origem-de-versoes.md)). The window has three parts:

- **What it shows and what each button does** is plain data that knows no operating system ([`painel.rs`](../../../crates/instalador/src/painel.rs)). Reading an APK, installing and drawing the icon run on another thread. Cancelling and closing the window take effect at once, as long as the work hasn't started changing the app.
- **The drawing** belongs to each system, in the host layer ([`host/src/painel.rs`](../../../crates/host/src/painel.rs)). On macOS it uses AppKit's controls. On Linux and Windows, opening the window fails with the name of what is missing.
- **The program** of `APK Runtime.app` is a few lines of C ([`janela.c`](../../../glue/processo/janela.c)). Like the Launcher, it loads a library from the Runtime in use, `libjanela`. Updating the Runtime updates the window. With no Runtime fit for use, or when the library's signature doesn't check out, it takes the one [inside the app](#the-file-to-download). The check takes 3 to 16 ms. Without it, macOS would kill the process on reading the first changed page, saying nothing.

New versions go through it too ([`versoes.rs`](../../../crates/instalador/src/painel/versoes.rs)). What it finds by itself becomes a button on the app's row, or a strip above the list when it is the APK Runtime itself. Nothing is downloaded without the click, and the app only changes after the user sees the APK that arrived and confirms. A new version never opens a window by itself: some apps put out twelve in twenty days.

The test uses the window without it ever appearing ([`teste_painel.py`](../../../scripts/teste_painel.py) and [`teste_painel_versoes.py`](../../../scripts/teste_painel_versoes.py)). Clicks are events created inside its own process, its text is read from what it tells accessibility, and the picture is the window drawing itself in memory.

## Installing with one line in the Terminal

> **No version has been published yet, and the line below doesn't work today.** It starts working with the [first version](publicar-uma-versao.md).

People who never had the project need a way to the open window that doesn't go through compiling. On a Mac with Apple Silicon and macOS 14.4 or later, it is pasting this in the Terminal:

```sh
curl --proto '=https' -fsSL https://github.com/waldirjunior/apk-runtime/releases/latest/download/instalar.sh | bash
```

**Why not a DMG downloaded by the browser.** What a browser downloads gets a quarantine mark from macOS. With it, an app that Apple hasn't notarised doesn't open with a click. The APK Runtime isn't notarised, because the project doesn't pay for Apple's developer account. What `curl` downloads doesn't get the mark ([measured](../../pesquisa/instalador-para-baixar.md#sem-conta-da-apple)).

**What the script does** ([`instalar.sh`](../../../compilacao/dmg/instalar.sh)):

1. Sees whether the Mac will do, whether there is space and whether the APK Runtime is closed.
2. Downloads its own version's DMG, and no other, and checks the SHA-256 it carries written inside.
3. Checks the app's signature, copies it and only then puts it in place of the previous one, if there was one.
4. Deletes what it downloaded and opens the window. With `| bash -s -- --no-open`, it doesn't open it.

The app goes to `/Applications` or, when you can't write there, to the Applications folder inside your home folder. If there is already an APK Runtime there that you can't replace, it says that both stay. The apps already installed and their data aren't touched.

**If something fails, or with Ctrl+C halfway, nothing changes and nothing is left on disk.** There are two exceptions, and for both of them you just run the line again:

- The Mac shut down, or the script was killed. What it downloaded stays on disk, and the previous APK Runtime may be out of its place. The next run deletes the first and puts the second back.
- The Mac didn't let the new app in, nor the previous one back. The script says the exact path where the previous one is, and doesn't delete it.

One installation runs at a time on a Mac: the second one says there is another and stops.

**What it never does:** ask for a password, use `sudo`, change a Mac setting or remove the quarantine mark. If something on the Mac puts the mark on what it downloaded, or if a company's rule forbids the app, it says so and stops.

### Whom you trust

**For the first installation, everything that can change what the line brings:**

- Any account, token or automation that can write to the project's repository. Whoever took over one of them could swap the script and the DMG together, or publish another version.
- GitHub, which stores and delivers the files.
- The Mac on which the version is built.
- HTTPS, which is worth what your Mac's certificates are worth. In a company that inspects its network, the company is in the middle. The `--proto '=https'` in the line refuses a redirect to an address without HTTPS.

The SHA-256 inside the script doesn't protect against that: it catches a damaged download or a DMG from another version. The app's signature doesn't say who made it either, because there is no certificate behind it.

**Once installed, the project's key.** Updates through the window only go in [with its signature](#the-runtime-updates-itself-and-only-accepts-what-the-project-signed), and the key isn't kept on GitHub. Running the line again is another first installation, and depends once more on everything in the list above.

**To read the script before running it:**

```sh
curl --proto '=https' -fsSL https://github.com/waldirjunior/apk-runtime/releases/latest/download/instalar.sh -o instalar.sh
less instalar.sh
bash instalar.sh
```

### Removing everything

1. In the APK Runtime's window, for each app, **Mais ações** (More actions) and **Remover** (Remove). The app, its data, its icon and its key in the Keychain all go.
2. Close the window and put `APK Runtime.app` in the Trash, from `/Applications` or from the Applications folder inside your home folder.
3. In the Finder, under **Go** and **Go to Folder**, open `~/Library/Application Support` and put the `APK Runtime` folder in the Trash. That is the Runtime.
4. The file `~/Library/Preferences/apkruntime.instalador.plist` keeps the window's size. It can go too.

The first step comes first because it is the only one that removes the Keychain items. The script left nothing anywhere else.

## The file to download

People who download a Mac app expect a DMG: open it, drag to Applications, use it. [`scripts/gerar-dmg`](../../../scripts/gerar-dmg) makes that file, and it is what the [Terminal line](#installing-with-one-line-in-the-terminal) downloads. `APK Runtime.app` carries a whole Runtime inside.

The problem is the first launch. The window is a library of the installed Runtime, and there isn't one yet. So the program looks for the library first in the Runtime in use, then in the one inside the app. Opened from the latter, the window installs it, showing the progress, and carries on.

```mermaid
flowchart TD
    a["Open APK Runtime.app"] --> b{"Can the Runtime in use open the window?"}
    b -->|yes| c["Window from the one in use"]
    b -->|no| d["Window from the one in the app"]
    c --> e{"Is a piece missing, or is it older than the app's?"}
    d --> f["Install the app's"]
    e -->|yes| f
    e -->|no| g["List of apps"]
    f --> g
```

**Which one is newer** is said by the package's `versao` file, with three numbers. The folder's name, a commit and a digest, has no order. Someone who used `voltar` (go back) doesn't get the version they left again just by opening the app.

**The Launcher is frozen.** Its program's digest is in [`lancador.sha256`](../../../compilacao/pacote/lancador.sha256), and a build that gives another one doesn't become a DMG. That is what keeps an app's [identity](#the-identity-cant-change) when another version of the Runtime rebuilds it.

**The DMG's window** is written by us, not by the Finder: asking the Finder would open a window and a permission prompt. The place of the icons and the background live in a `.DS_Store`, in a format that is known but not documented by Apple ([`pasta_do_dmg.py`](../../../scripts/pasta_do_dmg.py)).

Reinstalling the same version, when its folder was touched, doesn't leave the apps without a Runtime either: the new copy is made ready alongside, and the two swap names in a single operation ([`pastas.rs`](../../../crates/host/src/pastas.rs)).

## The Runtime updates itself, and only accepts what the project signed

People who downloaded the APK Runtime once shouldn't have to download the DMG again. `apk-runtime runtime atualizar` (update) fetches the new version from the project's repository, over the same network and under the same rules [as an app's source](#the-new-version-can-come-from-github-when-asked). In [the window](#the-installers-window), it takes one click.

The risk is greater than with an app: a tampered Runtime reaches all of them. So GitHub only says where the file is. Two things it doesn't control make the decision ([`runtime.rs`](../../../crates/instalador/src/origem/runtime.rs)):

- **The signature.** Each version brings a list of its files, with each one's SHA-256, signed with one of the project's keys. The Runtime carries the public keys, and the ones that count are those that came with the newest version ever installed on the computer: neither `voltar` (go back) nor a damaged file brings back a removed key. Nothing in the list is read before the signature checks out, and nothing in the download is opened before its digest matches the list.
- **The number.** It has to be higher than the highest one ever installed on the computer. That highest version itself is only downloaded again if the computer has no intact copy of it. An old version stays correctly signed forever, and without this rule someone could bring back one with a known flaw.

**What decides this is written down, not guessed from the folders.** A small file next to the Runtimes, `estado` (state), keeps the highest number ever installed, the keys that came with it and, if the user went back, from which version, and which one they had chosen, if a repair replaced it ([`estado.rs`](../../../crates/instalador/src/runtimes/estado.rs)). It takes effect in the same swap that puts a version in force. If it can't be written, the message says that the version went in and what to do, and no other swap happens until then. If it is missing or damaged, what the intact Runtimes say counts, and the file is made again.

**A version only counts if it is as it was installed.** Its folder's name comes from the content, and working it out again shows whether some file changed, went missing or was emptied. Each file's executable mark is checked too, against what it was when the version came in. The same version can then be downloaded again, and a damaged one is never kept for `voltar`. This reads the whole Runtime, 0.3 to 0.7 s for a 488 MB package, so it only happens when the user searches, updates, or picks **Conferir e consertar o APK Runtime** (check and repair) in the menu. Opening the window or an app only checks that no essential file is missing.

**The repair first restores the version in use.** This also holds for someone who went back from a newer one: only in a repair, the same version is accepted below the highest number, because it is the one the user already runs. The Runtime that came inside the app is used right away if it is the same version, with the same content, or a newer one. With the same number and different content, one of the two is damaged, and there is no way to know which: the right one comes from GitHub, or nothing changes and the message says to connect to the internet or download the APK Runtime again.

If the same version isn't on GitHub, the one the user had chosen goes in, if another repair replaced it, or a newer one. For someone who went back, it may be the one they left, which was kept, and the window says so. The app's own, when older, only goes in if GitHub answered nothing, or if nothing there will do, and the window says why. A connection that drops after the first answer, any other passing error, the request limit or a full disk change nothing, and the message says what to do. There is one exception: if the list of the version in use gives an error and there is a newer one that will do, the newer one goes in for someone who didn't go back. With an app open, it asks for the apps to be closed before downloading.

**The version the user chose when going back isn't lost in a repair.** If another one takes its place, that is written down, and the message says how to return. Opening the app from its DMG installs it, if it is newer than the one in use. If it is older, or if it is on GitHub, the program's menu has **Voltar à** (go back to) with its number, and nothing changes without the click: an old DMG opened by chance doesn't take anyone down a version. The same button appears above the list if there is no new version. If there is one, it is what appears there, because it may bring a security fix. Only that version returns this way, and only until the user chooses another or installs a version, even the one already in use.

**The check only sees what changed after installing.** A Runtime copied from an app that already arrived damaged is taken as intact. Installing with the Terminal line checks the signature of the whole app before and after copying. People who drag the app from the DMG can check with `codesign --verify --deep --strict "/Applications/APK Runtime.app"`: if nothing is written on the screen, it is intact.

**Someone who went back from a version has it on disk.** A search they ask for compares with the one in use, and offers it; once accepted, it returns without downloading anything. The search the window does by itself doesn't announce it: the user left that version on purpose.

The Runtime comes in four parts, grouped by what changes together. Chromium alone is more than half and almost never changes. Only a part with some file that differs from those on disk is downloaded; the others are copied from there, and checked the same way. A version that changes only our code costs 13.3 MB, not 224.

Changing a key means publishing a version that carries the new one. People who skipped that version don't recognise the latest, signed with the new key. So the search goes down from the newest until it finds one signed by a key it has here, and announces only that one. From there, a second request reaches the latest. It checks at most 20 versions, counting only published ones that aren't pre-releases. GitHub's API, which takes few requests per hour without an account, answers with up to a hundred versions in a single request. From each one, the search reads only the signed list, about 20 KB, also when the window searches by itself; the Runtime's files wait for the click. An error in one version's list moves on to the next, and it is what gets reported if none will do, along with the refused version, if there is one, and with downloading again as the way forward if trying again doesn't help. With no error and none that will do, the window says which version came out, and that the way forward is to download the APK Runtime again.

`voltar` (go back) doesn't use the network: it only goes to the version kept on disk, which is the one in use before the last swap or, if that one was damaged, the one already kept. This happens after checking file by file that it is intact. The project has [a single key, with no copy](../../adr/0045-uma-chave-sem-copia-assina-as-versoes.md). If it is lost, people who already installed can no longer update from the window, and download the APK Runtime again, once. If it leaks, removing it takes two versions. It is only created when the first version comes out: until then the Runtime carries no key, and the search stays off.

## Removing

`remover` deletes the app's Keychain items, the Launcher and the Installation, in that order. Before anything else, it checks that macOS lets the Launcher leave its place: the Finder's Locked box prevents it, and then nothing changes and the message says what to untick. The Keychain can refuse too, so it comes first: an app that wasn't removed still has its Launcher. If it stops halfway, the Installation is still there to be removed again. The Runtime stays.

## What is missing for distribution

The project won't open an Apple developer account, because of the cost. So nothing is signed with an Apple certificate or notarised ([Step 6](../../roadmap/degrau-6-primeira-entrega.md#metas)).

There will be a public download for Mac all the same, free of charge, decided on 2026-12-29: one line that the user copies from the GitHub page and pastes into the Terminal. What `curl` downloads doesn't get the quarantine mark, which is what makes macOS refuse an app that isn't notarised. The script is ready ([what it does](#installing-with-one-line-in-the-terminal)), and nothing has been published.

What the account would change, for anyone who wants to distribute with their own:

1. **Developer ID**, the certificate Apple gives to developers, and **notarisation** of the Runtime. The Launcher created on the user's machine would still be ad hoc, because the key isn't there. A notarised Launcher would have to be built beforehand, per app, by whoever distributes it.
2. **Closing off the loading of `libhost`.** Today another program running as the user, outside the sandbox, can replace the Runtime's files or point a Launcher at another folder, and get to the app's passwords. With Developer ID, the Launcher would check who signed `libhost` before loading it ([ADR 0030](../../adr/0030-cofre-de-chaves-com-chave-mestra-no-keychain.md#o-que-protege-e-o-que-não)).

What any distribution has to take care of:

1. **Launcher stability.** Recompiling the program with other tools changes the ad hoc identity. A distribution has to ship the same binary every time, or a migration for the keys.
2. **The page engine's licence**, which requires that the user be able to replace the library ([licences](licencas.md)).

## Pitfalls

| Symptom | Cause | Fix |
|---|---|---|
| `apk-runtime` would start loading AppKit just to list the apps | `host` exports C functions, and the linker takes them, with what they ask of the system, to whoever uses it | The network is outside the `app` feature of `host`, and the command is compiled on its own ([`teste_origem.py`](../../../scripts/teste_origem.py)) |
| A new build broke the installed apps | The Launcher opened the Runtime in the build folder | A folder per version, and a link ([ADR 0047](../../adr/0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md)) |
| The user's Keychain wouldn't have been found | `HOME` had already been swapped for Android's at lookup time | Read the key before swapping the environment ([report](../../../evidencias/degrau-6/relatorio-produto.md#o-que-deu-errado), [`teste_lancador.py`](../../../scripts/teste_lancador.py)) |
| `instalar` stuck drawing the icon | The VM never exited when `SIGQUIT` arrived ignored, as in a program started with `&` in a script | [Patch 0055](../../../patches/art/0055-sinal-ignorado-no-fim-da-vm.patch) |
| The deleted-Runtime message didn't appear | The app crashed before drawing it | A message from another process ([`acompanhante.rs`](../../../crates/host/src/acompanhante.rs)) |
| VoiceOver would read just "Abrir" (Open) on every row, without the app's name | In AppKit a button's cell speaks for it, and the label had been set on the view | Set the label on the cell ([`pecas.rs`](../../../crates/host/src/painel/macos/pecas.rs)) |
| Quit from the Dock never reached the application's `terminate:` | AppKit serves the macOS quit event by another path | Handle the event ([`macos.rs`](../../../crates/host/src/hospedeiro/macos.rs)) |
| ⌘⌫ worked in the menu but not on the button | AppKit only recognises the key as `0x08` in a menu item and as `0x7F` on a button | One code for each ([`folha.rs`](../../../crates/host/src/painel/macos/folha.rs)) |
| The DMG's background vanishes on macOS 26.2, according to the people behind other tools | They write two references to the image, and the Finder first tries `pBBk`, which isn't valid outside the Mac that made it ([report](https://github.com/kortix-ai/suna/pull/9194)) | Write only the alias ([`pasta_do_dmg.py`](../../../scripts/pasta_do_dmg.py)) |
| The `.DS_Store` would carry the disk name and the folder of whoever made the DMG | The alias macOS makes records where the volume and the image are | Remove those parts. The test looks for them ([`teste_dmg.py`](../../../scripts/teste_dmg.py)) |
| Reinstalling the Runtime left every app without it during the copy | The touched folder, for example by the Finder, was deleted before the new one existed | Swap the two at once ([`runtimes.rs`](../../../crates/instalador/src/runtimes.rs)) |

## Measured numbers

| What | Value | Where it was measured |
|---|---|---|
| Installing a 482 MB Runtime | 1.7 s (on APFS the copy is a clone) | [ADR 0047](../../adr/0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md#o-que-foi-medido), the project's MacBook, 2026-12-23 |
| Updating the Runtime when only our code changes | 13.3 MB of 224 | [Measurement](../../../evidencias/instalador/partes.txt), 2026-12-29 |
| The DMG, and the installed app | 174 MB and 511 MB | [Measurement](../../../evidencias/instalador/pacote.txt), 2026-12-29 |
| Reading the master key from the Keychain | 1 to 3 ms | [ADR 0030](../../adr/0030-cofre-de-chaves-com-chave-mestra-no-keychain.md), test keychain |
| Creating the key, once per Installation | about 170 ms | [ADR 0030](../../adr/0030-cofre-de-chaves-com-chave-mestra-no-keychain.md), test keychain |
| Reading the Mac's trust settings on each launch | 0.12 to 0.14 s | [Step 6](../../medicoes/degrau-6.md), 10-core arm64 MacBook |
| Time limit for the app to close | 3 s | [`fechamento.rs`](../../../crates/host/src/hospedeiro/fechamento.rs) |
| Time limit for the process to exit, page engine included | 3.3 s | [`fechamento.rs`](../../../crates/host/src/hospedeiro/fechamento.rs) |

App launch times are in [performance](desempenho.md).

## Still unanswered

- Nobody has run the Terminal line on a clean Mac. The test follows it to an open app, with a local server and test folders ([`teste_montar_versao.py`](../../../scripts/teste_montar_versao.py)), and goes through each refusal ([`teste_instalar_sh.py`](../../../scripts/teste_instalar_sh.py)). What it doesn't see is macOS opening the window, a real company rule, and whether macOS asks for permission for the Terminal to replace an app already in `/Applications`.
- Opening the Launcher from the Finder, the Dock or `open` has no automated test, because it would take the user's focus. Reopening an app that is closing through them is tested up to the companion, which in the test only says what it would open.
- Ending the session or shutting the Mac down with an app open hasn't been done for real. The test gives the app the same event macOS sends.
- The macOS file picker and the open More actions menu have no automated test, because they would appear on screen: the test answers the picker and triggers the menu items.
- The on-screen messages (deleted Runtime, Keychain that refuses) are only read from the log by the tests.
- What macOS does with the DMG downloaded from the internet, without notarisation, hasn't been proven. Someone still has to open it on a new account ([what to check](../../roadmap/degrau-i-instalador.md#o-pacote-para-baixar)).
- An app numbered above its own GitHub tags isn't updated through the address: the message says so, and the new version comes from a file.
- Changing the signing key with proof of rotation, which scheme 3 allows, is refused until an app needs it.
- Taking the Installation folder to another Mac doesn't take the credentials, which stay in the Keychain.
- The tests passed on macOS 26. No other major version was tested.
- An interrupted update is only finished by something that goes through the Installer or the app launch. The test script that runs the Runtime directly doesn't finish it.

## Read more

- [ADR 0027](../../adr/0027-lancador-fino-por-app-com-o-processo-no-runtime.md): the Launcher.
- [ADR 0028](../../adr/0028-assinatura-do-apk-e-troca-atomica-na-atualizacao.md): signature and swap.
- [ADR 0047](../../adr/0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md): where the Runtime lives.
- [Step 6](../../roadmap/degrau-6-primeira-entrega.md): the goals.
- [`crates/instalador`](../../../crates/instalador/src/lib.rs) and [`lancamento.rs`](../../../crates/host/src/lancamento.rs): the code.
- [`teste_lancador.py`](../../../scripts/teste_lancador.py) and [`teste_runtime.py`](../../../scripts/teste_runtime.py): what is checked.
