# Inventário do Degrau B: métodos nativos, serviços, APK e referências

Data: 2026-12-19. Feito depois da meta B.1 do [Degrau B](../roadmap/degrau-b-framework-sem-janela.md), para deixar as metas B.2 a B.8 estimáveis. Lê o framework convertido na B.1 (`saida/art/framework/classes.jar`, do `android-all` do [ADR 0006](../adr/0006-origem-do-framework.md)) e o `frameworks/base` do AOSP na tag `android-16.0.0_r4` (commit `45034f0663f9`), baixado em modo esparso para este inventário.

**Nota de 2026-12-19, meta B.2.** Este inventário leu o `frameworks/base` do r4 (commit `45034f0663f9`). Na B.2 o JNI do r4 se mostrou incompatível com o Java do framework do `android-all`, e o projeto passou a usar o `frameworks/base` da tag `android-16.0.0_r1`, o mesmo lançamento ([ADR 0011](../adr/0011-par-java-jni-do-frameworks-base-do-mesmo-fonte.md), proposto); a cópia do r4 saiu de `fontes/aosp/`. Os números abaixo são os do r4. Refeito sobre o r1, o script dá ([`evidencias/degrau-b/inventario/nativos.txt`](../../evidencias/degrau-b/inventario/nativos.txt)): 27 fontes no `libandroid_runtime` e 148 no `libhwui` para o darwin; 1.189 dos 5.214 métodos nativos em classes atendidas no macOS; no r1, `CursorWindow` e as classes de SQLite também ficam só no Linux; no caminho, 49 classes atendidas no macOS (449 métodos), 4 só no Linux (Binder, Parcel, MessageQueue e `SQLiteGlobal`, 32 métodos) e as mesmas 40 fora da biblioteca; o `libandroid_runtime` de hospedeiro do r1 liga 34 módulos estáticos (sem o Perfetto e o SQLite do r4). O resto do inventário não muda.

Legenda: **[F]** fato conferido no código baixado, em arquivo ou em experimento neste MacBook, com a referência; **[V]** visto rodando no ART do macOS; **[L]** leitura de código, não executado; **[E]** estimativa ou julgamento. Nada de B.2 em diante foi implementado.

## Resumo

- **[F]** O framework declara 5.214 métodos nativos em 392 classes. A biblioteca de runtime de hospedeiro do AOSP (`libandroid_runtime` de hospedeiro mais o `libhwui` de hospedeiro) atende no macOS as classes de 1.265 deles: 33 fontes no núcleo e 149 no `libhwui`, lidos dos `Android.bp` pelo `blueprint.py` do projeto. Binder, Parcel, MessageQueue e FileObserver ela só atende no Linux.
- **[L]** O caminho de `ActivityThread.main` até uma Activity em `onResume`, lido por alcance estático a partir de 140 métodos de entrada, chega a 93 classes do framework com métodos nativos: 50 atendidas pela biblioteca de hospedeiro no macOS (450 métodos), 3 só no Linux (Binder, Parcel e MessageQueue, 31 métodos) e 40 fora dela (119 métodos: `Process`, `Trace` e o Perfetto, `GraphicsEnvironment`, `BinderInternal`, `ClassLoaderFactory`, `DisplayEventReceiver`, `SurfaceControl`, entrada de eventos).
- **[V]** Inicializar `ActivityThread` hoje para no primeiro nativo: `android.os.Build.<clinit>` chama `SystemProperties.native_get` e recebe `UnsatisfiedLinkError`.
- **[L]** Construir qualquer `View` chama `RenderNode.nCreate`, e `TextView` chama os nativos de `Paint`, `Typeface` e texto. Inflar o layout do app do Degrau (texto, botão, campo) exige o `libhwui` de hospedeiro com Skia em CPU, o minikin, o HarfBuzz, o FreeType e as fontes, que o plano punha no Degrau 1. É o maior risco do Degrau e muda o que cabe nele.
- **[F]** O AOSP compila essa biblioteca para macOS arm64: o `android-all` traz a `libandroid_runtime.dylib` arm64 que o build do AOSP gerou (só leitura: 80 funções de registro de JNI no `nm`, ligada só à `libSystem`, AppKit, CoreServices e CoreFoundation). Pelo CMake do projeto ela ainda não foi tentada; faltam **[E]** cerca de 17 projetos do AOSP e geradores de código (AIDL em C++, `aconfig` em C++, `sysprop`).
- **[L]** Os serviços falsos entram sem binder entre processos e sem substituir classe do framework: o `ServiceManager` do framework pede o serviço de contexto a um nativo (`BinderInternal.getContextObject`), que o Runtime implementa devolvendo um `IServiceManager` Java próprio; cada `Stub.asInterface` acha a implementação local por `queryLocalInterface` e chama direto, sem `Parcel`.
- **[F]** O APK do app do Degrau pode ser compilado com o que já está nesta máquina: o Gradle 9.9.4 com o plugin Kotlin 2.5.0 que o projeto já usa, e o `aapt2`, o `d8`, o `zipalign` e o `apksigner` do build-tools 36.0.0. O plugin do Android para Gradle baixaria mais, mas vai ser preciso no Degrau 3.
- **[E]** B.2 a B.8 somam de 27 a 44 dias de trabalho sem a pilha gráfica, e de 35 a 59 com ela, contra 4 semanas de prazo (20 dias úteis) e critério de parada em 8 (40). As decisões que isso pede estão no fim.

## Método

- **Métodos nativos declarados [F].** Cada classe do framework convertido é lida (`compilacao/ferramentas/arquivo_de_classe.py`) e os métodos com `ACC_NATIVE` são contados.
- **O que a biblioteca de hospedeiro atende [F].** Os fontes do `libandroid_runtime` e do `libhwui` para o hospedeiro darwin saem dos `Android.bp` de `core/jni` e `libs/hwui` pelo `blueprint.py` do projeto, o mesmo do build do ART ([ADR 0007](../adr/0007-build-do-art-fora-do-soong.md)), com os módulos de `defaults` de projetos não baixados vazios. Uma classe do framework com método nativo conta como atendida quando o nome dela aparece como texto num desses fontes, que é o nome que a função de registro passa ao JNI. É por classe: uma classe atendida pode ter nativo que a biblioteca não registra.
- **O caminho até `onResume` [L].** Alcance estático por chamada direta, a partir de 140 métodos de entrada em 25 classes (o `ActivityThread`, o `LoadedApk`, o `ContextImpl`, a `Instrumentation`, a `Activity`, o `PhoneWindow`, o `LayoutInflater`, as Views do layout do app, o `SharedPreferencesImpl`, os `Resources`, o `WindowManagerGlobal`, o `ViewRootImpl`, o `Looper` e o `Handler`). Cada chamada segue para o método que a resolução da JVM acha pelo tipo declarado, sem expandir para as sobrescritas; o inicializador estático entra quando a classe é instanciada ou tem membro estático usado. Sobra o que fica em ramo que não roda, e falta o que só se alcança por sobrescrita, reflexão ou retorno de chamada. Script em `tests/degrau-b-framework-sem-janela/inventario_nativos.py` (por `inventario-nativos.sh`), saída completa, com a lista de entradas e a tabela por classe, em [`evidencias/degrau-b/inventario/nativos.txt`](../../evidencias/degrau-b/inventario/nativos.txt).
- **Serviços [L].** Leitura do `frameworks/base` baixado: `ActivityThread`, `ContextImpl`, `ActivityClient`, `WindowManagerGlobal`, `ViewRootImpl`, `DisplayManagerGlobal`, `ServiceManager`. Nenhum serviço foi visto rodando: a B.1 para antes do primeiro.
- **Ravenwood [F]**, lido em `frameworks/base/ravenwood` e nos arquivos `*_ravenwood.java` do `core/java`. **Layoutlib e Robolectric [L]**, de conhecimento prévio, sem baixar nem ler o código nesta meta.

## Métodos nativos (B.2)

### O que o caminho pede

Do alcance estático (**[L]**, números **[F]** do script):

| Situação | Classes | Métodos alcançados | Quais |
|---|---|---|---|
| Atendida pela biblioteca de hospedeiro no macOS | 50 | 450 | `SystemProperties`, `SystemClock`, `Log`, `EventLog`, `AssetManager`, `ApkAssets`, `XmlBlock`, `StringBlock`, `StrictJarFile`, `MotionEvent`, `Surface`, `VirtualRefBasePtr`, `SQLiteGlobal`; no `libhwui`: `RenderNode`, `Paint`, `Typeface`, `Canvas`, `Bitmap`, `Matrix`, `Path`, `HardwareRenderer`, `fonts.Font` e `FontFamily`, `text.LineBreaker`, `MeasuredText`, `TextRunShaper`, `VectorDrawable`, `PathParser` e afins |
| Só no Linux | 3 | 31 | `Binder` (10), `Parcel` (16), `MessageQueue` (5) |
| Fora da biblioteca de hospedeiro | 40 | 119 | `Process` (3), `Trace` (11) e 15 classes do Perfetto (`PerfettoTrace*`, `tracing.perfetto.*`, 44 métodos), `GraphicsEnvironment` (9), `BinderInternal.getContextObject`, `ServiceManagerProxy.getNativeServiceManager`, `ClassLoaderFactory.createClassloaderNamespace`, `ApplicationSharedMemory` (2), `DisplayManagerGlobal`, `DisplayEventReceiver` (2), `SurfaceControl` (15), `SurfaceSession`, `BLASTBufferQueue` (9), `OverlayProperties` (4), `InputChannel`, `InputEventReceiver`, `InputEventSender`, `InputQueue`, `Debug` (2), `IncrementalManager` (2), `MemoryIntArray` (2), `StatsLog`, `NetworkUtils`, `VerityUtils`, `OverlayConfig`, `ResourceTimer`, `Activity.getDlWarning`, `ActivityThread.nInitZygoteChildHeapProfiling` |
| Do boot classpath | 51 | 247 | `java.*`, `dalvik.*`, `libcore.*`, ICU, `sun.nio.ch`: nativas do libcore e do ART, já compiladas no Degrau 0 |

O que isso diz, por grupo:

- **Visto rodando [V]:** só `SystemProperties.native_get`, no inicializador de `android.os.Build`, que o de `ActivityThread` usa.
- **Propriedades do sistema [L]:** `SystemProperties` do hospedeiro lê e grava propriedades na memória do processo (o `libbase` de hospedeiro); o Runtime precisa preencher os `ro.build.*`, `ro.product.*` e afins que o `Build` lê, a partir de um arquivo próprio. O Ravenwood faz isso com `ravenwood/texts/ravenwood-build.prop` **[F]**.
- **Binder, Parcel e MessageQueue [L]:** no Linux vêm do `libbinder` e do `Looper` do `libutils`, que usa epoll. No macOS são código do Runtime: o `Binder` só dentro do processo (um objeto de posse para `getNativeBBinderHolder`, identidade de chamada fixa para `getCallingUid`, `clearCallingIdentity` e afins); a `MessageQueue` com espera e acordar sobre uma primitiva do hospedeiro, e a espera por descritor de arquivo (`nativeSetFileDescriptorEvents`) sobre kqueue, na camada de hospedeiro. O Ravenwood implementa os nativos da `MessageQueue` em Java (`core/java/android/os/MessageQueue_ravenwood.java`) **[F]**, por reescrita de bytecode que o ART não tem; aqui seriam nativos registrados por JNI, sem tocar na classe. O `Parcel` (56 nativos) é um buffer com o formato do Android e uma tabela de objetos binder locais.
- **Fora da biblioteca de hospedeiro [L]:** `Trace` e Perfetto com o rastreamento desligado (o comportamento de um aparelho sem rastreador conectado, não uma resposta falsa); `Process` (`setArgV0`, grupo de processo, sinal) sobre a camada de hospedeiro; `GraphicsEnvironment` e `ClassLoaderFactory` com o que o Runtime realmente faz (sem drivers de GPU por app; o espaço de nomes de bibliotecas nativas é o do loader do Degrau 2); `BinderInternal.getContextObject` devolvendo o registro de serviços da B.3. `DisplayEventReceiver`, `SurfaceControl`, `BLASTBufferQueue` e a entrada de eventos aparecem pelo `ViewRootImpl`, criado depois de `onResume` (`handleResumeActivity` chama `WindowManagerGlobal.addView`); sem janela, o mínimo é o `ViewRootImpl` não derrubar o processo, e o resto é do Degrau 1.
- **Gráficos [L]:** `View.<init>` cria o `RenderNode` (`nCreate`), `TextView` cria `TextPaint` (`Paint.nInit`) e mede texto (`MeasuredText`, `LineBreaker`), e o `Typeface` carrega o mapa de fontes do sistema em `handleBindApplication` (`Typeface.loadPreinstalledSystemFontMap`, a partir de `/system/etc/fonts.xml` e dos arquivos de fonte). O `android-all` não traz nenhum arquivo de fonte **[F]**. Sem o `libhwui`, não há `onCreate` com o layout inflado.

### O que a biblioteca de hospedeiro cobre

- **[F]** `core/jni/Android.bp` define o `libandroid_runtime` com `host_supported`: no hospedeiro, as fontes comuns (33 no darwin, entre elas `SystemProperties`, `SystemClock`, `Log`, `EventLog`, `AssetManager`, `ApkAssets`, `XmlBlock`, `StringBlock`, `StrictJarFile`, `Hyphenator`, as classes de evento de entrada e as de SQLite) mais `platform/host/HostRuntime.cpp` e `native_window_jni.cpp`. `MessageQueue`, `Parcel`, `Binder`, `FileObserver` e o canal de entrada ficam na seção `host_linux`. Há também `libandroid_runtime_ravenwood`, a mesma lista ligada às bibliotecas dinâmicas.
- **[F]** `HostRuntime.cpp` tem o `JNI_OnLoad`: lê de `System.getProperty` a lista de classes a registrar (`core_native_classes`), procura cada uma no mapa dela (31 classes, 4 só no Linux) e chama o registro do `libhwui` (`register_android_graphics_classes` em `libs/hwui/apex/LayoutlibLoader.cpp`, 51 classes, lista em `graphics_native_classes`). Também carrega os dados do ICU de `ro.icu.data.path` ou `icu.data.path`, define o idioma padrão do ICU e põe o pipeline do `libhwui` em Skia na CPU (`RenderPipelineType::SkiaCpu`).
- **[F]** O `libandroid_runtime` de hospedeiro liga estáticos 38 módulos. Pelo nome de cada módulo, **[E]** cerca de 17 projetos que o projeto não tem: `libhwui` e `libhostgraphics` (`frameworks/base/libs`), `libskia` (`external/skia`), `libminikin` (`frameworks/minikin`), `libft2`, `libharfbuzz_ng`, `libpng`, `libjpeg` e os codificadores do UltraHDR, `libwebp-*`, `libsqlite`, `libdng_sdk`, `libpiex`, `libimage_io`, `libwuffs_mirror_release_c`, `libperfetto_c` e `libtracing_perfetto`, `libinput` e `libui-types` (`frameworks/native`), `libincfs-utils` (pelo `libandroidfw`), `server_configurable_flags`. Do que o projeto já tem: `libbase`, `libcutils`, `libutils`, `liblog`, `libz`, `libziparchive`, o ICU. O `libandroidfw` de hospedeiro sozinho pede só `libpng`, `libincfs-utils`, `libandroidfw_pathutils` e as flags do `aconfig` além do que já existe.

### O que ela supõe da JVM de desktop e não vale no ART

- **[F]** Liga o `libnativehelper_jvm` (`frameworks/base/libs/nativehelper_jvm`), que lê `java.io.FileDescriptor.fd` e os campos `address`, `limit` e `position` de `java.nio.Buffer` do OpenJDK e aborta se não achar; no libcore do Android o campo do descritor é outro. No ART, o certo é o `libnativehelper` do próprio ART, já compilado no Degrau 0.
- **[F]** Registra `libcore.util.NativeAllocationRegistry.applyFreeFunction`, que no ART já vem do libcore.
- **[F]** Liga o ICU estático e carrega os dados por `udata_setCommonData`. No processo do Runtime o ICU já está carregado pelo libcore; duas cópias são o problema da "libicuuc has already been initialized" que a D0.7 resolveu. O certo é ligar o `libicuuc` e o `libicui18n` dinâmicos do build, como o `libandroid_runtime_ravenwood` faz com o `libicu`.
- **[F]** Lê a configuração por `System.getProperty` (`core_native_classes`, `graphics_native_classes`, `method_binding_format`, `icu.data.path`, `use_base_native_hostruntime`). Funciona no ART, mas é a interface do layoutlib e do Robolectric; no Runtime o registro pode ser chamado direto, sem propriedade.
- **[F]** `method_binding_format` renomeia os nativos no registro (o layoutlib usa isso com bytecode reescrito); no ART, sem reescrita, fica vazio.
- **[L]** Não há suposição sobre o formato do objeto Java fora do `libnativehelper_jvm`: o resto usa JNI comum.

### Compila para macOS arm64 pelo CMake do projeto?

- **[F]** O AOSP compila: o `android-all` traz `native/mac/aarch64/libandroid_runtime.dylib` (Mach-O arm64, 18 MB, 80 funções `register_android_*` no `nm`), gerada pelo Soong para `darwin` (`dist` em `layoutlib_native/darwin`). Fica só como comparação ([ADR 0006](../adr/0006-origem-do-framework.md)).
- **[F]** O `blueprint.py` do projeto lê `core/jni/Android.bp`, `libs/hwui/Android.bp` e `libs/androidfw/Android.bp` sem erro e tira as fontes para o darwin, desde que os `defaults` de projetos não baixados existam.
- **[L]** O que falta além de baixar os projetos: o tipo de módulo `soong_config_module_type` (`cc_defaults_for_libandroid_runtime`), gerar o C++ do AIDL `:deviceproductinfoconstants_aidl` (o `aidl` do build-tools 36.0.0 tem `--lang=cpp` **[F]**), as flags do `aconfig` em C++ (`android.content.res.flags-aconfig-cc-host-ro`, que o `aconfig.py` do projeto já gera para o ART), o `sysprop` do `libhwui` (`HWUIProperties.sysprop`), e o build do Skia, cujo `Android.bp` é gerado pelo `gn` do próprio Skia e lista milhares de fontes.
- **[E]** O caminho mais curto para a B.2 é em duas partes: primeiro o núcleo sem gráficos (`libandroidfw` e as fontes de `core/jni` do caminho, ligados ao `libnativehelper` e ao ICU do ART, mais os nativos próprios de Binder, Parcel, MessageQueue, Process e Trace), que leva o app até `Application.onCreate`; depois o `libhwui` de hospedeiro com o Skia, para o layout.

## Serviços (B.3, B.5, B.6, B.8)

### Como o framework chega aos serviços

**[L]** `ServiceManager.getService(nome)` pergunta a um `IServiceManager` que o framework obtém de `BinderInternal.getContextObject()`, nativo (`android_util_Binder.cpp`, só Linux). Cada gerente faz `IXxx.Stub.asInterface(binder)`, que chama `binder.queryLocalInterface(descritor)`: se o binder é um `Stub` no mesmo processo, volta a própria implementação, e as chamadas são de método Java, sem `Parcel` nem `transact`. Daí o desenho da B.3: o nativo `getContextObject` do Runtime devolve um `IServiceManager.Stub` Java próprio, que guarda os serviços falsos (cada um um `Stub` da interface AIDL real), e o framework fica como está. O que precisa de `Parcel` mesmo assim é o que o próprio framework empacota (cópia de `Bundle`, alguns parcelables); por isso o `Parcel` entra na B.2.

### Primeira lista

Tudo **[L]**: lido no código, nenhum visto rodando. A meta indica onde o serviço é preciso pela primeira vez.

| Serviço (nome no `ServiceManager`) | Interface | Onde o caminho pede | O que precisa responder | Meta |
|---|---|---|---|---|
| `activity` | `IActivityManager` | `ActivityThread.attach` | `attachApplication(IApplicationThread, startSeq)`, que deve chamar de volta `bindApplication` com `ApplicationInfo`, `Configuration`, `CompatibilityInfo` e as flags de compatibilidade; depois, conforme o app, `checkPermission`, `getContentProvider` | B.5 |
| `activity_task` | `IActivityTaskManager` | `ActivityClient` (`getActivityClientController`) e o início da Activity | entregar a `ClientTransaction` com `LaunchActivityItem` e `ResumeActivityItem` ao `ApplicationThread.scheduleTransaction`; `getActivityClientController` | B.6 |
| (do anterior) | `IActivityClientController` | `ActivityClient` em `handleLaunchActivity`, `handleResumeActivity` | `getDisplayId`, `activityResumed`, `activityIdle`, `activityTopResumedStateLost`, `reportSizeConfigurations`, `willActivityBeVisible` | B.6 |
| `package` | `IPackageManager` | `ActivityThread.getPackageManager`, `ContextImpl.getPackageManager`, `handleBindApplication` (`getPackagesForUid`) | `getApplicationInfo`, `getPackageInfo`, `getActivityInfo`, `getPackagesForUid` e `hasSystemFeature` para o pacote da Instalação, a partir do APK lido na B.4 | B.4 e B.5 |
| `permissionmgr` | `IPermissionManager` | `ActivityThread.getPermissionManager` | consultas de permissão do próprio pacote | B.5, se o app pedir |
| `display` | `IDisplayManager` | `DisplayManagerGlobal.getInstance` (nulo se o serviço faltar), `ResourcesManager`, `ActivityThread` ao montar a Activity | `getDisplayInfo(0)` com o tamanho e a densidade da tela, `getDisplayIds`, `registerCallback` | B.5 e B.6 |
| `window` | `IWindowManager` | `WindowManagerGlobal.initialize` em `handleLaunchActivity`; `getWindowSession` | `openSession`, que devolve uma `IWindowSession` | B.6 |
| (do anterior) | `IWindowSession` | `ViewRootImpl.setView`, depois de `onResume` | `addToDisplayAsUser`, `relayout`, `finishDrawing`; sem janela, aceitar a janela e não desenhar | B.6 |
| `input_method` | `IInputMethodManager` | `WindowManagerGlobal.getWindowSession` (`InputMethodManager.ensureDefaultInstanceForDefaultDisplayIfNecessary`) e o `EditText` do layout | `addClient` e as consultas de estado; sem teclado virtual | B.6 |
| `accessibility` | `IAccessibilityManager` | `ViewRootImpl.<init>`, `View` | `addClient` com acessibilidade desligada (o gerente tolera serviço ausente) | B.6 |
| `user` | `IUserManager` | `ContextImpl.getSharedPreferences`, só se o contexto for de armazenamento protegido por credencial | `isUserUnlockingOrUnlocked` verdadeiro | B.5 ou B.6 |
| `connectivity` | `IConnectivityManager` | `handleBindApplication` pergunta se existe e segue sem ele | nada, se ausente | B.5 |
| `uimode`, `appops`, `autofill`, `content_capture`, `sensitive_content_protection` | | `ViewRootImpl`, `Activity` | o código testa nulo ou trata ausência; entram se um teste mostrar o contrário | B.6 |

Fora dos serviços, o caminho lê também, por arquivo: as propriedades do sistema (B.2), o `framework-res` como recurso do sistema (B.4), `/system/etc/fonts.xml` e os arquivos de fonte (B.6), e a pasta de dados do app (B.7).

O inventário da B.8 parte desta tabela, com cada método atendido e cada um que falha de propósito, conforme os testes de contrato forem escritos em B.3 a B.6.

## APK (B.4)

**[F]** do que está nesta máquina; **[E]** do que cada caminho baixaria.

| Caminho | O que usa | O que baixa | Licença |
|---|---|---|---|
| Ferramentas direto | Gradle 9.9.4 (Homebrew) com o plugin Kotlin 2.5.0, que `services/` já usa, para compilar o Kotlin contra o `android.jar` da API 36; `aapt2 compile` e `aapt2 link` para recursos e manifesto (gera o `R` e o `resources.arsc`); `d8` para o DEX com o `kotlin-stdlib`; `zipalign`; `apksigner` com chave de depuração gerada pelo `keytool` em `saida/`, fora do versionamento | nada: o plugin Kotlin 2.5.0 e o `kotlin-stdlib` 2.5.0 já estão no cache do Gradle do projeto, e o build-tools 36.0.0 tem o resto | Gradle e Kotlin: Apache-2.0; `aapt2`, `d8`, `zipalign`, `apksigner`: termos do SDK do Android, já aceitos na preparação e usados só para compilar os apps de teste |
| Gradle com o plugin do Android | O mesmo Gradle, com `com.android.application` e `org.jetbrains.kotlin.android` | **[E]** o plugin do Android e as dependências dele do repositório Maven do Google (`dl.google.com`), um repositório novo para o projeto: R8/D8, o `aapt2` para macOS como artefato Maven, bundletool, protobuf, Guava e outras, algumas centenas de MB no cache do Gradle | Apache-2.0 nos POMs do plugin e do Kotlin; o `aapt2` do Maven tem os termos do SDK |

- **[E]** Recomendação: o caminho direto para a B.4, por não baixar nada e por deixar cada etapa visível no teste. O plugin do Android vai ser preciso no Degrau 3 (o template do React Native é um projeto Gradle com ele); antecipar agora troca uma decisão do Degrau 3 por download hoje.
- **[F]** O `framework-res` vem do `android-all` já compilado: `resources.arsc`, `AndroidManifest.xml` e os XML de `res/` em formato binário (cabeçalho `0x0003`). Para o `AssetManager`, ele precisa virar um APK de recursos do sistema na fachada (`/system/framework/framework-res.apk`); como os recursos Java, ele não entra no `framework.jar` (B.1).
- **[L]** Ler o APK pode usar o próprio framework: `ApkAssets.loadFromPath` (nativos do `libandroidfw`) para recursos e manifesto, o analisador de pacote do framework (`com.android.internal.pm.parsing`) para o `ApplicationInfo` e as Activities, e a verificação de assinatura do framework (Java, com o Conscrypt), sem código novo de leitura de manifesto.

## Referências

| Referência | Licença | Como leitura | Como código |
|---|---|---|---|
| Ravenwood (`frameworks/base/ravenwood` e `*_ravenwood.java`) **[F]** | Apache-2.0 (AOSP) | A lista de classes cujos nativos vêm do `libandroid_runtime` e do `libhwui` (`RavenwoodNativeLoader`: `Parcel`, `Binder`, `SystemProperties`, `ApkAssets`, `AssetManager`, `StringBlock`, `XmlBlock`, `AndroidCharacter`, `VirtualRefBasePtr` e 38 classes gráficas); a `MessageQueue` em Java; as propriedades do sistema (`ravenwood-build.prop`, `RavenwoodSystemProperties`); os nativos próprios em `runtime-jni` | O que for nativo ou Java comum aproveita-se com o cabeçalho do AOSP. A substituição de classe do Ravenwood é por reescrita de bytecode (HostStubGen) e por políticas em `texts/`, e não se aplica ao ART: no Runtime, a mesma substituição seria classe própria carregada antes da original, registrada em `patches/frameworks/` |
| Layoutlib (`frameworks/layoutlib`) **[L]** | Apache-2.0 (AOSP) | Os gerentes e serviços falsos que ele usa para renderizar (`BridgeContext`, `BridgeWindowManager`, `BridgeIInputMethodManager`, `BridgePowerManager`), o uso do `libandroid_runtime` de hospedeiro no macOS e a carga de fontes e `framework-res` | Como o Ravenwood, com o cabeçalho do AOSP; os delegados por bytecode não se aplicam ao ART. Não baixado nesta meta |
| Robolectric **[L]** | MIT | A lista de serviços falsos do `ShadowServiceManager`, os `Shadow*` de `ActivityThread`, `PackageManager` e `Looper` (o que cada serviço precisa responder para um app subir), e o modo de gráficos nativos que carrega a `libandroid_runtime` do `android-all` | Só com registro em `THIRD_PARTY.md` (guardrail do Degrau). Quase tudo depende de instrumentação de bytecode na JVM, que o ART não tem; o aproveitável é a lista do que responder. Não baixado nesta meta |

## Estimativa de B.2 a B.8

**[E]** Em dias de trabalho de uma pessoa, a partir deste inventário.

| Meta | Dias | Maior risco |
|---|---|---|
| B.2, núcleo | 5 a 8 | Os nativos de Binder, Parcel e MessageQueue são código do Runtime, e o `libandroidfw` e o `core/jni` saem do Soong pela primeira vez |
| B.2, gráficos (`libhwui` em CPU, Skia, minikin, HarfBuzz, FreeType, decodificadores de imagem) | 8 a 15 | Compilar o Skia fora do Soong: `Android.bp` gerado, milhares de fontes, opções por CPU |
| B.3 | 3 a 5 | Semântica de binder dentro do processo: cache do `ServiceManager`, `linkToDeath`, identidade de chamada |
| B.4 | 4 a 6 | Montar o `framework-res` do `android-all` como APK do sistema e fazer o `AssetManager` resolver tema e recursos dos dois APKs |
| B.5 | 5 a 8 | Dependências escondidas de `handleBindApplication`: `GraphicsEnvironment`, configuração de segurança de rede com o Conscrypt, `StrictMode`, espaço de nomes do `ClassLoaderFactory`, carga do mapa de fontes |
| B.6, sem os gráficos | 6 a 10 | A transação de ciclo de vida entregue pelo `IActivityTaskManager` falso, a resolução de tema, e o `ViewRootImpl` depois de `onResume` (`IWindowSession`, `SurfaceControl`, `DisplayEventReceiver` do `Choreographer`) |
| B.7 | 3 a 5 | Onde remapear os caminhos do Java: o framework monta `/data/data/<pacote>` e `/system` a partir de `ApplicationInfo.dataDir` e de `ANDROID_ROOT`, que o Runtime controla, mas a regra da fachada vale para todo acesso a arquivo, e os testes de travessia são em Rust |
| B.8 | 1 a 2 | Os testes de contrato se acumulam em B.3 a B.6; aqui é a tabela |
| **Total sem os gráficos** | **27 a 44** | |
| **Total com os gráficos** | **35 a 59** | |

- **[E]** Contra o prazo do Degrau, 4 semanas (20 dias úteis), as duas faixas passam; contra o critério de parada, 8 semanas (40 dias úteis), a de baixo cabe e a de cima não. A pilha gráfica é o que decide.
- **[F]** Contexto: o Degrau 0 tinha 43 a 65 dias estimados para D0.3 a D0.7 no inventário da D0.2 e fechou as metas em dois dias de calendário. A mesma conta, feita para trabalho de pessoa, foi usada aqui sem desconto.

## Decisões para o dono do projeto

1. **Pilha gráfica no Degrau B.** Inflar o layout do app do Degrau exige o `libhwui` de hospedeiro com o Skia, o minikin, o HarfBuzz, o FreeType e fontes, que o plano punha no Degrau 1. Opções: trazer essa parte para a B.2 e a B.6 (o Degrau 1 fica com janela, entrada e apresentação), ou mudar a verificação da B.6. Muda o prazo do Degrau.
2. **Fontes para a B.6.** O `android-all` não traz fonte, e o portão P1 decidiu embarcar só a Roboto. Falta decidir de onde ela vem (projeto do AOSP ou distribuição oficial) e o `fonts.xml` que o `Typeface` lê.
3. **Binder, Parcel e MessageQueue.** Implementação própria dentro do processo (recomendada aqui) ou porte do `libbinder` e do `Looper` para o macOS.
4. **Caminho do APK na B.4.** Ferramentas direto, sem download, ou o plugin do Android para Gradle já agora, com o repositório Maven do Google.
5. **`services.jar` no framework** (descoberta da B.1): manter as classes `com.android.server.*` no `framework.jar`, com a regra de revisão de que serviço falso não as usa, ou separar o `framework.jar` do `services.jar` pelo fonte do `frameworks/base`.
6. **Diferença de versão do `TelephonyNetworkFinder`** (descoberta da B.1): fora do caminho até `onResume`; aceitar, ou alinhar o ART e o libcore à versão do `android-all` como o ADR 0006 prevê.
7. **Prazo do Degrau B.** Pela estimativa, 4 semanas não bastam; o critério de parada de 8 semanas cabe sem os gráficos.

## O que não foi verificado

- Nenhum nativo da lista foi chamado além de `SystemProperties.native_get`; a lista do caminho é leitura estática, com as limitações do método.
- Por método, se cada nativo de uma classe atendida é registrado pela biblioteca de hospedeiro.
- O tamanho de cada projeto do AOSP que a pilha gráfica pede; nenhum deles foi baixado.
- Se o contexto da aplicação é de armazenamento protegido por credencial, o que decide se `getSharedPreferences` chama o `IUserManager`.
- O código do layoutlib e do Robolectric nesta versão.
