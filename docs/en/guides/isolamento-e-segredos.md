# Isolation and secrets of an Android app on macOS

This guide explains how the Runtime separates an app from the rest of the computer, where it keeps the passwords the app protects, how the app opens a link in the browser, and what this separation doesn't promise.

Status: in `main`, every installed app opens under a sandbox profile of its own and keeps keys in a vault tied to the Keychain; nothing is signed with an Apple certificate, and a malicious APK is out of scope.

## The problem

On Android, the kernel gives each app a user of its own, and the system decides what it can reach. The Runtime has no such system: the app is a process of the Mac's user, with the Android framework and the app's code together. Left at that, the process can read everything the user can.

The project calls an app **Isolated** when it runs in a process of its own under the operating system's sandbox (the restriction the kernel imposes on a process), with its own data and no state shared with other apps. The definition also says that this is no guarantee of containment against a malicious APK ([glossary](../../../GLOSSARY.md)). An untrusted APK, one whose author the user neither knows nor controls, is out of scope for the first version.

Two parts come before the sandbox. The **system facade** translates Android paths and ids into Mac folders, so that the app sees `/data/data/<package>` ([ADR 0012](../../adr/0012-caminhos-do-android-no-processo-inteiro.md)). It is not a barrier: it runs in the same process as the app's code. The **Installation** is the copy of one app's APK and data, separate from the others ([installing and opening](instalar-e-abrir.md)).

## Why a custom profile, and not App Sandbox

macOS offers App Sandbox: an entitlement written into the program's signature, which the system applies before `main`. The alternative is for the process to apply a profile to itself, a text that lists what is allowed and denies the rest, through the `sandbox_init_with_parameters` function. The project tried both with the same apps ([experiment](../../pesquisa/sandbox-no-macos.md)). Both ran ART, executable memory and the test apps.

App Sandbox lost on these points ([ADR 0029](../../adr/0029-sandbox-por-perfil-proprio-na-inicializacao.md#considered-options)):

- Without exceptions in the signature, the process can read neither the Runtime nor the Installation. With the exceptions, it can replace its own APK.
- It allows things the project doesn't control: the user's SSH key agent, running `/bin/bash`, and looking up any XPC service (macOS's inter-process services).
- It creates a container per app outside the Installation.

The cost of a custom profile is real. Apple doesn't document the function and marks its family as deprecated. Chromium depends on it on every Mac, which lowers the risk without removing it. The profile becomes the project's to maintain, and a new version of macOS may need one more rule. The recorded fallback is App Sandbox.

## When the profile takes effect

```mermaid
sequenceDiagram
    participant L as Launcher
    participant K as Keychain
    participant A as acompanhante
    participant P as App process, under the profile
    L->>L: Locks the Installation and prepares the folders
    L->>K: Reads or creates the master key
    L->>A: Creates the process outside the sandbox
    L->>P: Applies the profile and loads the VM
    P->>A: Web address, over a pipe
```

The **Launcher** is each app's thin `.app`, with its name and icon ([ADR 0027](../../adr/0027-lancador-fino-por-app-com-o-processo-no-runtime.md)). It loads the Runtime's host layer, which does the launch in [`lancamento.rs`](../../../crates/host/src/lancamento.rs). The process the user opened becomes the app's process. The profile is applied before loading the VM and any of the app's code ([`sandbox.rs`](../../../crates/host/src/sandbox.rs)). Child processes inherit it, and there is no way out of it.

The command that opens an installed app goes through the same path. The package's `executar` script, which the tests use for loose programs, doesn't apply the sandbox ([ADR 0027](../../adr/0027-lancador-fino-por-app-com-o-processo-no-runtime.md#como-funciona)).

## What the profile blocks and what it allows

The profile is in [`perfil.sb`](../../../crates/host/src/sandbox/perfil.sb) and starts by denying everything.

| Subject | Allowed | Denied |
|---|---|---|
| Files | Reading the Runtime, the Launcher and the Installation | The user's home folder and other Installations |
| Writing | `dados/`, `dados-de-aparelho/`, `cofre/` and the Installation's temporary folder | The APK, the libraries and the Installation's record |
| Network | Outgoing IP traffic and name resolution | Listening ports |
| Local sockets | Only in the temporary folder | Those outside it, such as the SSH key agent's |
| macOS services | A list by name: window, fonts, keyboard, clipboard, network status, shader compiler | Free lookup of services, including the ones for user permissions |
| Programs | The Runtime's and the Launcher | All others |
| Keychain | Nothing | Everything |

The writable folders can't be moved or turned into a link to somewhere else. That matters because the Installer reads and writes in the Installation from outside the sandbox, and it doesn't follow symbolic links from inside it either.

**Every rule has an allowed case and a denied one.** The test applies the profile to a probe program and runs the same list without the sandbox. What the profile denies has to work there, or the refusal would prove nothing ([`teste_sandbox.py`](../../../scripts/teste_sandbox.py)). This approach is worth copying.

**What the app can still reach**, and the project accepts ([ADR 0029](../../adr/0029-sandbox-por-perfil-proprio-na-inicializacao.md#o-alcance-que-fica-aceito)):

- The whole network, including services on this Mac at `localhost`. The anchor app, Orca Mobile, needs that to talk to its desktop program.
- The user's clipboard.
- Finding out whether a file exists, for a path it already knows, without reading it.
- The macOS services named in the profile.

A page in the WebView (the app's embedded browser) runs without Chromium's sandbox, because one sandbox can't be applied on top of another. It can reach whatever the app can ([WebView on CEF](webview-sobre-cef.md)). The same would be true with App Sandbox.

## The sandbox isn't what closes the network

Until Step 6 (the stage of the first release), the process wasn't supposed to have a network. The sandbox was turned down for that job: it answers `EPERM`, which Android translates as a missing INTERNET permission, and the app gets a `SecurityException` and quits. The rule went into the facade libc, which Android code passes through ([ADR 0039](../../adr/0039-processo-sem-rede-na-libc-de-fachada.md)).

[ADR 0042](../../adr/0042-rede-do-app-pela-libc-de-fachada-e-pelo-estado-do-mac.md) replaced that one. Today an app opened by the user has the Mac's network, outgoing only, and an app opened by a test can only reach the computer itself. The INTERNET permission is read from the manifest. The facade libc refuses to listen, and so does the sandbox. Certificates and the Mac's trust are in [network and certificates](rede-e-certificados.md).

macOS also asks, per app, whether it may talk to the local network. For the answer to belong to a single app, the Installer gives each Launcher an executable UUID of its own ([ADR 0044](../../adr/0044-rede-local-e-o-uuid-de-cada-lancador.md)). Without that, copying the same program gave every app the same UUID. The prompt itself hasn't been provoked in a test.

## The key vault: operations in the process, the master key in the Keychain

`AndroidKeyStore` is Android's key vault: the app asks for a key and uses it without keeping the secret in a file. The Keychain is macOS's password store. The Runtime uses the framework's own provider, unchanged, and supports the service underneath it, `keystore2` ([ADR 0030](../../adr/0030-cofre-de-chaves-com-chave-mestra-no-keychain.md)).

The first obstacle was the sandbox. Using the login keychain under the profile only works by allowing writes to the whole file, with all of the user's passwords ([measurement](../../pesquisa/sandbox-no-macos.md#keychain)). The solution:

1. Each Installation has a **master key** of 32 random bytes in a Keychain item.
2. The Launcher reads it, or creates it on the first launch, **before** applying the profile. The app never calls the Keychain.
3. Each of the app's keys is derived from the master, a salt, the name and the rules, with HKDF (a key derivation function). Name, rules and salt are what goes on disk. No secret does, not even encrypted.
4. The operations are done by BoringSSL, the Runtime's cryptography library, and the key's rules are checked on every one.

The Keychain separates items by the program's code identity, not by sandbox. That is why each app has its own Launcher, with its own identifier, and the signature covers only what never changes for that app. If it covered the name or icon, updating the app would change the identity, and the old credential would no longer open.

The vault supports AES in GCM mode, which is what the anchor app uses. The rest (RSA, elliptic curves, HMAC, StrongBox, user authentication) is refused with Android's error code. The security level reported to the app is `SOFTWARE`.

**The most dangerous failure is making it look as if the key is gone.** When the service returns a `keystore2` error, the framework tells the app that the key doesn't exist, and `expo-secure-store` deletes the value. A locked Keychain would erase the credential. So a vault that won't open throws `IllegalStateException`, doesn't create a new master key and doesn't touch the key file ([tests](../../../scripts/teste_cofre.py)). The read runs without a macOS dialog.

**What the vault protects:** one app's credentials against the Runtime's other apps, and against anyone who only reads files, such as a copy of the Installation, a backup or another Mac.

**What it doesn't protect:** a program already running as the user, outside the sandbox, can replace files the Launcher loads and receive the key under its identity. The local signature doesn't close that. Signing with Developer ID, the certificate Apple gives to developers, would close the Runtime's part, and won't be done: the project won't open the account, because of the cost ([Step 6](../../roadmap/degrau-6-primeira-entrega.md#metas)). The app's code also runs in the same process as the keys: the vault doesn't hide the app's keys from the app.

## Opening a link without giving the app the power to open anything

On macOS, opening an address requires the `lsopen` permission, which can't be restricted to `http` and `https`. With it, the app could also open files and programs, including one it had written itself. Calling the `open` command doesn't work: the child process inherits the sandbox.

The solution is a small process outside the sandbox, `acompanhante` ("companion"), which the Launcher creates before applying the profile and which receives addresses over a pipe ([ADR 0031](../../adr/0031-endereco-da-web-aberto-fora-do-sandbox.md), [`acompanhante.rs`](../../../crates/host/src/acompanhante.rs)). Since the app's native code can write to that pipe without going through any rule, the outside process checks everything again:

- The address is `http` or `https`, with no user name or password, and points to a public server. This Mac and private networks are excluded.
- The app is in the foreground, and the user clicked or typed in it less than 2 seconds ago.
- One action opens a single address, and the browser is the Mac's default.

Over the same pipe, an app that is closing asks to be opened again, when the user reopens it before the process exits ([ADR 0046](../../adr/0046-motor-das-paginas-desliga-depois-de-a-janela-sumir.md)). The outside process only opens the Launcher the app came from, once, and its path doesn't come from the app.

What is left for a hostile app: opening a page by riding on a click, with the user's cookies in the browser. The rule checks the address requested, not where the server redirects to. The tests use a fake browser or only read the log ([`teste_navegador.py`](../../../scripts/teste_navegador.py)).

## What the reviews found

The project puts its sensitive parts through independent review. What it found, and was fixed before or after going in:

- The first version of the profile had four openings. The proofs of them went into the test's probe ([experiment](../../pesquisa/sandbox-no-macos.md)).
- The first version of the vault had seven defects. The worst: the `HOME` variable had already been swapped when the Launcher looked for the Keychain, and the user's wouldn't have been found. The tests couldn't see it, because they used a keychain by path ([report](../../../evidencias/degrau-6/relatorio-produto.md#o-que-deu-errado)).
- In the network, a server certificate accepted on the Mac could become a certificate authority inside the app ([review](../../../evidencias/degrau-6/relatorio-da-rede.md#revisão-da-rede-2026-12-23)).

## Pitfalls

| Symptom | Cause | Fix |
|---|---|---|
| The Launcher wouldn't have found the user's Keychain, and the tests passed | `HOME` already swapped at lookup time; the tests used a keychain by path | Read the key before swapping the environment, with a test that fails if the order comes back ([report](../../../evidencias/degrau-6/relatorio-produto.md#o-que-deu-errado)) |
| A test command could open a password dialog on the screen | The test keychain locked itself after 5 minutes or when the Mac slept | Create it without a lock, and fail before the command ([report](../../../evidencias/degrau-6/relatorio-produto.md#o-que-deu-errado)) |
| A core 31% to 41% busy after the first key in a field | AppKit was trying to list saved passwords through a process the profile blocks | Turn the offer off ([`macos.rs`](../../../crates/host/src/hospedeiro/macos.rs)) |
| Screen readers and automation can't see the app's window | The profile denies the question the app asks macOS about the reader's permission | It stays denied in the product; only a test option allows it ([research](../../pesquisa/sandbox-no-macos.md#a-leitura-da-janela-por-outros-programas)) |
| A class of the app's ran without bytecode verification | The patch decided by class loader, which the app also uses | Decide by the class's DEX file ([`art/0066`](../../../patches/art/0066-verificar-so-as-classes-do-app.patch)) |
| A server certificate became a certificate authority inside the app | A certificate accepted on the Mac went into the list with no mark of being an authority | Only an authority that can sign gets in ([review](../../../evidencias/degrau-6/relatorio-da-rede.md#revisão-da-rede-2026-12-23)) |

## Measured numbers

The numbers are from the project's MacBook, with macOS 26.

| What | Value | Where it was measured |
|---|---|---|
| Reading the master key from the Keychain | 1 to 3 ms | test keychain ([ADR 0030](../../adr/0030-cofre-de-chaves-com-chave-mestra-no-keychain.md#consequences)) |
| Creating the master key, once per Installation | about 170 ms | same |
| Memory of the `acompanhante` process, idle | 6.7 MB | 2026-12-23 ([ADR 0031](../../adr/0031-endereco-da-web-aberto-fora-do-sandbox.md#consequences)) |

## Still unanswered

- The profile and the vault have only been proven on macOS 26.
- Accessibility: VoiceOver can't read the window of an app under the profile, and Android's Views aren't exposed to it yet.
- The vault with the user's real keychain isn't exercised by an automated test, which uses a keychain of its own.
- Developer ID and notarisation (the check Apple performs before distribution) are left out, because they need the Apple account. The `disable-library-validation` entitlement is still in the signature.
- Taking the Installation folder to another Mac doesn't take the credentials.
- If the Launcher's program changes in a Runtime version, the ad hoc identity (a signature without a certificate) changes, and the key no longer opens. There is no migration ([ADR 0030](../../adr/0030-cofre-de-chaves-com-chave-mestra-no-keychain.md#consequences)).
- An entry deleted from the key file can be put back by whoever kept a copy. Android prevents that with hardware.
- Containing a malicious APK is not a goal of this version.

## Read more

- [ADR 0029: sandbox with a custom profile](../../adr/0029-sandbox-por-perfil-proprio-na-inicializacao.md)
- [Experiment: App Sandbox or custom profile](../../pesquisa/sandbox-no-macos.md)
- [ADR 0030: key vault](../../adr/0030-cofre-de-chaves-com-chave-mestra-no-keychain.md)
- [ADR 0031: web addresses outside the sandbox](../../adr/0031-endereco-da-web-aberto-fora-do-sandbox.md)
- [Sandbox profile](../../../crates/host/src/sandbox/perfil.sb) and [app launch](../../../crates/host/src/lancamento.rs)
- [Step 6: first release](../../roadmap/degrau-6-primeira-entrega.md)
