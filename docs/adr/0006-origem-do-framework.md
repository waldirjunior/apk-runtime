---
status: accepted
---

# Framework do `android-all` do Robolectric e boot classpath compilado do fonte

Aceito pelo dono do projeto em 2026-12-18, no portão P1. Para desenvolver, o `framework.jar` do Runtime vem do `android-all` do Robolectric para o Android 16 (`org.robolectric:android-all:16-robolectric-13921718-2`, SHA-256 em `fontes.json`), convertido para DEX com o `d8` do SDK; o boot classpath do ART (`core-oj`, `core-libart`, OkHttp, Bouncy Castle, apache-xml) é compilado do fonte do AOSP no Degrau 0 (D0.3b), porque o `android-all` não traz a biblioteca de classes Java. Nada do pacote é redistribuído no produto até decisão explícita sobre isso.

## O que o `android-all` contém

Conferido em P.5 (`evidencias/preparacao/android-all/`):

- 57.664 classes, todas convertidas para DEX pelo `d8` 8.10.9 com `--min-api 36`, sem erro nem aviso: 11 arquivos DEX versão 039. Uma amostra com `android.os`, `dalvik.system`, `libcore.io` e as `java.lang.*` do `core-libart` também converte sozinha.
- Não traz o `core-oj`: faltam `java.lang.Object`, `java.util.*`, `sun.*` e todo o `libcore/ojluni`. As únicas 26 classes `java.*` são as próprias do Android que ficam no `core-libart` (`java.lang.Daemons`, `DexCache`, `VMClassLoader`, `StringFactory`, `java.lang.invoke.*VarHandle`). No Robolectric o `java.*` vem do JDK do hospedeiro.
- Traz parte do `core-libart` (`libcore.*`, `dalvik.*`), ICU4J com 6.487 arquivos de dados do ICU, Conscrypt e OkHttp com os pacotes renomeados do Android, Bouncy Castle renomeado para uso interno do framework (`com.android.internal.org.bouncycastle`), `com.android.server.*` (o `services.jar`, quase 10 mil classes) e Kotlin embutido em `com.android.server.permission.jarjar`. Faltam o Bouncy Castle do boot classpath (`com.android.org.bouncycastle`) e o apache-xml.
- Não é a variante instrumentada: nenhuma classe referencia o Robolectric. A instrumentada é outro artefato (`android-all-instrumented`).
- Traz `libandroid_runtime` pré-compilada para Linux (x86_64 e arm64), Windows (x86_64) e macOS (x86_64 e arm64). A de macOS arm64 é um Mach-O que liga contra AppKit e CoreFoundation e exporta `JNI_OnLoad`; é o runtime nativo de gráficos do Robolectric.
- O `build.prop` diz `BLR2.250402.052`, patch de segurança 2025-06-05: é o Android 16 do lançamento, não o QPR2 (`BP4A.251205.006`) dos fontes do ART em P.6. Não há `android-all` de QPR2 no Maven Central; as versões 16 publicadas são `13785805`, `13921718` e `13921718-2`.
- O `-sources.jar` publicado tem 319 bytes e está vazio: o pacote não traz fonte.

## Licença de cada peça

Licença pela origem do código no AOSP. As marcadas com [I] são inferidas do projeto de origem e não foram conferidas no texto de cada arquivo.

| Peça | Origem | Licença | Redistribuir |
|---|---|---|---|
| `android.*`, `com.android.internal.*`, `com.android.server.*` | `frameworks/base` | Apache-2.0 | Compilado do fonte: sim, com NOTICE. O jar do Robolectric: o POM declara Apache-2.0 e afirma que binário compilado do fonte pode ser distribuído; falta decidir se basta |
| `libcore.*`, `dalvik.*`, `java.*` do `core-libart` | `libcore` (fora do ojluni) | Apache-2.0 (`NOTICE` do libcore) | Sim, com NOTICE |
| `core-oj` (`java.*`, `javax.*`, `sun.*` do OpenJDK) | `libcore/ojluni` | GPLv2 com Classpath Exception nos arquivos designados | Sim, pela exceção do [ADR 0002](0002-zero-gpl-no-runtime.md), com oferta do fonte |
| ICU4J e dados do ICU | `external/icu` | Unicode-3.0, ICU e BSD | Sim, com os avisos; Unicode-3.0 aceita no portão P1 |
| Conscrypt | `external/conscrypt` | Apache-2.0 | Sim, com NOTICE |
| OkHttp | `external/okhttp` | Apache-2.0 [I] | Sim, com NOTICE |
| Bouncy Castle | `external/bouncycastle` | Licença da Bouncy Castle, estilo MIT | Sim, com o aviso |
| apache-xml | `external/apache-xml` | Apache-2.0 | Sim, com NOTICE |
| Kotlin embutido, Error Prone annotations, Apache Commons, TagSoup, org.json | Dependências do framework | Apache-2.0 [I] | Sim, com NOTICE |
| `org.tukaani.xz`, `org.brotli` | Dependências do framework | Domínio público e MIT [I] | Sim |
| `libandroid_runtime` nativa | `frameworks/base` e `libhwui` com Skia estático | Apache-2.0 e BSD-3-Clause [I] | Não usar a do jar no produto |

## Considered Options

- **Imagem do SDK, variante AOSP, API 36**: rejeitada. Traz o boot classpath em DEX, mas a licença do SDK limita o uso a desenvolver apps compatíveis e proíbe redistribuir.
- **`android-all` também para o boot classpath**: impossível; o pacote não traz o `core-oj`.
- **Compilar o framework do fonte já**: o `frameworks/base` não compila fora do sistema de build do AOSP, e o AOSP não compila no macOS. Fica como o caminho para a distribuição, com um build em Linux feito uma vez (risco previsto na preparação).
- **Alinhar o ART e o libcore à versão do `android-all`**: clonar `art` e `libcore` na tag do lançamento do Android 16 em vez do `android16-qpr2-release`. Elimina a diferença de versão entre framework e boot classpath, ao custo de perder as correções do QPR2 no ART. Não adotada nesta proposta porque a preparação fixa o QPR2; fica como alternativa se o Degrau B achar incompatibilidade.

## Consequences

- O framework do lançamento do Android 16 roda sobre ART e libcore do QPR2. APIs internas entre framework e libcore (`@CorePlatformApi`, `@IntraCoreApi`) podem divergir entre as duas versões; o Degrau B é onde isso aparece.
- O `android-all` traz cópias de classes do `core-libart` (`libcore.*`, `dalvik.*`, `java.lang.*`). Ao montar o boot classpath, essas cópias saem do framework convertido e valem as compiladas do fonte, senão haveria duas definições da mesma classe.
- O `services.jar` embutido (`com.android.server.*`) é referência de leitura para os serviços falsos, não código a carregar.
- A `libandroid_runtime` de macOS arm64 que vem no jar é um ponto de comparação para o Degrau 1 (desenho com `libhwui` de host), não peça do Runtime.
