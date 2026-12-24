# Network and certificates

This guide explains how an Android app uses the Mac's network with no virtual machine, how the project cuts the network when it needs to, and where the certificate authorities come from.

Status: in `main`, an app opened by the user has the Mac's network, outgoing only, knows when it changes and trusts macOS's authorities; a real network drop and the Mac's sleep haven't been checked yet.

## The problem

On Android, an app's network goes through three things the Runtime doesn't have. The Linux kernel enforces the INTERNET permission and kills the connections of a network that has dropped. The `connectivity` service, which runs in `system_server` (the system's central process), tells the app which network exists. A system folder holds the **certificate authorities**, the root certificates that TLS (the encryption in HTTPS) trusts.

In the Runtime, the app is an ordinary macOS process. The Android code inside it calls libc (the C library that bridges to the kernel) to open sockets. Each of the three things needs a replacement.

## The rule lives in the facade libc

The **facade libc** is the project's set of functions that sits between Android code and macOS's libc. It already translated file paths ([the framework without the system](framework-sem-o-sistema.md)). `socket`, `bind`, `listen`, `connect`, `sendto` and `getaddrinfo` go through it too ([`exportacoes_da_rede.rs`](../../../crates/host/src/exportacoes_da_rede.rs), [ADR 0042](../../adr/0042-rede-do-app-pela-libc-de-fachada-e-pelo-estado-do-mac.md)).

Two simpler ways fail.

**The `connectivity` service alone.** The service told the app there was no network. That is only information. Orca Mobile, the anchor app, doesn't consult it before looking for a new version on GitHub, and the request went out over the Mac's network ([ADR 0039](../../adr/0039-processo-sem-rede-na-libc-de-fachada.md)).

**The macOS sandbox.** The **sandbox** is the system rule that limits what a process can reach. When it denies the network, it answers `EPERM`. Android translates `EPERM` as a missing INTERNET permission: the app gets a `SecurityException` and quits.

In the facade libc, each refusal comes back with the `errno` Android would give.

### The sandbox is still underneath

The app's profile allows outgoing IP connections and name resolution, and doesn't allow listening ([`perfil.sb`](../../../crates/host/src/sandbox/perfil.sb)). It doesn't decide when there is a network. A per-mode network rule in the sandbox was turned down: the profile's `localhost` filter doesn't accept the form `::ffff:a.b.c.d`, an IPv4 address written as IPv6, which is how Android's Java connects. The tests would lose loopback, the computer's network with itself. The rest of the profile is in [isolation and secrets](isolamento-e-segredos.md).

### What the app can do

| Operation | With a network | Without a network | What the app sees |
|---|---|---|---|
| Connect or send to this computer | yes | yes | |
| Connect or send outside | yes | `ENETUNREACH` | Network unreachable |
| Read or write on a connection the network took away | `ECONNABORTED` | `ECONNABORTED` | `SocketException: Software caused connection abort` |
| Look up a name | yes | `EAI_NODATA` | `UnknownHostException` |
| Create an internet socket without the INTERNET permission | `EPERM` | `EPERM` | `SocketException` |
| Listen, or choose the port | `EACCES` | `EACCES` | `BindException` or `SocketException` |

`localhost` and numeric addresses are always resolved. To find out whether a name is a number, the facade calls macOS's `getaddrinfo` with `AI_NUMERICHOST`, which makes no query, and only then applies the rules. A name that doesn't exist comes back as `EAI_NODATA`, the code Android uses.

Whoever opens the app chooses the network mode ([`rede.rs`](../../../crates/host/src/rede.rs)):

| Mode | Who gets it | What it can reach |
|---|---|---|
| `mac` | The app in the user's window | Whatever the Mac can reach |
| `nenhuma` ("none", the default) | Test windows, windowless runs and loose programs in the VM | This computer |
| `teste` ("test") | The test that asks for it | This computer, over a network that drops and returns when the test says so |

A test doesn't open the user's window, so it can't leave the computer even by oversight.

### The INTERNET permission

The Runtime reads the manifest before the app's code runs. Without the permission, the process has no internet sockets until it ends, as `zygote` (the Android process that creates apps) does ([`ProcessoDoApp.kt`](../../../services/src/main/kotlin/apkruntime/servicos/ProcessoDoApp.kt)).

The APK's native libraries have no other way out. The layer that translates their calls doesn't offer sockets, and a library that asks for them doesn't load, with the name of the missing symbol ([native libraries](bibliotecas-nativas.md)). None of Orca Mobile's 31 libraries asks for them: its network is OkHttp's, in Java.

### Outgoing only, and the UDP case

The app doesn't listen, not even on this computer. The facade libc refuses, and so does the sandbox.

Java's UDP client appears to break this rule. Before sending, it binds the socket to any address and any port. The sandbox can't tell that apart from listening. The facade answers that the bind worked and binds nothing. The kernel picks the port on the first send, and until then nothing reaches the socket. The side effect: an app that asks for the port before sending reads 0.

## One state for both libc and `connectivity`

The two have to say the same thing. They ask the same place, in the **host layer** (the only part of the Runtime that talks to the machine's system).

```mermaid
flowchart TD
    mac["macOS path monitor"] --> estado["Network state in rede.rs"]
    kernel["Kernel address notices (AF_ROUTE)"] --> estado
    estado --> libc["Facade libc: allows or refuses"]
    estado --> servico["connectivity service: tells the app"]
    estado --> corte["Ends the lost connections"]
```

The state comes from `nw_path_monitor`, in Network.framework, the same answer a macOS app gets. It answers in about 1 ms, works under the profile and only wakes the process when the network changes. To know when an address arrives or leaves, the Runtime also reads an `AF_ROUTE` socket from the kernel ([`rede/macos.rs`](../../../crates/host/src/rede/macos.rs)).

`connectivity` is a **stand-in service**: an object in the process itself that answers in place of the system service ([`ServicoDeConectividade.kt`](../../../services/src/main/kotlin/apkruntime/servicos/ServicoDeConectividade.kt)). It translates what the Mac says:

- **Transport.** Wi-Fi, cellular or wired, by the interface the Mac prefers. A VPN tunnel becomes wired.
- **On-demand VPN.** A network that only appears on connecting counts as a network. Refusing the connection would keep the VPN from coming up.
- **Metered.** When the Mac treats the network as expensive.
- **Validated.** When macOS says there is a route. Android makes a test connection, and the Runtime makes no connection the app didn't ask for.

Whoever registers with a `NetworkCallback` gets the notices in Android's order: network available, capabilities changed, addresses changed, network lost. There is a version number per situation, so that nobody receives a notice older than the one they have already seen. The old `CONNECTIVITY_ACTION` broadcast isn't sent. Unsupported methods fail by name.

The network stays the same as long as the interface doesn't change and some address and some router from before remain. Otherwise it is another one, with another number.

## The network takes the connections with it

When the network drops, Android closes its sockets. macOS leaves them half open. An idle WebSocket (a connection that stays open for messages in both directions) would only find out on the next send, or never. Telling the app isn't enough, because OkHttp and React Native don't close a WebSocket because of a notice: they count on the error Android gives.

On every change, the Runtime ends the connections whose local address isn't on any interface, or belonged to the network that gave way to another on the same interface. With no network at all, it ends them all. One that goes through another interface carries on ([`rede/conexoes.rs`](../../../crates/host/src/rede/conexoes.rs)).

There are three macOS details here:

- **An ordinary program can't put an error on a socket.** The Runtime closes it in both directions, which wakes whoever is waiting. Then the facade replaces the end-of-stream the kernel reports with `ECONNABORTED`.
- **The socket isn't identified by its descriptor**, the number the program uses for it, because the next file opened may get the same one. The Runtime uses the generation number the kernel gives the socket.
- **The two directions are closed one at a time.** If the other side has already closed its own, macOS's `SHUT_RDWR` fails on the read side and leaves the write side open.

In the test with the isolated Orca server, the terminal was responding again 1.8 s after the test network dropped and came back ([measurements](../../medicoes/degrau-6.md)).

## A closed connection killed the app

Whoever writes to a connection with no reader gets the `EPIPE` error and, along with it, the `SIGPIPE` signal, whose default action ends the process. ART (the machine that executes the app's code) blocks the signal in its threads. On Linux that is enough, because the signal goes to the thread that wrote. macOS sends it to the process, and any other thread, such as the window's, receives it.

The app died when the network or the server ended a connection in use. ART now ignores `SIGPIPE` on macOS, and the writer gets only the `EPIPE` ([patch 0087](../../../patches/art/0087-escrita-em-conexao-fechada-no-macos.patch)).

## The error text

The exception from a Java NIO channel came out with the fallback name `NioSocketError` instead of `Connection refused`. ART only read the text from the Linux and Android `strerror_r`, and the macOS one returns a number and writes to a buffer ([patch 0085](../../../patches/art/0085-texto-do-erro-de-sistema-no-macos.patch)).

## Cleartext

**Cleartext** is traffic without TLS, such as `http://` and `ws://`. Whether the app may use it is decided by the framework, from `networkSecurityConfig` and the manifest. Orca Mobile declares `usesCleartextTraffic` and uses `ws://`. An app that doesn't declare it gets Android's refusal: the test expects OkHttp's `UnknownServiceException` ([`teste_rede.py`](../../../scripts/teste_rede.py)).

## The authorities are macOS's

The app trusts whom the Mac trusts. The set of authorities that comes with AOSP (Android's open source code) doesn't go into the project ([ADR 0043](../../adr/0043-autoridades-certificadoras-do-macos.md)).

The reading has to happen **before the sandbox**, because macOS's trust service is unreachable from inside. Whoever opens the app reads the trust settings through Security.framework's public interface and writes them into the **Installation** (the copy of that app's APK and data), in a folder the app can only read. They go in Android's format, so Conscrypt (Android's TLS provider) and `networkSecurityConfig` use them without knowing about the switch ([`certificados.rs`](../../../crates/host/src/certificados.rs)).

| On the Mac | In the app |
|---|---|
| An Apple root, or an authority installed by the administrator or a company profile | A system authority, which every app accepts |
| An authority only the user accepted | A user authority, which applies to the app that asks for it |
| A rejected certificate | Rejected anywhere in the chain, by its key |
| A server's certificate, accepted with "Always Trust" | Doesn't go in |
| Accepted only for one address, one app or one use | Doesn't go in |

The fourth row is the most important, and the first version got it wrong. A code review found that a server certificate became an authority. On the Mac, a development server's self-signed certificate is good only for that server. On Android, everything in those folders signs any name: whoever had that server's key could pass for any site. Now a certificate only goes in if it declares itself an authority in `basicConstraints` and may sign certificates in `keyUsage`. Apple's roots always go in ([review](../../../evidencias/degrau-6/relatorio-da-rede.md#revisão-da-rede-2026-12-23)).

A self-signed server that Safari accepts is refused by the app. The way around it is to install on the Mac the authority that signed it.

The trust settings are read on every launch, because macOS has no public interface that tells you the roots have changed. The cost is 0.12 to 0.14 s.

## The local network

macOS asks, per app, whether it may talk to other devices on the local network. According to Apple's technical note, talking to the internet or to the computer itself doesn't trigger the prompt. The Installer gives each **Launcher** (the thin macOS app that represents the Android app) an executable UUID of its own and the sentence macOS displays. The executable is a copy of the same program, and without that every app would carry the same UUID, which macOS uses to remember the answer ([ADR 0044](../../adr/0044-rede-local-e-o-uuid-de-cada-lancador.md)).

The behaviour described comes from Apple's documentation and hasn't been provoked in a test.

## The WebView's page has no network

The page engine, the embedded Chromium, doesn't go through the facade libc. The app's network rule can't reach it. So the page only gets what the app serves by interception, and a name resolver that resolves nothing blocks the rest ([WebView on CEF](webview-sobre-cef.md)).

## How to test without the internet

No automated test leaves the computer. A [local server](../../../scripts/servidor_de_teste.py) generates authorities and certificates on the spot, including the wrong ones, and the Runtime takes them in place of the Mac's trust settings, without touching the Keychain. The [`hello-rede`](../../../apps/hello-rede/AndroidManifest.xml) test app checks that each failure arrives as Android's exception. The general approach is in [testing a runtime](testar-um-runtime.md).

## Pitfalls

| Symptom | Cause | Fix |
|---|---|---|
| A request went out over the network with the app "offline" | Only `connectivity` said there was no network | Rule in the facade libc ([ADR 0039](../../adr/0039-processo-sem-rede-na-libc-de-fachada.md)) |
| The app died when the server closed the connection | `SIGPIPE` goes to the process on macOS | [Patch 0087](../../../patches/art/0087-escrita-em-conexao-fechada-no-macos.patch) |
| A connection stayed open after the network dropped | macOS doesn't close the socket | The Runtime closes it and reports `ECONNABORTED` ([`conexoes.rs`](../../../crates/host/src/rede/conexoes.rs)) |
| Reading from an accepted socket fails with `EAGAIN` | The accepted socket inherits `O_NONBLOCK` | [Patch 0009](../../../patches/libcore/0009-socket-aceito-sem-o-nonblock-no-macos.patch) |
| A server's certificate was good for any name | It went in as an authority | Only one that can sign goes in ([`certificados.rs`](../../../crates/host/src/certificados.rs)) |
| A tunnelled VPN over Wi-Fi showed up as Wi-Fi | The reading didn't follow the preferred interface | The first interface counts ([`rede/macos.rs`](../../../crates/host/src/rede/macos.rs)) |
| A new listener could receive an old notice | A race in `NetworkCallback` registration | A version per situation ([`ServicoDeConectividade.kt`](../../../services/src/main/kotlin/apkruntime/servicos/ServicoDeConectividade.kt)) |

## Measured numbers

Measured on the project's MacBook (10 cores, arm64), on 2026-12-23, with other work running on the machine.

| What | Value | Where it was measured |
|---|---|---|
| CPU over 60 s idle with a TLS WebSocket open | 4 ms | [Step 6](../../medicoes/degrau-6.md) |
| Launching a short program with the Mac's trust settings, median of 9 | 0.69 s | [Step 6](../../medicoes/degrau-6.md) |
| The same, without reading the trust settings | 0.56 s | [Step 6](../../medicoes/degrau-6.md) |
| First write of 161 authorities | 48 ms | [evidence](../../../evidencias/degrau-6/medicoes-da-rede.txt) |
| Checking that nothing has changed | 5 to 19 ms | [evidence](../../../evidencias/degrau-6/medicoes-da-rede.txt) |
| Terminal back after the network drops or changes | 1.8 s | [Step 6](../../medicoes/degrau-6.md) |

## Still unanswered

- The real internet, public DNS under the sandbox and a real network drop have no automated test. The [manual script](../../roadmap/degrau-6-conferencia-manual-da-rede.md) exists. The project owner paired the anchor app over the local network, without those steps ([Step 6](../../roadmap/degrau-6-primeira-entrega.md#metas)).
- The Mac's sleep and an active VPN haven't been checked.
- With the local signature, without an Apple certificate, it isn't known whether macOS remembers the answer to the local network prompt.
- The macOS proxy, DNS servers and routes don't reach the app.
- Another program of the same user can replace the list of authorities while the app is open. The sandbox protects against the app, not against other programs.
- With the process at background priority, macOS answered the reading of the trust settings with an error, and the app didn't open ([report](../../../evidencias/degrau-6/relatorio-do-pareamento.md#visto-de-passagem)).

## Read more

- [Step 6](../../roadmap/degrau-6-primeira-entrega.md): goals of the first release.
- [ADR 0042](../../adr/0042-rede-do-app-pela-libc-de-fachada-e-pelo-estado-do-mac.md): the app's network.
- [ADR 0043](../../adr/0043-autoridades-certificadoras-do-macos.md): the authorities.
- [ADR 0044](../../adr/0044-rede-local-e-o-uuid-de-cada-lancador.md): the local network.
- [`rede.rs`](../../../crates/host/src/rede.rs) and [`exportacoes_da_rede.rs`](../../../crates/host/src/exportacoes_da_rede.rs): the code.
- [`teste_rede.py`](../../../scripts/teste_rede.py): the cases covered.
