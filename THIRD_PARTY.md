# Código e dados de terceiros

*In English: this page records the third-party code and data the project uses, with origin, version and license, and the attribution notices a binary has to show. The explanations are in Portuguese; the notices are quoted in the original. [`NOTICE`](NOTICE), in English, lists the files of this repository under other licenses.*

O código do projeto é MPL-2.0 ([`LICENSE`](LICENSE)). O [`NOTICE`](NOTICE) lista, arquivo por arquivo, o que foi adaptado de outro projeto e fica sob a licença de origem. Esta página registra o que vem de fora e em que versão.

Uma linha por subpasta de [`third_party/`](third_party/). **Tipo** é `código` ou `dados`. Código só entra sob Apache-2.0, BSD-2-Clause, BSD-3-Clause, MIT, ISC, Zlib, Unicode-3.0 ou domínio público ([`guardrails.md`](docs/guardrails.md), G1). Dados entram com a licença registrada aqui.

| Pasta | Tipo | Origem | Commit | Licença |
|---|---|---|---|---|
| `art-darwin` | código | https://github.com/tiann/art-darwin | `763fab2da2e8609485bc877d2f5c88183a5e1b79` | Apache-2.0 |
| `apksim` | código | https://github.com/aglose/apksim | `76d5cb4cc0a81a759ef30738d6552786c0be9509` | Apache-2.0 |
| `bionic` | código | https://android.googlesource.com/platform/bionic | `f22516cbc67e81c13cf943ce02f01b8929a98726` | BSD-2-Clause |
| `react-native-template` | código | https://github.com/react-native-community/template | `d365916e43a288e38c2c8f46f9d8641d8f9e46a1` | MIT |
| `skia` | código | https://android.googlesource.com/platform/external/skia | `bcb0f77c44783b1800ba37641ba7ecab04f05e07` | BSD-3-Clause |
| `unicode` | dados | https://android.googlesource.com/platform/external/icu | `042af546d67c5dde78d6e7c43d17e6e219462409` | Unicode-3.0 |
| `w3c` | código | https://android.googlesource.com/platform/libcore | `1c599b67bcd3de5c50c79d0622e40b6de99b4cb4` | W3C-20021231 |

`art-darwin`: o código derivado dele não fica nesta pasta, e sim nos patches de [`patches/`](patches/) que citam o commit de origem no cabeçalho (o primeiro é `patches/art/0001-pagina-do-sistema-no-macos.patch`). A pasta guarda só o `LICENSE` e o `NOTICE` do repositório de origem, que a Apache-2.0 manda acompanhar obras derivadas.

`apksim`: o código derivado dele, da pasta `native/`, fica nos crates do Runtime, e cada arquivo que adapta algo diz de qual arquivo de lá. A pasta guarda só o `LICENSE` e o `NOTICE`, pela mesma regra.

`bionic` (tag `android-16.0.0_r4`): os shims (`crates/shims`) seguem o comportamento dele, e alguns arquivos adaptam algoritmos ou tabelas de arquivos do Android Open Source Project em `libc/bionic/` e `libc/private/`, todos sob a BSD-2-Clause: `mbrtoc32.cpp`, `c32rtomb.cpp`, `wchar.cpp`, `locale.cpp`, `pthread_mutex.cpp`, `pthread_cond.cpp`, `pthread_once.cpp`, `semaphore.cpp`, `atexit.cpp` e `bionic_errdefs.h`. Cada arquivo dos shims diz de onde adapta. A pasta guarda o aviso dessa licença, que acompanha o produto em binário.

`react-native-template` (0.88.1): o `apps/rn-template` parte dele. A pasta guarda só o `LICENSE`.

`skia`: o patch de `patches/external/skia/` altera um arquivo dele. A pasta guarda só o `LICENSE`.

`unicode`: as tabelas de `crates/shims/src/unicode.rs` saem do `UnicodeData.txt` do ICU do Android 16. A pasta guarda só o aviso da licença.

`w3c`: a licença dos arquivos `org.w3c.dom` do `libcore` e de um arquivo do `external/apache-xml`, que o Runtime compila sem mudança. Ela pede que o texto acompanhe o produto. A pasta guarda só o `LICENSE`, de https://www.w3.org/copyright/software-license-2002/.

## Projetos do AOSP no produto com aviso de atribuição

Projetos baixados em `fontes/aosp/` (registrados em `fontes.json`, com o que fica fora do download e o motivo) cujo código ou dado entra no Runtime sob licença que pede aviso no produto. O arquivo de avisos do produto, o `AVISOS.txt` do pacote, é montado por [`scripts/licencas_do_pacote.py`](scripts/licencas_do_pacote.py) a partir de [`compilacao/licencas/pecas.json`](compilacao/licencas/pecas.json), que repete as citações pedidas aqui e junta as de todas as outras peças. A verificação local confere cada linha contra `fontes.json` (mesmo commit, mesma licença) e a licença contra o G1: FTL, a licença do libpng, IJG e OFL valem só para o projeto que o G1 cita.

| Projeto | Tipo | Tag | Commit | Licença |
|---|---|---|---|---|
| `external/freetype` | código | `android-16.0.0_r1` | `d968d2541f7158e18ab22680bfa08a538019bf6a` | FTL AND MIT |
| `external/libpng` | código | `android-16.0.0_r1` | `6dd415783321a0c670387f0a5d51776b2c1f629a` | libpng-2.0 |
| `external/libjpeg-turbo` | código | `android-16.0.0_r1` | `6cedbd6ff13946bef76a015693d02723b0d3226e` | IJG AND BSD-3-Clause AND Zlib |
| `external/roboto-fonts` | dados | `android-16.0.0_r1` | `c50938f329a44707b06b336166c95ec2aa49c331` | Apache-2.0 |
| `external/vixl` | código | `android-16.0.0_r4` | `c55682a8f0573d52d644a0e31354a29b49640b1d` | BSD-3-Clause |

### Avisos

**FreeType** (2.13.2), sob a FreeType License (`docs/FTL.TXT`), nunca sob a alternativa GPLv2. A FTL exige citar o FreeType Project na documentação do produto:

> Portions of this software are copyright © 2023 The FreeType Project (www.freetype.org). All rights reserved.

Partes sob licença MIT, que pede o aviso de copyright e o texto da permissão junto do produto: `src/base/fthash.c` e `include/freetype/internal/fthash.h` (Copyright 2000 Computing Research Labs, New Mexico State University; Copyright 2001-2015 Francesco Zappa Nardelli) e `src/autofit/ft-hb.c` e `ft-hb.h` (Copyright © 2009, 2023 Red Hat, Inc.; Copyright © 2015 Google, Inc.), com o texto de permissão de cada arquivo. `src/base/md5.c` é domínio público.

**libpng** (1.6.44), sob a PNG Reference Library License version 2 (`LICENSE`), que não exige aviso no produto e pede que o aviso de copyright acompanhe o fonte:

> Copyright (c) 1995-2024 The PNG Reference Library Authors. Copyright (c) 2018-2024 Cosmin Truta. Copyright (c) 2000-2002, 2004, 2006-2018 Glenn Randers-Pehrson. Copyright (c) 1996-1997 Andreas Dilger. Copyright (c) 1995-1996 Guy Eric Schalnat, Group 42, Inc.

**libjpeg-turbo** (2.1.5.1), sob a licença do IJG (`README.ijg`), com a BSD-3-Clause (`LICENSE.md`) e a zlib das rotinas SIMD (`simd/nasm/jsimdext.inc`). A IJG exige, na documentação de um produto distribuído em binário:

> This software is based in part on the work of the Independent JPEG Group.

O Runtime compila só a API do libjpeg, sem a TurboJPEG, cuja distribuição em binário pediria também o texto da BSD-3-Clause.

**Roboto** (3.005, `Roboto-Regular.ttf`), sob a Apache-2.0 (`NOTICE`, e o próprio arquivo de fonte declara a Apache-2.0 na tabela `name`). Vai com o texto da Apache-2.0 e o aviso:

> Roboto: Copyright 2011 Google Inc. All Rights Reserved. Roboto is a trademark of Google.

A OFL aceita no G1 para a Roboto fica sem uso: o arquivo que o Runtime embarca é todo Apache-2.0.

**vixl** (o montador de código arm64 que o compilador do JIT usa, ligado ao `libart`), sob a BSD-3-Clause (`LICENCE`), que pede o aviso e o texto junto do produto em binário:

> Copyright 2015, VIXL authors
> All rights reserved.
>
> Redistribution and use in source and binary forms, with or without
> modification, are permitted provided that the following conditions are met:
>
>   * Redistributions of source code must retain the above copyright notice,
>     this list of conditions and the following disclaimer.
>   * Redistributions in binary form must reproduce the above copyright notice,
>     this list of conditions and the following disclaimer in the documentation
>     and/or other materials provided with the distribution.
>   * Neither the name of ARM Limited nor the names of its contributors may be
>     used to endorse or promote products derived from this software without
>     specific prior written permission.
>
> THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS CONTRIBUTORS "AS IS" AND
> ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED
> WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
> DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT OWNER OR CONTRIBUTORS BE LIABLE
> FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
> DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
> SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
> CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
> OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
> OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

## Biblioteca e motor Java

O `libcore/ojluni`, que vem do OpenJDK, e o `openjdkjvm/OpenjdkJvm.cc` do `art` estão sob a GPLv2 com Classpath Exception, com o texto em [`patches/libcore/LICENSE`](patches/libcore/LICENSE). Um binário que os leva vai com esse texto e com a oferta do fonte dos dois, com os nossos patches.

## O framework

O `framework.jar` e o `framework-res.apk` do Runtime saem do `android-all` do Robolectric, que não traz fonte. O inventário deles está em [`compilacao/licencas/framework.tsv`](compilacao/licencas/framework.tsv): cada pacote e cada pasta de recursos, com o projeto do AOSP, a licença e a prova. Os avisos dos projetos estão em [`compilacao/licencas/framework/`](compilacao/licencas/framework/). Como foi feito e o que saiu do jar por causa da licença está em [`docs/pesquisa/licencas-do-pacote.md`](docs/pesquisa/licencas-do-pacote.md). O dono do projeto aceitou publicá-los assim no primeiro download em 2026-12-29.

Os dados do ICU trazem o dicionário de japonês IPADIC, com termos próprios (`NAIST-2003`), aceitos só para eles na mesma data. O aviso está na licença do ICU.

### Dados dentro do framework

O `framework.jar` do Runtime sai do `android-all` do Robolectric ([ADR 0006](docs/adr/0006-origem-do-framework.md)), que traz os dados do mapa de tipos de arquivo do AOSP. Conferi que são os da tag `android-16.0.0_r1`, sem os comentários, como o build do AOSP os gera:

| Arquivo | Projeto do AOSP | Licença | SHA-256 |
|---|---|---|---|
| `res/debian.mime.types` | `external/mime-support` (Debian 3.63) | Domínio público (`LICENSE`: "Copyright: public-domain") | `a52edb1b29dbe9b75de7ae5db280201fc9d8df1bb8b39b2caaea951cb8e34604` |
| `res/android.mime.types` | `frameworks/base/mime` | Apache-2.0 | `e33f53bb73d3d2bc0f9717d27fbf960953aa3c012e08da4cb1f168957e5ae4bb` |
| `res/vendor.mime.types` | `frameworks/base/mime` | Apache-2.0 | Vazio: no AOSP só tem comentários |

## Textos de licença guardados em `compilacao/licencas/textos/`

| Arquivo | Origem | Commit | Para que serve |
|---|---|---|---|
| `chromium.txt` | https://chromium.googlesource.com/chromium/src, `LICENSE` | tag `158.0.8127.108` | As classes do Cronet no framework, que remetem a este arquivo |
| `kotlin.txt` | https://github.com/JetBrains/kotlin, `license/` | `9e595e8c8769c928d75875e38cf9daa27f10105e` | O `kotlin-stdlib` do `servicos.jar`: o `NOTICE`, a licença da Boost (`kotlin.math`), aceita só para ele em 2026-12-29, e a do ThreeTen (`kotlin.time`) |
| `objc2.txt` | https://github.com/madsmtm/objc2, `LICENSE-MIT.txt` | `7ae07cf7fd238026137ace8e62f94a43cab4870a` | Os crates da família do `objc2`, que não trazem o texto |

## Binários de terceiros no produto

| Binário | Versão | Origem | Licença |
|---|---|---|---|
| CEF, pacote `minimal` para macOS arm64 | 158.0.7+g8900448+chromium-158.0.8127.108 | https://cef-builds.spotifycdn.com/ | BSD-3-Clause no CEF e no Chromium, com partes sob LGPL e MPL ligadas na mesma biblioteca |

O CEF ([ADR 0005](docs/adr/0005-webview-sobre-cef.md)) entra como binário oficial, com o SHA-256 em `fontes.json`. O projeto só redistribui o pacote oficial, sem alteração, com as obrigações listadas em [`docs/guardrails.md`](docs/guardrails.md), G1. Tirar os idiomas e o Vulkan por software, e assinar de novo, cabe em "sem alteração" (2026-12-29). O que há sob cada licença está em [`docs/pesquisa/webview-cef.md`](docs/pesquisa/webview-cef.md). O `LICENSE.txt` e o `CREDITS.html` do pacote acompanham o framework na pasta `cef/`.
