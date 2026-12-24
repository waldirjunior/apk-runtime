# Relatório da frente Loader, Degrau 2

Data: 2026-12-23. `main` em `f5b06c9`.

O `hello-jni` instala e roda no Runtime. O SoLoader 0.12.1, sem alteração, carrega `libhello.so`, `libhello2.so` e `libc++_shared.so` pelo loader próprio, com o executável assinado com hardened runtime. Doze capacidades nativas saem com "ok". Falta uma, os pixels de um `Bitmap`, que está com a frente Shims. O Degrau não está declarado concluído.

## Metas e commits

| Meta | Commit | Estado |
|---|---|---|
| D2.1, loader ELF | `87480e5` | Pronta |
| D2.2, hardened runtime | `87480e5` | Pronta: só a exceção `allow-jit` |
| D2.3, exceção entre bibliotecas | `87480e5` | Pronta |
| D2.5, a parte da JNI | `87480e5` | Pronta |
| D2.6, a `libdl` | `87480e5` | Pronta |
| D2.8, fachada de `/system/lib64` e SoLoader | `4588821` | Pronta |
| `apps/hello-jni`, teste de integração e roteiro | `4588821` | 12 capacidades; falta a do `Bitmap` |
| As 31 bibliotecas do Orca Mobile no Runtime (adianta a D5.3) | `3b59293` | Pronta |

A mesma passagem levou os commits da frente Shims: `6fa869a`, `da0c612`, `2be60cf`, `1c750f3` e `9fdd242`.

## Última verificação completa

Verde, sobre `db1d825`, já com a primeira integração do React Native: `evidencias/degrau-2/bibliotecas-do-orca-verificacao-local.log`. O teste do `hello-jni` não faz parte do `./verificar`, que só roda a integração de Degrau concluído. Rodei-o depois, no conteúdo de `f5b06c9`, e passou sem janela e com a janela de teste. A verificação da primeira passagem está em `evidencias/degrau-2/passagem-1-verificacao-local.log`.

O build do ART da primeira passagem foi reaproveitado. O patch `frameworks/base/0040` tinha entrado à mão na árvore preparada, e atualizei o carimbo dela depois de comparar a pasta com uma recém-preparada, sem diferença. Um build do zero com esse conteúdo ainda não foi feito.

## Decisões, em ADRs propostos

- **0016:** cada biblioteca numa reserva `MAP_JIT` única, com os dados por cima.
- **0017:** a ponte JNI pela NativeBridge do ART, com uma `JNIEnv` e uma `JavaVM` próprias para o app. Pede um patch pequeno no ART.
- **0018:** o app vê `lib<nome>.so`; o Instalador extrai as bibliotecas do APK; `/system/lib64` tem arquivos ELF de fachada.

Outras, sem ADR:

- `host`, `loader` e `shims` saem numa biblioteca só, a `libhost`, pelo crate `nativo`.
- As relocações empacotadas do Android (`DT_ANDROID_RELA`) são atendidas, embora a especificação dissesse para falhar fora de quatro tipos: a `libexpo-modules-v2` as usa.
- O `hello-jni` pedia `__read_chk`, por causa do `_FORTIFY_SOURCE` que o NDK liga por padrão. Corrigido depois deste relatório: os shims atendem a função, e ele é compilado com a opção ([relatório dos shims](relatorio-shims.md)).

## O que não foi verificado

- A conferência manual.
- A rodada sob sandbox (D2.9), por mim. A frente Produto relatou 12 de 12 capacidades sem sandbox, sob App Sandbox e sob o perfil próprio; o registro entra em `main` pela integração dela.
- A assinatura com certificado. A permissão `disable-library-validation` é só da assinatura local, e a ideia de que ela sai com o certificado do produto não foi testada.
- Nas bibliotecas do Orca, o que passa do `JNI_OnLoad` e das chamadas da seção abaixo: JavaScript no Hermes, telas, câmera e leitura de código.
- O custo da ponte por chamada e a memória do código carregado, que é privada do processo.
- Descarregar uma biblioteca pela coleta do carregador de classes. O `dlclose` foi testado sem a VM.
- Os commits do meio da passagem, um a um. O `9fdd242` só liga com os seguintes.

## As bibliotecas do Orca Mobile no Runtime

As 31 bibliotecas arm64 do APK oficial `android-v0.0.78` carregam num processo do Runtime, uma por uma, com o `JNI_OnLoad` nas 16 que o têm. O processo tem hardened runtime e roda com o CheckJNI do ART ligado. Nada precisou de correção no loader nem na ponte. O teste é `scripts/teste_bibliotecas_do_orca.py`.

Uma sonda que não ficou no repositório chamou funções nativas do app, também com o CheckJNI:

| Biblioteca | Chamada | Resultado |
|---|---|---|
| `libzstd-kmp.so` | comprimir e descomprimir 200.000 bytes | volta igual |
| `libreactnative.so` | `WritableNativeMap` com texto, números, booleano e nulo | valores certos, com acento e emoji |
| `libreactnative.so` | escrever num mapa já consumido | a exceção C++ chega ao Java como `ObjectAlreadyConsumedException` |
| `libreactnative.so` | largura de um nó do Yoga | valor certo |
| `libhermestooling.so` | `HermesInstance.initHybrid` | cria o objeto; nenhum JavaScript rodou |

Nela, o SoLoader do app iniciou com um `Context` mínimo e chamou o `JNI_OnLoad` das bibliotecas fundidas do React Native.

Só com o SoLoader do app, sem nada carregado antes, também carregam `fbjni`, `reactnative`, `hermesvm`, `expo-modules-core`, `worklets`, `reanimated` e `appmodules`.

## O que o Orca Mobile vai pedir (Degrau 5)

Abri o APK oficial pelo `apk-runtime executar`, sem janela e sem alteração, com o pacote de `f5b06c9`. O `Application` e a `MainActivity` iniciam, e o React Native começa a criar a `ReactInstance`. O log não tem falha de carga de biblioteca nativa.

**Onde ele para.** O `expo-task-manager` chama `getApplicationInfo` com `GET_META_DATA` e lê um `metaData` nulo, o que encerra o app com `NullPointerException`. O `ServicoDePacotes` ainda não preenche esse campo; os valores estão no manifesto. É o primeiro item do Degrau 5.

Serviços pedidos e não registrados até ali, todos sem parar o app: `platform_compat`, `network_management`, `connectivity`, `netstats`, `content_capture`, `accessibility`, `voiceinteraction`, `autofill`, `sensitive_content_protection_service` e `graphicsstats`. O `connectivity` deve pesar depois, porque o app usa rede para parear. Desses, só o `voiceinteraction` não está na lista da frente React Native.

O que a prova mostra sobre a parte nativa:

- **De onde as bibliotecas vêm.** O SoLoader do app procura primeiro na pasta extraída, `lib/arm64`, e a encontra. A segunda fonte dele é dentro do APK (`base.apk!/lib/arm64-v8a/`), que o Android aceita e o nosso loader recusa com "not found". O app só chega nela se a pasta extraída falhar.
- **Quem carrega sem o SoLoader.** `zstd-kmp`, `libsodium`, `rnscreens` e `react_codegen_rnscreens` vão por `System.loadLibrary`, cada uma na primeira vez que o app usa a classe dela. A `expo-modules-v2` vai por `ExpoModulesV2.load()`.
- **Câmera e leitura de código.** `barhopper_v3` e `image_processing_util_jni` só são pedidas pelas classes da câmera. Elas e a `surface_util_jni` carregam, mas as funções de `ANativeWindow` que duas delas usam falham de propósito, com erro e log.
- **O que pode aparecer depois.** A prova chega ao `JNI_OnLoad` e às chamadas da tabela acima. O pacote JavaScript do Orca no Hermes, o Fabric e o Reanimated com telas ainda não rodaram neste app; o template do React Native já roda com o Hermes e o Fabric.

## O que as próximas etapas precisam saber

1. A frente React Native abriu o template sem mudar o loader nem os shims.
2. O NDK liga `_FORTIFY_SOURCE=2`, e um app pode pedir funções `_chk` fora da lista do Orca. O carregamento falha com o nome delas.
3. Relocações `DT_RELR` são recusadas. O NDK as gera quando a API mínima do app é alta; o React Native 0.88 usa a 24.
4. O mapa de bibliotecas fundidas do SoLoader (`OpenSourceMergedSoMapping`) funciona. Pedir `jsinspector` ou `mapbufferjni` por ele falha com `UnsatisfiedLinkError`, porque as bibliotecas não registram os métodos deles.
5. As cores no `Bitmap` dependem da passagem 2 da frente Shims.
6. O fbjni cria uma thread que não é daemon (`HybridData DestructorThread`). Um programa de teste que carrega o React Native só termina com `System.exit`.
7. Biblioteca que falha ao carregar faz o SoLoader extrair tudo de novo para a pasta de dados e tentar mais vezes. O motivo está na primeira mensagem de `dlopen failed` do log.

## Textos para o coordenador

- `docs/roadmap/README.md`: o Degrau 2 passa a "Em andamento".
- `docs/arquitetura.md`, tabela da Instalação: `lib/` passa a `lib/arm64/`. Lista de crates: entra o `nativo`.
- ADR 0012, seção "Nome das bibliotecas": a escolha que ele deixou para o Degrau 2 está no ADR 0018.
