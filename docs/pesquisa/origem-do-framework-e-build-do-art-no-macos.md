# Origem do framework/boot classpath do Android 16 e build do ART no macOS

Data: 2026-12-18. Legenda: [V] = abri a página que sustenta; [I] = inferido. Não é parecer jurídico.

## 1. Fontes do framework e do boot classpath (API 36)

| Fonte | Existe p/ 36? | Conteúdo | Obtenção / tamanho |
|---|---|---|---|
| a) `system-images;android-36;default;arm64-v8a` | Sim, variante `default` (AOSP, sem Google APIs), revisão r02 [V] | Imagem completa. Em imagens recentes o `framework.jar` tem DEX real (exemplo documentado: API 37, ~48 MB, 5 DEX) [V]; em API 24 era stub de 318 bytes [V]. Módulos mainline ficam em `/apex/*/javalib/*.jar` com DEX [V]. `com.android.art` (core-oj, core-libart) estaria em `/system/apex` como .apex/.capex [I]; não abri um APEX de 36 | `sdkmanager`; zip de 810.736.863 B (~773 MiB) [V]. Extrair exige abrir system.img (ext4/erofs) e o APEX no macOS, sem ferramenta nativa [I] |
| a) `google_apis` arm64 | Sim: `android-36` r07 (1,87 GB), `android-36-ext18/ext19`, `android-36;google_apis_ps16k` [V] | Inclui GMS (proprietário) além do AOSP | Licença de acesso: `android-sdk-arm-dbt-license` (texto abre igual ao SDK License Agreement; não li o texto inteiro) [V/I]. Preferir `default` |
| b) ci.android.com (`aosp-android-latest-release`, alvo `aosp_cf_arm64_only_phone-userdebug`; `aosp_cf_arm64_phone` não confirmado) | Sim, build do QPR2 = BP4A.251205.006 [V via busca] | Imagem Cuttlefish completa + `cvd-host_package.tar.gz` | Download direto sem URL assinada (PR do cuttlefish) [V]; exigência de login e termos de uso não verificados. Tamanho não verificado |
| b') GSI (flash.android.com, `baklava-qpr2-gsi`) | Sim [V] | System image genérica arm64 | Exige aceitar licença; página diz para não redistribuir; só para validar apps [V] (texto lido era de GSIs mais novas) |
| c) `org.robolectric:android-all:16-robolectric-13921718` (e `-13785805`, `-13921718-2`; instrumentado: `android-all-instrumented:16-robolectric-13921718-i7`) | Sim, Maven Central [V] | Framework Java real construído do AOSP, em `.class` (roda em JVM) [V]; Robolectric instrumenta depois [V]. Inclui libcore/conscrypt/ICU em versões antigas do script [V]; para 36 não abri o jar [I]. `java.*` vem do JDK do host [I] | `-2` tem 203.450.935 B (~194 MiB) [V]; instrumentado ~203,5 MB e não instrumentado ~187,9 MB (busca) [V/I]. Há também `17-robolectric-*` |
| d) layoutlib | `prebuilts/studio/layoutlib` na AOSP é repo vazio ("Initial empty repository"), branch android16 inexistente (404) [V]. Distribuído no Google Maven: `com.android.tools.layoutlib:layoutlib` e `layoutlib-runtime` 16.0.0 a 16.2.4 (API 36 = 16.x, por issue do Paparazzi) [V/I]; 17.1.1 mais recente | Classes do framework com métodos nativos trocados por delegates (`layoutlib_create`) [V]. Serve para renderizar layouts, não para executar um app [I] | Tamanho não verificado |
| e) `prebuilts/sdk/36` | Sim (`36/`, `36.1/`) [V] | `public/android.jar`, `system/`, `module-lib/`, `system-server/`, `test/`; jars por módulo (`art.jar`, `conscrypt.jar`, `runtime-i18n.jar`, `framework-*.jar`) [V]. São stubs de API, sem implementação [I] | git shallow do projeto |
| e) `prebuilts/module_sdk/art/current` | Sim [V] | `sdk/` (stubs, `.map.txt`, `java_boot_libs/`, dirs por arch), `host-exports/` (só `x86_64/{bin,lib}`, `include`, `java/art.module.api.annotations.jar`) e `test-exports/` [V]. Sem darwin. Conteúdo exato dos binários não aberto | git shallow |
| e) `packages/modules/ArtPrebuilt` | Repo existe, só `Android.bp` e `update-art-module-prebuilts.py` [V] | O script pula o APEX por padrão: "There is currently no CI build in AOSP" [V]. Não há binário do ART aqui | n/a |
| f) Outras | Pixel/Factory images (exigem termos próprios, não verificado); build próprio no Linux (inviável aqui) | | |

### Licença e termos (uso local x redistribuição)

| Fonte | Uso local para desenvolver | Redistribuir em produto comercial fechado |
|---|---|---|
| Imagens do SDK | SDK License Agreement §3.1: licença "solely to develop applications for compatible implementations of Android"; §3.2 proíbe uso para "non-compatible implementations of Android" ou outro SDK [V]. Um runtime no macOS sem CTS cai fora de "compatible implementation" (§1.3) [I]: o uso local para construí-lo é, no mínimo, zona cinzenta | §3.1 "non-sublicensable"; §3.4 proíbe copiar, redistribuir, descompilar e criar derivados, "except to the extent required by applicable third party licenses"; §3.5 componentes open source seguem só a licença deles [V]. Portanto redistribuir o binário da imagem é proibido; as partes open source (AOSP) seguem as licenças próprias [I] |
| ci.android.com / GSI | Termos de acesso não verificados; GSI: só testar apps, sem redistribuir [V] | GSI proibida; ci.android.com não verificado |
| Robolectric android-all | POM declara Apache-2.0 e comenta: "While the EULA for the Android SDK restricts distribution of those binaries, the source code is licensed under Apache 2.0 which allows compiling binaries from source and then distributing those versions" [V]. Origem do build: AOSP, não o SDK [V] | Redistribuir o jar herda as licenças por componente (Apache + GPLv2/CPE do ojluni etc.); o POM só afirma Apache-2.0 [V/I] |
| layoutlib (Maven) | POM: Apache-2.0 [V]; o runtime embute fontes/ICU/nativos com licenças próprias [I] | Idem; conferir NOTICE do pacote (não aberto) |
| prebuilts AOSP | Código AOSP; licenças por projeto (seção 2) [I] | Idem |

## 2. Licenças do boot classpath (ramo `android16-qpr2-release`)

| Componente | Licença | Evidência |
|---|---|---|
| `libcore/ojluni` | GPLv2 only + "Classpath" exception, designada por arquivo. Cabeçalho de `java/lang/Object.java`: "GNU General Public License version 2 only ... Oracle designates this particular file as subject to the 'Classpath' exception" [V]. `libcore/LICENSE` é a GPLv2 + texto da exceção [V]. Parte do ojluni é código AOSP em Apache-2.0 (a mesma `Object.java` tem copyright do AOSP) [V]. Arquivos sem a designação não têm a exceção [V] |
| `libcore` (luni, libart etc.) | `NOTICE` do libcore: Apache-2.0 (Android e Harmony), ICU, KXML, W3C, fdlibm; sem texto GPL [V] |
| `external/icu` | `MODULE_LICENSE_BSD_LIKE`; `LICENSE` agrega Unicode License V3, ICU License, BSD (cjdict), dicionários Lao/Burmese, libtabe, IPADIC, tzdata (domínio público), GPLv2+/GPLv3+ com exceção Autoconf (scripts de build), MIT, Apache-2.0 [V] |
| `external/bouncycastle` | `MODULE_LICENSE_BSD_LIKE`; `NOTICE` com licença estilo MIT da Legion of the Bouncy Castle [V] |
| `external/okhttp` | `MODULE_LICENSE_APACHE2`; `LICENSE` presente (Apache-2.0 [I]). O repo ainda existe no 16 [V] |
| `external/conscrypt` | `MODULE_LICENSE_APACHE2`, `LICENSE`, `NOTICE`, dir `licenses/` [V] |
| `external/apache-xml` | `MODULE_LICENSE_APACHE2` + `NOTICE` [V] |
| `system/ca-certificates` | `METADATA`: `license_type: BY_EXCEPTION_ONLY`; nota sobre o "Quo Vadis Certificate Holder Agreement" que rege `files/5cf9d536.0`; manda consultar o jurídico antes de depender [V]. Não há NOTICE/MODULE_LICENSE na raiz [V]. Os termos de cada CA raiz são separados [I] |
| `external/roboto-fonts` | `MODULE_LICENSE_APACHE2` e `MODULE_LICENSE_OFL`; `NOTICE` é Apache-2.0 [V] |
| `external/noto-fonts` | `METADATA: license_type NOTICE`; licença por subdiretório, sem LICENSE na raiz [V]. Noto costuma ser SIL OFL 1.1 [I, não verificado por diretório] |

Classpath Exception na prática, para produto fechado que embarca `core-oj.jar` sem modificação:
- O texto permite ligar a biblioteca a "módulos independentes" e distribuir o executável resultante sob termos à escolha, desde que se cumpram os termos de cada módulo ligado; "módulo independente" é o que não deriva da biblioteca [V, resumo do `LICENSE` do libcore].
- Embarcar o jar sem modificação e rodar código próprio e o APK sobre ele é o caso coberto [I]. Obrigações: manter avisos de copyright e o cabeçalho, incluir os textos de licença e NOTICE, e oferecer o fonte do que for GPL [I].
- Se você modificar arquivos do ojluni, o arquivo modificado continua GPLv2 + exceção e o fonte dele deve ser liberado [I]. A exceção vale só para arquivos designados [V].
- Isso vale para o ojluni. Os demais itens da tabela são permissivos, exceto as CAs (BY_EXCEPTION_ONLY) [V].

## 3. Compilar o ART fora do Soong, no macOS

### 3a. `tiann/art-darwin`

| Pergunta | Resposta |
|---|---|
| Build | CMake + Ninja (`cmake -S . -B build/macos -G Ninja`) [V]. Python 3.12+ |
| Repos AOSP | Só `platform/art` (commit `aeeafbd4...`, `android-13.0.0_r84`) e `platform/libcore` (`df86e790...`, sem tag), mais árvores `deps`, `native-extra-selected`, `gtest` [V] |
| Origem das fontes e dos jars | Não vêm de um remoto: chegam como arquivos privados de um "Linux peer" (`incoming/`, códigos de transferência de uso único), verificados por hash; os dados do runtime vêm de `art-core-r84-data-v1.tar.gz` [V]. Ou seja, o repo não é reproduzível só com a internet pública, e a origem do boot classpath não é documentada |
| Apple Silicon | Sim, arm64; macOS deployment target 14.4 e iOS Simulator 17.4 [V] |
| Xcode | README: "Xcode, CMake/Ninja and Python 3.12+ are required"; o alvo Simulator usa o SDK `iphonesimulator`. O alvo macOS poderia usar só CLT [I], não verificado |
| Versão / atividade | Android 13 r84, interpretador apenas, sem JIT; "not ... Android Framework compatibility" [V]. 6 commits entre 2026-11-04 e 2026-11-05; repo criado em 2026-11-30, atualizado em 2026-12-17; Apache-2.0 [V] |

### 3b. Outros projetos

| Projeto | Build | Base / licença | Observação |
|---|---|---|---|
| `android_translation_layer/art_standalone` (GitLab) | Makefile próprio (saída em `out/host/linux-x86/`), depende de `bionic_translation` (Meson), JDK, wolfSSL; "Only self-hosted builds are supported" [V] | Maior parte de `android-6.0.1_r46`, com ART e libcore atualizados depois [V]. Sem LICENSE na raiz do espelho; GitHub API: license null [V]. AUR diz Apache-2.0 (resultado de busca; página bloqueada) [I]. Componentes seguem as licenças originais [I]. ATL em si é GPLv3 (busca) [I] | Linux apenas; ~293 MB no espelho do GitHub [V] |
| `MiloLug/dine-art` | Make (herdado do art_standalone), README fala de iOS mas lista só deps Debian [V] | Código novo MIT; o restante herda [V] | Não confirmei que roda em Apple |
| `gesher-runtime/gesher` | CMake + Ninja + llvm-mingw, build em Linux/WSL, alvo Windows x64; baixa fontes AOSP fixadas e aplica patches; usa o `framework.jar` real com serviços reimplementados no processo [V] | Proprietária, "All Rights Reserved"; versão do Android não declarada [V] | Mesma arquitetura do seu projeto, mas fechado e sem macOS |
| `LineageOS/android_art`, `marvin-art`, `android7bb10` (QNX) | Soong/Make antigos | n/a | Sem relevância para 16 no macOS [I] |

### 3c. Soong e macOS no Android 16

- Doc oficial: "Android OS development on macOS isn't supported as of June 22, 2021 (Android 11)" [V].
- `build/soong/android/arch.go` no `android16-qpr2-release` ainda define `Darwin = newOsType("darwin", Host, false, Arm64, X86_64)` [V]. O Soong ainda sabe o que é darwin, mas a plataforma não builda ali.
- `system/libbase` tem bloco `darwin` (usa `errors_unix.cpp`) [V]. `art/libartbase` tem bloco `darwin` com `enabled: true, // for libdexfile` [V]. `art/runtime/Android.bp` não cita darwin e só lista fontes Linux para host (`*_linux.cc`) [V]. Logo, o `libart` não tem suporte darwin no Soong [I].

### 3d. Clonar só o necessário

| Item | Resposta |
|---|---|
| Possível? | Sim. O `default.xml` do manifest lista cada projeto com `revision="android16-qpr2-release"` por padrão: art, libcore, libnativehelper, system/{libbase,libziparchive,logging}, external/{icu,boringssl,conscrypt,fdlibm,zlib,lz4,zstd,tinyxml2,vixl,expat,googletest} [V]. `git clone --depth 1 -b android16-qpr2-release https://android.googlesource.com/platform/<proj>` [I] |
| Tag | O branch `android16-qpr2-release` existe nos projetos que abri (art, libcore, icu, conscrypt, okhttp, bouncycastle, etc.) [V]. A árvore de `art` em `android-16.0.0_r4` é idêntica à do branch (0570781...) [V]. `r4` = BP4A.251205.006 (QPR2, 2025-12-05) [V/I]. A página de build numbers não faz esse mapeamento explicitamente [V] |
| Tamanho | Não medi. Ordem de grandeza: centenas de MB a ~1-2 GB para todos os projetos com clone raso (`external/icu` e `libcore` dominam por causa de dados e testes) [I]. Referência: o espelho do art_standalone (subconjunto, Android 6 + updates) tem ~293 MB [V] |

## 4. Não verificado

- Termos de uso e exigência de login do ci.android.com; existência do alvo `aosp_cf_arm64_phone` e do `aosp_arm64`; tamanhos dos artefatos.
- Conteúdo interno do `android-all` 16 (se traz `core-oj`/`core-libart`/ICU/conscrypt) e do `layoutlib` 16.x; tamanho do layoutlib.
- Existência e formato do APEX `com.android.art` dentro da imagem `default` 36; versão do ART lá (módulo atualizável).
- Se `module_sdk/art/current/sdk` e `host-exports` contêm algo além de stubs e binários Linux x86_64.
- Texto integral de `android-sdk-arm-dbt-license`; termos individuais das CAs raiz; licença por diretório do Noto; texto exato da Classpath Exception (só resumo).
- Se o alvo macOS do `art-darwin` dispensa Xcode; de onde vêm os arquivos privados do peer.
- Tamanhos reais de clone raso; licença oficial do `art_standalone` (sem LICENSE na raiz).
- Última atividade do `art_standalone` no GitLab (o espelho teve push em 2026-11-25).

## 5. O que isto implica

- Não há fonte pública de `framework.jar` + boot classpath reais de 36 sem Linux, a não ser a imagem do SDK `default` (DEX real, a extrair) ou o `android-all` do Robolectric (.class, redistribuição mais clara).
- O boot classpath de ART precisa de DEX (core-oj, core-libart): a imagem do SDK é a única fonte binária confirmada em DEX; precisa de extração de APEX.
- Para o produto: não redistribuir artefatos do SDK nem da GSI; embarcar o que for compilado do fonte AOSP (Apache/GPL+CPE) com NOTICE. Pedir revisão jurídica das CAs (BY_EXCEPTION_ONLY) e do uso do SDK fora de "compatible implementations".
- O ART 16 não tem caminho Soong para darwin; `art-darwin` (CMake, Android 13) é a única prova pública em Apple Silicon e é interpretador apenas, com fontes não reproduzíveis. Construir um CMake próprio sobre as fontes por tag é o caminho viável.
- Compilar o `core-oj`/`core-libart` a partir do fonte exige javac/d8 (hosts Java), que dispensam Soong [I].

## 6. URLs

- https://github.com/tiann/art-darwin ; https://raw.githubusercontent.com/tiann/art-darwin/main/README.md ; https://raw.githubusercontent.com/tiann/art-darwin/main/docs/SOURCES.md ; https://api.github.com/repos/tiann/art-darwin ; https://api.github.com/repos/tiann/art-darwin/commits
- https://source.android.com/docs/setup/start/requirements ; https://source.android.com/docs/setup/reference/build-numbers ; https://source.android.com/docs/devices/cuttlefish/get-started
- https://developer.android.com/studio/terms ; https://developer.android.com/studio/run/managing-avds ; https://developer.android.com/topic/generic-system-image/releases
- https://dl.google.com/android/repository/sys-img/android/sys-img2-1.xml ; https://dl.google.com/android/repository/sys-img/google_apis/sys-img2-1.xml
- https://repo1.maven.org/maven2/org/robolectric/android-all/ ; .../16-robolectric-13921718-2/ ; .../16-robolectric-13921718/android-all-16-robolectric-13921718.pom ; https://robolectric.org/architecture/ ; https://raw.githubusercontent.com/robolectric/robolectric/master/scripts/build-android.sh
- https://dl.google.com/android/maven2/com/android/tools/layoutlib/layoutlib/maven-metadata.xml ; .../layoutlib/16.2.4/layoutlib-16.2.4.pom ; https://android.googlesource.com/platform/prebuilts/studio/layoutlib/
- https://github.com/google/android-cuttlefish/pull/3362 ; https://github.com/anggrayudi/android-hidden-api/blob/master/docs/BUILD_CUSTOM_ANDROID_JAR_FROM_EMULATOR.md
- https://android.googlesource.com/platform/prebuilts/sdk/+/refs/heads/android16-qpr2-release/ (e `36/`, `36/public/`, `36/system/`)
- https://android.googlesource.com/platform/prebuilts/module_sdk/art/+/refs/heads/android16-qpr2-release/ (e `current/`, `current/sdk/`, `current/host-exports/`)
- https://android.googlesource.com/platform/packages/modules/ArtPrebuilt/+/refs/heads/android16-qpr2-release/ (e `update-art-module-prebuilts.py`)
- https://android.googlesource.com/platform/libcore/+/refs/heads/android16-qpr2-release/ (`LICENSE`, `NOTICE`, `ojluni/src/main/java/java/lang/Object.java`)
- https://android.googlesource.com/platform/external/{icu,bouncycastle,okhttp,conscrypt,apache-xml,roboto-fonts,noto-fonts}/+/refs/heads/android16-qpr2-release/
- https://android.googlesource.com/platform/system/ca-certificates/+/refs/heads/android16-qpr2-release/METADATA
- https://android.googlesource.com/platform/art/+/refs/heads/android16-qpr2-release/ ; .../art/+/refs/tags/android-16.0.0_r4/ ; .../art/+refs ; .../art/+/refs/heads/android16-qpr2-release/runtime/Android.bp ; .../libartbase/Android.bp
- https://android.googlesource.com/platform/build/soong/+/refs/heads/android16-qpr2-release/android/arch.go ; https://android.googlesource.com/platform/system/libbase/+/refs/heads/android16-qpr2-release/Android.bp
- https://android.googlesource.com/platform/manifest/+/refs/heads/android16-qpr2-release/default.xml
- https://gitlab.com/android_translation_layer/art_standalone ; https://gitlab.com/android_translation_layer/art_standalone/-/raw/master/README.md ; https://api.github.com/repos/external-mirrors/android_translation_layer-art_standalone
- https://github.com/gesher-runtime/gesher ; https://github.com/MiloLug/dine-art
