# O framework do Android sem o sistema em volta

Este guia responde como o `framework.jar` do Android roda dentro de um processo do macOS, sem o resto do Android: de onde ele vem, quem responde no lugar dos serviços do sistema, e o caminho até o `onResume` da primeira tela.

Estado: o framework do Android 16 abre apps em janela no macOS, com serviços falsos para o que o caminho do app pede, e com o Java só interpretado.

## O problema

Um app Android chama o framework, que é a biblioteca de classes Java `android.*`. O framework roda sobre o ART, a máquina virtual do Android que executa arquivos DEX. O porte do ART está em [art-no-macos.md](art-no-macos.md).

O framework supõe um Android inteiro em volta dele:

- Um processo chamado `system_server`, que tem os serviços do sistema (gerente de atividades, de pacotes, de janelas e outros).
- O Binder, o mecanismo de chamada entre processos, que precisa de um driver no kernel do Linux.
- Uma biblioteca nativa, a `libandroid_runtime`, que implementa os métodos `native` das classes Java.
- Arquivos em caminhos fixos, como `/system/fonts` e `/data/data/<pacote>`.
- Um uid de app, o número de usuário que o Android dá a cada app.

No macOS não há nada disso. A decisão do projeto é manter o framework real e trocar o que está em volta, sem máquina virtual e sem reescrever o framework ([ADR 0001](../adr/0001-framework-android-real-no-processo.md)). Cada app aberto é um processo. O `system_server` dá lugar a objetos Java no mesmo processo, os Serviços falsos.

## De onde vem o framework.jar

O `frameworks/base` do AOSP não compila fora do sistema de build do Android, e o AOSP não compila no macOS. O projeto usa o `android-all` do Robolectric para o Android 16, um jar com as classes já compiladas, e o converte para DEX com o `d8` do SDK ([ADR 0006](../adr/0006-origem-do-framework.md), [`framework.py`](../../compilacao/ferramentas/framework.py)). O boot classpath do ART (as classes `java.*` e afins) é compilado do fonte. A distribuição do `android-all` num produto é assunto de [licencas.md](licencas.md).

Três detalhes da conversão:

- O `android-all` traz cópias de classes que o boot classpath já define. A separação é por pacote, para não haver duas definições da mesma classe. Das 57.664 classes, 54.863 ficam no `framework.jar` ([Degrau B, B.1](../roadmap/degrau-b-framework-sem-janela.md#b1)).
- O `d8` grava o DEX comprimido. O ART extrai DEX comprimido para memória anônima e mapeia do arquivo o DEX sem compressão. O projeto regrava o jar sem compressão e alinhado.
- O build apaga as chamadas de rastreamento de `MessageQueue` e `Looper`, que não faziam nada e custavam caro no interpretador ([registro](../../patches/frameworks/rastreamento-fora-da-fila-de-mensagens.md)). É a única mudança em classes Java do framework.

## O par Java e nativo tem de ser da mesma versão

Os métodos `native` do framework são registrados por JNI, a interface entre Java e C++. Cada registro precisa achar a classe com o mesmo método e a mesma assinatura. O Runtime compila a própria `libandroid_runtime` a partir do `frameworks/base`.

A primeira tentativa usou o `frameworks/base` de uma revisão mais nova que a do `android-all`. O processo abortava no `JNI_OnLoad`, porque o C++ procurava `ApkAssets.getFlagValuesForNative`, que o Java não tinha. O projeto comparou as fontes de três revisões com as classes do jar. A do mesmo lançamento (`android-16.0.0_r1`) não tinha diferença, e as outras tinham 4 e 5 ([ADR 0011](../adr/0011-par-java-jni-do-frameworks-base-do-mesmo-fonte.md)).

A comparação virou teste: [`teste_nativos_do_framework.py`](../../scripts/teste_nativos_do_framework.py) confere cada método registrado e cada campo procurado, e exige a [lista exata de diferenças](../../tests/degrau-b-framework-sem-janela/jni-sem-par.txt). O ART e o libcore continuam na `android-16.0.0_r4`, onde o porte foi feito.

Outro cuidado é o `@CriticalNative`, uma anotação que faz o ART chamar o método sem os parâmetros `JNIEnv*` e `jclass`. Fora do Android, os cabeçalhos do AOSP supõem a JVM de desktop e passam os dois. Os argumentos chegavam deslocados ([patch 0001](../../patches/frameworks/base/0001-critical-native-no-macos.patch)).

Um método `native` que o caminho ainda não pediu não é registrado. Ele falha com `UnsatisfiedLinkError` e o nome do método.

## Binder, Parcel e a fila de mensagens ficam dentro do processo

A `libandroid_runtime` de hospedeiro do AOSP, feita para rodar em desktop, só atende `Binder`, `Parcel` e `MessageQueue` no Linux. O projeto escreveu os três ([ADR 0010](../adr/0010-binder-parcel-e-fila-de-mensagens-dentro-do-processo.md)). A lógica é Rust, na Camada de hospedeiro, e o C++ só converte tipos.

**Binder.** Todo objeto binder está no próprio processo. Cada gerente do framework chama `Stub.asInterface`, que encontra o objeto local e faz uma chamada de método Java comum. Não há transação.

**Parcel.** O `Parcel` é o buffer em que o Android serializa dados (`Bundle`, `Intent`, parâmetros de chamadas). Compilar o `Parcel.cpp` do AOSP sem o driver de binder foi tentado: ele chama `LOG_ALWAYS_FATAL` em 12 pontos ao gravar um binder ou um descritor de arquivo, o que o framework faz o tempo todo. O `Parcel` do Runtime é próprio ([`parcel.rs`](../../crates/host/src/parcel.rs)), com o formato de dados do Android.

**Fila de mensagens.** A `MessageQueue` é o laço de eventos de cada thread do Android. Ela dorme com prazo, é acordada por outra thread e observa descritores de arquivo. No macOS isso é o `kqueue` ([`fila.rs`](../../crates/host/src/fila.rs)).

A fila depende de o relógio estar certo. No macOS, o `SystemClock.uptimeMillis` saía do relógio de parede e o `System.nanoTime`, do monotônico. O `Choreographer`, que agenda o desenho, vence os callbacks por um e agenda pelo outro. A thread principal ficava parada para sempre com uma barreira na fila ([patch dos relógios do libutils](../../patches/system/core/0001-relogios-do-libutils-no-macos.patch)).

## Os Serviços falsos entram sem substituir classe

O framework pede um serviço pelo nome ao `ServiceManager`, que pergunta a um objeto obtido por um método `native`, `BinderInternal.getContextObject`. Esse é o ponto de entrada. O Runtime implementa o nativo e devolve um registro de serviços escrito em Kotlin ([`servicos.cpp`](../../glue/jni/servicos.cpp), [`RegistroDeServicos.kt`](../../services/src/main/kotlin/apkruntime/servicos/RegistroDeServicos.kt)). Dali em diante o framework segue o caminho normal dele.

```mermaid
flowchart LR
    A["Código do app"] --> B["Gerente do framework (ActivityManager, PackageManager...)"]
    B --> C["ServiceManager"]
    C --> D["nativo BinderInternal.getContextObject"]
    D --> E["RegistroDeServicos (Runtime)"]
    E --> F["Serviço falso, chamado como objeto Java local"]
```

Um serviço pedido e não registrado volta nulo, que é o contrato do Android, e o log diz o nome. O framework tolera a falta de vários serviços.

### Um método não atendido falha pelo nome

A interface `IActivityManager` tem 267 métodos, e o Runtime atende cerca de uma dúzia. Escrever a recusa de cada um à mão não escala. Um gerador lê as classes do framework e cria, para cada interface, uma classe base em que todo método lança `MetodoNaoAtendido`, com o nome do serviço e do método ([`nao_atendidos.py`](../../compilacao/ferramentas/nao_atendidos.py), [lista das interfaces](../../services/interfaces-dos-servicos-falsos.txt)). O Serviço falso estende essa classe e sobrescreve só o que atende. Um método novo numa versão nova do Android nasce recusado.

A regra é nunca devolver sucesso para o que o serviço não faz. Assim a falha aparece com nome, no lugar certo. Há casos aceitos sem efeito, decididos um a um, como `setRenderThread`, que pede prioridade para a thread de desenho ([`ServicoDeAtividades.kt`](../../services/src/main/kotlin/apkruntime/servicos/ServicoDeAtividades.kt)).

O conjunto cresce pelo que os apps pedem. O app Kotlin mínimo pediu 12 classes de serviço ([Degrau B, B.8](../roadmap/degrau-b-framework-sem-janela.md#inventário-dos-serviços-falsos-b8)). O template do React Native e o Orca Mobile, o app público que o projeto usa como alvo, trouxeram outros, como área de transferência, conectividade, notificações e o cofre de chaves. A tabela por serviço está no [Degrau 1](../roadmap/degrau-1-app-kotlin-em-janela.md#serviços-falsos) e é conferida contra o código por [`teste_inventario_de_servicos.py`](../../scripts/teste_inventario_de_servicos.py).

## Recursos, APK e a Fachada de sistema

### O próprio framework lê o APK

O Runtime não tem leitor de APK próprio na hora de executar. Ele usa o `PackageParser` e o `AssetManager` do framework ([`LeitorDeApk.kt`](../../services/src/main/kotlin/apkruntime/servicos/LeitorDeApk.kt)). Isso pediu três coisas:

- Os recursos do sistema (`android:string/ok`, temas). O `android-all` traz o `framework-res`, que o build grava como `framework-res.apk`. O Runtime o carrega como faz o zygote (o processo do Android que cria os outros), com `AssetManager.createSystemAssetsInZygoteLocked` ([`RecursosDoSistema.kt`](../../services/src/main/kotlin/apkruntime/servicos/RecursosDoSistema.kt)).
- O gerente de permissões, porque o analisador pergunta por permissões divididas.
- Os nativos de verificação de assinatura que dependem de recursos do kernel Linux. Eles respondem como num sistema de arquivos sem esses recursos.

O Instalador lê o APK sem iniciar a VM ([instalar-e-abrir.md](instalar-e-abrir.md)).

### O processo vê caminhos do Android

A Fachada de sistema faz o processo enxergar `/system`, `/apex` e `/data/data/<pacote>` no lugar das pastas do Mac, e um uid do Android no lugar do usuário do macOS ([ADR 0012](../adr/0012-caminhos-do-android-no-processo-inteiro.md)).

A primeira forma traduzia caminhos em 34 nativos do libcore. Faltavam `java.nio.file`, os nativos do framework que abrem arquivo e o carregamento de DEX. E o ART guardava o caminho recebido, então o caminho do Mac aparecia em mensagens de erro. A forma atual traduz num lugar só, a libc: cada biblioteca compilada do AOSP liga um repasse que define `open`, `stat`, `getuid` e as demais com visibilidade oculta ([`repasse.c`](../../glue/libc/repasse.c)), e a implementação em Rust consulta uma tabela de raízes ([`fachada.rs`](../../crates/host/src/fachada.rs)). Um [teste](../../scripts/teste_libc_de_fachada.py) confere que só a biblioteca da Camada de hospedeiro importa essas funções do sistema.

Fora das raízes, a resposta é `EACCES`. Escrita em raiz só de leitura dá `EROFS`. O uid é fixo por Instalação, a partir de 10000.

A Fachada de sistema não é a fronteira de segurança. Quem garante o isolamento é o sandbox do macOS ([isolamento-e-segredos.md](isolamento-e-segredos.md)). As bibliotecas nativas do app usam outro caminho ([bibliotecas-nativas.md](bibliotecas-nativas.md)).

## Do ActivityThread.main ao Activity.onResume

O Runtime não imita o ciclo de vida. Ele entrega a thread ao `ActivityThread.main`, o mesmo `main` que todo app Android roda, e responde ao que o framework pergunta ([`ProcessoDoApp.kt`](../../services/src/main/kotlin/apkruntime/servicos/ProcessoDoApp.kt)).

```mermaid
sequenceDiagram
    participant R as ProcessoDoApp
    participant A as ActivityThread
    participant AM as Gerente de atividades falso
    participant TM as Gerente de tarefas falso
    R->>R: cria recursos do sistema e registra os serviços
    R->>R: lê o APK
    R->>A: ActivityThread.main
    A->>AM: attachApplication
    AM->>A: bindApplication
    A->>A: handleBindApplication: fontes, carregador de classes, Application.onCreate
    A->>AM: finishAttachApplication
    AM->>TM: lançar a Activity de entrada
    TM->>A: ClientTransaction: LaunchActivityItem e ResumeActivityItem
    A->>A: onCreate, onStart, onResume
```

O trabalho foi rodar, ler o erro e atender o que faltava. Cada parada está registrada ([até `Application.onCreate`](../roadmap/degrau-b-framework-sem-janela.md#b5-até-applicationoncreate), [a Activity](../roadmap/degrau-b-framework-sem-janela.md#b6-a-activity-pelo-caminho-da-janela)). Algumas surpresas:

- `View.<init>` já cria objetos nativos de desenho. Inflar um layout exigiu o Skia, o motor de texto e uma fonte antes de existir qualquer janela ([inventário](../pesquisa/inventario-degrau-b.md)).
- O mapa de fontes do sistema é montado pelo caminho do próprio framework. No Android, o `system_server` entrega o mapa pronto. O gerente de atividades falso entrega `null`, e o framework lê os XML de `/system/etc` e monta o mapa sozinho.
- O ART recusava regravar `Typeface.DEFAULT`. Ele lê `ro.build.version.sdk` quando nasce, e o Runtime carregava as propriedades depois. Elas agora existem antes da VM ([patch do libbase](../../patches/system/libbase/0002-propriedades-do-sistema-desde-o-inicio-no-macos.patch)).

O que acontece depois do `onResume`, até o primeiro Quadro, está em [janela-e-quadros.md](janela-e-quadros.md).

## Permissões, modo noturno, fuso, idioma e SQLite

**Permissões.** O Runtime decide cada permissão pelo nível de proteção, sem perguntar ao usuário ([ADR 0038](../adr/0038-permissoes-decididas-pelo-manifesto-sem-perguntar.md), [`PermissoesDoApp.kt`](../../services/src/main/kotlin/apkruntime/servicos/PermissoesDoApp.kt)). A normal é concedida. A definida pelo próprio app também. A perigosa (câmera, microfone, notificações) fica negada. O app que pede em tempo de execução recebe a resposta na hora, como num aparelho em que o usuário negou de vez. Sem a permissão de internet no manifesto, o processo não tem rede ([rede-e-certificados.md](rede-e-certificados.md)).

**Modo noturno.** A aparência do macOS entra como parte da Tela do app e vira `Configuration.uiMode` ([ADR 0040](../adr/0040-modo-noturno-pela-aparencia-do-hospedeiro.md), [`Tela.kt`](../../services/src/main/kotlin/apkruntime/servicos/Tela.kt)). A mudança segue o caminho de qualquer mudança de configuração: a Activity é recriada ou só avisada.

**Fuso e idioma.** O app via inglês dos Estados Unidos, 12 horas e GMT. As bibliotecas nativas dele usavam a libc do Mac e viam o fuso certo, então o mesmo app tinha duas horas. Hoje os dois lados usam o fuso, os idiomas e o formato de hora do Mac, na abertura e quando mudam ([ADR 0041](../adr/0041-fuso-idioma-e-hora-pelo-hospedeiro.md), [`Fuso.kt`](../../services/src/main/kotlin/apkruntime/servicos/Fuso.kt), [`Idioma.kt`](../../services/src/main/kotlin/apkruntime/servicos/Idioma.kt)). O sandbox do app não lê as preferências do Mac, que têm dados pessoais. Um processo auxiliar lê e manda só os idiomas e o formato. Nos testes, os três têm valores fixos.

**SQLite.** O `android.database.sqlite` chama nativos sobre o SQLite do Android. A alternativa do SQLite do macOS foi recusada: ele muda com o sistema e não tem as funções do Android. O Runtime compila o SQLite do AOSP dentro da `libandroid_runtime` ([ADR 0037](../adr/0037-sqlite-do-aosp-no-libandroid-runtime.md)). O `CursorWindow`, que passa resultados de consulta, perdeu a parte que usa o `Parcel` do `libbinder` ([patch 0075](../../patches/frameworks/base/0075-cursorwindow-sem-parcel.patch)).

## Armadilhas

| Sintoma | Causa | Solução |
|---|---|---|
| O processo aborta no `JNI_OnLoad` ao registrar `ApkAssets` | O C++ do `frameworks/base` é de uma versão diferente da do Java | Mesma tag para os dois e [teste do par](../../scripts/teste_nativos_do_framework.py) |
| Argumentos deslocados em nativos, processo parado em `Bitmap.nIsImmutable` | `@CriticalNative` com `JNIEnv*` fora do Android | [Patch 0001](../../patches/frameworks/base/0001-critical-native-no-macos.patch) |
| Processo encerrado ao gravar binder num `Parcel` | `Parcel.cpp` sem driver de binder | [`parcel.rs`](../../crates/host/src/parcel.rs) próprio |
| A tela nunca faz o primeiro layout e a thread principal fica parada | `uptimeMillis` era o relógio de parede no macOS | [Patch dos relógios](../../patches/system/core/0001-relogios-do-libutils-no-macos.patch) |
| `SIGSEGV` em `Paint.nGetRunCharacterAdvance` | O trampolim de JNI do ART usava a ABI de pilha do Linux, e não a da Apple | [Patch art/0031](../../patches/art/0031-argumentos-de-pilha-na-abi-da-apple.patch) |
| `Can't overwrite value of android.graphics.Typeface.DEFAULT` | As propriedades do sistema eram carregadas depois da VM | [Patch libbase/0002](../../patches/system/libbase/0002-propriedades-do-sistema-desde-o-inicio-no-macos.patch) |
| Caminho do Mac em mensagem de `UnsatisfiedLinkError` | O `dlerror` do macOS lista as pastas tentadas | A Fachada de sistema devolve a mensagem do bionic, a libc do Android ([`teste_fachada.py`](../../scripts/teste_fachada.py)) |
| O grupo dos arquivos do app muda com o lugar da Instalação | No macOS o arquivo novo herda o grupo da pasta | As pastas de dados nascem no grupo do processo ([`configuracao.rs`](../../crates/host/src/fachada/configuracao.rs)) |
| `TimeZone.getTimeZone("America/Sao_Paulo")` responde GMT | O pacote não tinha a base de fusos no caminho que o libcore lê | [Módulo de fusos completo](../roadmap/degrau-5-orca-tela-inicial.md#o-que-mais-se-viu-no-runtime) |

## Números medidos

MacBook do projeto (arm64), 2026-12-19, ART só interpretando, sem janela. Números mais novos, com janela, estão em [desempenho.md](desempenho.md).

| O que | Valor | Onde foi medido |
|---|---|---|
| Tamanho do `framework.jar` convertido | 98 MB, dos quais 84 MB de DEX | [Degrau B](../medicoes/degrau-b.md) |
| Início da VM com o framework, em relação a sem ele | cerca de 0,12 s e 72 MB a mais de memória residente, em páginas limpas | [Degrau B](../medicoes/degrau-b.md) |
| Custo do jar comprimido em relação ao sem compressão | 0,2 s e 61 MB de pegada a mais | [Degrau B](../medicoes/degrau-b.md) |
| Carregar a `libandroid_runtime` com a pilha gráfica | 10 ms e 2,7 MB | [Degrau B](../medicoes/degrau-b.md) |
| Montar o mapa de fontes só com a Roboto | 69 ms e 5,2 MB | [Degrau B](../medicoes/degrau-b.md) |
| Da linha de comando até `Application.onCreate` | 0,66 s | [Degrau B](../medicoes/degrau-b.md) |
| Da linha de comando até `Activity.onResume` | 0,71 s | [Degrau B](../medicoes/degrau-b.md) |
| Memória residente parada depois do `onResume` | 163,1 MB, com 0,00% de CPU | [Degrau B](../medicoes/degrau-b.md) |

## Sem resposta ainda

- O framework do lançamento do Android 16 roda sobre ART e libcore de uma revisão posterior. Uma diferença conhecida faz uma classe de fuso por rede móvel não carregar. Nenhum app testado chegou nela ([Degrau B, B.1](../roadmap/degrau-b-framework-sem-janela.md#b1)).
- O conjunto de Serviços falsos cobre o app de teste, o template do React Native e o caminho medido do Orca Mobile. Outro app vai pedir métodos que hoje falham.
- O `services.jar` do Android continua dentro do `framework.jar` convertido. Nenhum Serviço falso o usa, e separá-lo exigiria mapear cada classe ao fonte.
- Abrir uma segunda Activity do app falha pelo nome ([`ServicoDeTarefas.kt`](../../services/src/main/kotlin/apkruntime/servicos/ServicoDeTarefas.kt)). O que o manifesto põe em outro processo não é criado.
- Permissão perigosa nunca é concedida. Câmera, microfone e notificações precisam de uma pergunta ao usuário que não existe.
- O efeito do interpretador rápido do ART (nterp), que entrou em `main` depois, sobre estes números não foi medido. O do compilador JIT também não.

## Onde ler mais

- [Degrau B: framework sem janela](../roadmap/degrau-b-framework-sem-janela.md), com cada parada do caminho.
- [Inventário do Degrau B](../pesquisa/inventario-degrau-b.md), a leitura feita antes de implementar.
- [ADR 0010](../adr/0010-binder-parcel-e-fila-de-mensagens-dentro-do-processo.md), Binder, Parcel e fila de mensagens.
- [ADR 0012](../adr/0012-caminhos-do-android-no-processo-inteiro.md), a Fachada de sistema.
- [Medições do Degrau B](../medicoes/degrau-b.md).
- [`services/`](../../services/README.md), o código dos Serviços falsos.
