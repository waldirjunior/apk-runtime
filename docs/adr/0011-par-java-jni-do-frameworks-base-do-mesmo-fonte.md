---
status: accepted
---

# O par Java e JNI do frameworks/base vem do mesmo fonte

Todo código nativo do `frameworks/base` que o Runtime compila (`core/jni`, `libs/androidfw` e, quando a parte gráfica começar, `libs/hwui`) sai da mesma versão do Java do framework. Hoje o Java é o do `android-all` do lançamento do Android 16 ([ADR 0006](0006-origem-do-framework.md)), e o `frameworks/base` é o da tag `android-16.0.0_r1`; o ART, o libcore e os demais projetos seguem em `android-16.0.0_r4`. Decidido pelo coordenador em 2026-12-19, na meta B.2 do [Degrau B](../roadmap/degrau-b-framework-sem-janela.md); Aceito pelo dono do projeto em 2026-12-19, no fechamento do Degrau B.

## O que mostrou

O JNI é o par do Java: cada nativo registrado precisa existir na classe com a mesma assinatura, e cada campo ou método Java que o nativo procura também. Com as 11 fontes de `core/jni` da B.2 do r4, o `JNI_OnLoad` abortava no registro do `ApkAssets`, que procura `ApkAssets.getFlagValuesForNative`, ausente no framework do `android-all`. Comparadas as fontes de cada tag com as classes do framework: r1 sem diferença; r3, 4; r4, 5 (o método do `ApkAssets`, `AssetManager.nativeSetConfiguration` com um parâmetro a mais e o retorno `setFields`, `XmlBlock.nativeGetFlagInfo` e o construtor de `XmlBlock$FlagInfo`). O r1 é `BP2A.250605.031`, com o patch de segurança de 2025-06-05, o mesmo do `android-all` (`BLR2.250402.052`).

## Como é conferido

`scripts/teste_nativos_do_framework.py`, na verificação local, lê as fontes de JNI do `libandroid_runtime` (as de `core/jni` em `compilacao/fontes-do-core-jni.txt` e as de `glue/jni`) e confere, contra as classes do framework convertido e do boot classpath, cada entrada de `JNINativeMethod` e cada procura `Get*MethodID`/`Get*FieldID`. Exige a lista exata de `tests/degrau-b-framework-sem-janela/jni-sem-par.txt` (hoje uma linha, de código só do Windows). Conferido que o teste acusa as 5 diferenças do r4.

## Considered Options

- **Patches no JNI do r4 para o Java do lançamento:** recusado. Um patch por diferença, 5 só nas fontes da B.2, e mais a cada fonte nova; adaptar código novo a Java velho, sem nenhum dos dois lados ser o original.
- **Tudo no lançamento (ART e libcore no r1 também):** recusado aqui. O Degrau 0 portou o ART e o libcore do r4, com 42 patches; voltar perde as correções do r4 e refaz o porte. O ADR 0006 já aceita o framework do lançamento sobre o boot classpath do r4, e a B.1 conferiu essa fronteira.
- **Tudo no r4, trocando a origem do framework:** não há `android-all` do r4; seria compilar o framework, o que o ADR 0006 deixa para a distribuição.

## Consequences

- Trocar a origem ou a versão do framework é trocar também a tag do `frameworks/base`, e o teste do par diz se ficou certo.
- Os projetos que compilam junto com o `libhwui` seguem a tag dele, `android-16.0.0_r1`, a do lançamento em que as APIs entre eles foram fechadas: `external/skia`, `frameworks/minikin`, `external/harfbuzz_ng`, `external/webp`, `external/wuffs-mirror-release-c`, `external/vulkan-headers`, os cabeçalhos de `frameworks/av` e de `hardware/libhardware` (base da pilha gráfica, Degrau B, 2026-12-19). Nos três primeiros as tags r1 e r4 diferem. O crate em Rust do minikin compila com o `cxx` do crates.io (1.0.206, travado em `compilacao/rust/minikin/Cargo.lock`), não com o do `external/rust/crates/cxx` do AOSP, que não é baixado; os dois lados da ponte saem do mesmo `cxx`, e o código gerado não cruza versões. O `frameworks/native` segue no r4, onde já estava pelo binder; o `libhwui` usa dele só cabeçalhos e o `libui-types`, e uma diferença de API entre o r4 e o r1 aparece na compilação.
- O `frameworks/base` tem tag própria em `fontes.json`; os demais projetos do AOSP seguem a tag do ART.
