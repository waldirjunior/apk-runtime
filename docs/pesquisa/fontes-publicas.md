# O que já existe publicado para um runtime Android nativo no macOS arm64

Data: 2026-12-17. Pesquisa só em fontes públicas (Gerrit e gitiles do AOSP, GitHub, GitLab, docs do CEF). Nada foi clonado, compilado nem executado. [V] = página ou API aberta diretamente; [S] = só trecho de busca.

## Resumo por peça

| Peça | Publicado? | Licença | O que falta |
|---|---|---|---|
| Fonte do droidsim/apksim do Google | Não: 0 mudanças no Gerrit, nenhum projeto no manifesto do AOSP, só wrappers no GitHub [V] | n/a | Tudo |
| Framework Java (AOSP) | Sim | Apache-2.0 | Um runtime Java que o execute no macOS |
| ART em host macOS | Não no AOSP: `art_defaults` tem `darwin: { enabled: false }` em `main` e `android16-qpr2-release`; desligado em 2019-2020 [V] | n/a | Porte |
| `tiann/art-darwin` | Sim: patches do ART Android 13 para Apple arm64, só interpretador, sem JIT/AOT, heap gerenciado acima de 4 GiB, um Java/JNI de teste [V] | Apache-2.0 | Subir para a versão alvo, JIT, boot image, framework |
| `NewbieXvwu/Anzu` | Sim: afirma ART com boot classpath do Android 17 e `dex2oat` no macOS [V] | GPL-3.0 | Só leitura |
| ART em host Linux glibc | Sim, no AOSP, com JIT (`m build-art-host`, `art/test.py --host`) [V] | Apache-2.0 | Nada para Linux x86_64 |
| `libandroid_runtime`/HWUI/Skia para macOS arm64 | Sim, como libs de host para layoutlib e Robolectric; bloco `darwin` presente em `android16-qpr2-release`, ausente em `main` [V] | Apache-2.0 | Só CPU (`HWUI_NULL_GPU`, `SkiaCpuPipeline`), JNI ligado a JVM de desktop |
| HWUI com GPU no macOS | Não. Um spike de terceiro mediu GLES sobre ANGLE-Metal: +37 a 48 MB ociosos, ~2x mais lento que Metal direto, primeiro frame 0,2 a 0,6 s; nunca rodou HWUI de fato [V] | n/a | Pipeline de host novo |
| Shim de bionic para Darwin | Sim: `aglose/apksim` `native/` (loader ELF arm64, bionic sobre libSystem, ponte JNI AAPCS/Apple varargs, epoll sobre kqueue, eventfd, timerfd), cobertura guiada pelos apps testados [V] | Apache-2.0 | Cobertura do que o Orca Mobile usa |
| Serviços de sistema fora do aparelho | Ravenwood (`services.core.ravenwood` roda classes reais do system_server em JVM de host, para testes) e shadows do Robolectric [V] | Apache-2.0 / MIT | Não substituem um system_server |
| CEF off-screen com textura compartilhada no macOS | Sim: `OnAcceleratedPaint` entrega IOSurface; commit de 2024-03-08, primeira release 124.x ou 125.x [V commit, S versão] | BSD | Cola `WebViewFactoryProvider`/`WebViewProvider` sobre CEF: ninguém publicou |

## Projetos completos de terceiros
- **`aglose/apksim`** (Apache-2.0, 1.089 commits em 6 semanas, autor único): faz o trabalho inteiro com outro motor: HotSpot + tradutor DEX para bytecode JVM, shadows do Robolectric como serviços, `libandroid_runtime` do Robolectric (CPU), código Metal próprio para shaders. É o precedente publicado mais próximo.
- **Mac.apk** (AGPL-3.0): HotSpot + dex2jvm, ponte de `android.webkit` para WKWebView. Licença impede reúso.
- **ATL**: `android.webkit.WebView` próprio sobre WebKitGTK.

## Correções a notas anteriores
- `bionic_translation` do ATL não tem arquivo de licença (GitLab reporta `license: null`) e deriva de `Cloudef/android2gnulinux`, também sem licença. A afirmação anterior de que era MIT não se sustenta: não reutilizar código de lá.
- libhybris: licença mista (`NOASSERTION`), não confirmada como Apache-2.0.

## Consequências para o plano
1. Não há fonte do Google para partir; o repositório próprio se mantém, mas pode incorporar `aglose/apksim/native` (shims e loader) e os patches de `tiann/art-darwin`.
2. Surge uma bifurcação real no runtime Java: portar o ART (fidelidade, Apache-2.0, porte difícil) ou usar HotSpot com tradução de DEX (JIT pronto, já roda apps em `aglose/apksim`, GPLv2 com Classpath Exception, lacunas de fidelidade).
3. Gráficos: o caminho publicado é Skia em CPU. GPU exige pipeline de host novo; Metal direto mede melhor que GLES sobre ANGLE. O Orca Mobile não usa EGL/GLES nativos, então ANGLE não é necessário na primeira entrega.
4. Fixar `android16-qpr2-release` ganha um argumento: ainda traz o bloco `darwin` de `libandroid_runtime`.
5. CEF como backend de WebView é viável; a superfície do WebView pode ser composta como camada própria (IOSurface) sobre a janela.

## Não verificado
- Quando e por que os nativos de layoutlib para Mac saíram de `main`.
- Primeira release exata do CEF com textura compartilhada no macOS.
- Se `aglose/apksim` tem manutenção além do autor único.
- As afirmações do Anzu sobre o ART no macOS (única fonte é o próprio projeto).
