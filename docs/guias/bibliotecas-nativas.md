# Bibliotecas nativas do Android num processo do macOS

Este guia responde como um arquivo `.so` compilado para Android arm64 carrega e roda dentro de um processo comum do macOS. Ele cobre o carregador, as funções de sistema que a biblioteca espera encontrar, as diferenças entre as duas convenções de chamada e a conversa com o Java.

Estado: em `main`, as 31 bibliotecas arm64 do App âncora (o Orca Mobile, app público que o projeto usa como meta) carregam num processo do Runtime, e um app de teste exercita as capacidades nativas sob hardened runtime e sandbox ([Degrau 2](../roadmap/degrau-2-biblioteca-nativa.md)).

## O problema

Um APK (o pacote de um app Android) pode trazer bibliotecas nativas: código C ou C++ já compilado, em arquivos ELF, o formato de executável do Linux. O macOS usa outro formato, o Mach-O, e o carregador dele não abre um ELF.

Abrir o arquivo é só a primeira parte. A biblioteca chama funções da bionic, a biblioteca C do Android, que não existe no macOS. Ela foi compilada para a ABI do Android, o conjunto de regras que diz onde vão os argumentos e qual é o tamanho de cada estrutura. O macOS em arm64 usa regras parecidas e não iguais. As duas máquinas têm o mesmo processador, e por isso o código roda direto, sem tradução de instruções.

O projeto decidiu não levar a bionic real, porque ela fala com o kernel do Linux por chamadas de sistema que o macOS não tem. Em vez disso, o Runtime escreve shims: funções com a cara das da bionic e o trabalho feito pelo macOS ([ADR 0004](../adr/0004-shims-de-host-em-vez-de-bionic-real.md)). Uma consequência: código que faz chamada de sistema direta, sem passar pela libc, não funciona. As bibliotecas do App âncora não fazem isso ([levantamento](../pesquisa/orca-mobile-superficie-android-completo.md)).

```mermaid
flowchart TD
    A["Java: System.loadLibrary"] --> B["ART tenta o carregador do macOS"]
    B -->|"recusa o ELF"| C["NativeBridge do ART"]
    C --> D["Loader ELF em Rust"]
    D --> E["Bibliotecas do app, em memória MAP_JIT"]
    D --> F["Shims: libc, libm, liblog, libandroid, libjnigraphics"]
    D --> G["libdl do próprio loader"]
    F --> H["Camada de hospedeiro"]
```

ART é a máquina virtual Java do Android, que o Runtime roda portada para o macOS ([ART no macOS](art-no-macos.md)). Camada de hospedeiro é a única parte do Runtime que fala com o sistema operacional.

## O loader ELF é próprio e segue a ordem do Android

O loader fica em [`crates/loader`](../../crates/loader/src/lib.rs), em Rust. Ele lê o ELF, mapeia os segmentos, aplica as relocações (os endereços que só se conhecem na hora de carregar), resolve os símbolos, carrega as dependências e roda os inicializadores. Ele partiu do projeto aberto `aglose/apksim` (Apache-2.0) como referência, com a origem registrada em [`third_party/apksim`](../../third_party/apksim/NOTICE). A ordem de busca de símbolos e as mensagens de erro seguem o carregador do Android ([`carregador.rs`](../../crates/loader/src/carregador.rs)).

O que as bibliotecas reais pediram, além do básico ([descobertas do Degrau 2](../roadmap/degrau-2-biblioteca-nativa.md#o-loader)):

- **Relocações empacotadas.** `DT_ANDROID_RELA` é um formato compacto do Android. Uma biblioteca do App âncora o usa. O loader o atende. `DT_RELR`, outro formato compacto, é recusado pelo nome ([`elf.rs`](../../crates/loader/src/elf.rs)).
- **Canário de pilha.** É um valor que o compilador confere para detectar estouro de pilha. O código do Android o lê do registrador `tpidr_el0`, que no macOS pertence ao kernel. O loader troca cada uma dessas leituras, uma instrução por uma, pelo endereço de uma página só de leitura no fim da imagem ([`canario.rs`](../../crates/loader/src/canario.rs)). A ideia veio do `aglose/apksim`.
- **Registradores de identificação da CPU.** Várias bibliotecas os leem na inicialização se o sistema anuncia `HWCAP_CPUID`. O macOS não deixa ler esses registradores, e por isso o shim não anuncia o recurso ([ADR 0019](../adr/0019-shims-de-bionic-em-duas-camadas.md)).

O loader recusa uma biblioteca, e diz o motivo, em quatro casos ([ADR 0016](../adr/0016-memoria-do-codigo-carregado.md)):

- Ela está alinhada a menos de 16 KB, o tamanho de página do macOS arm64. A maioria das bibliotecas feitas para páginas de 4 KB é recusada por isso.
- Ela tem relocação no código.
- Ela tem um segmento gravável e executável ao mesmo tempo.
- Ela usa o armazenamento por thread do ELF.

As revisões do código acharam defeitos de carregador que um app comum não mostra de imediato: `dlclose` dentro de um destrutor, a mesma biblioteca carregada duas vezes por ter nome interno diferente do nome do arquivo, e tabelas malformadas. Todos têm teste ([revisões do loader e dos shims](../../evidencias/degrau-2/revisao-loader-e-shims.md)).

## O código carregado roda em `MAP_JIT`, e só assim

O hardened runtime é o modo de proteção que o macOS exige para distribuir um programa assinado. Ele impede executar memória comum. O projeto mediu o que cada direito de assinatura libera ([ADR 0016](../adr/0016-memoria-do-codigo-carregado.md), [saída do experimento](../../evidencias/degrau-2/sandbox-hello-kotlin-e-hello-jni.txt)):

- Mapear o código direto do arquivo `.so` com permissão de execução é recusado, porque o arquivo não tem assinatura da Apple.
- Trocar memória anônima para executável mata o processo, a não ser com o direito `allow-unsigned-executable-memory`.
- Memória `MAP_JIT`, feita para compiladores em tempo de execução, funciona com o direito `allow-jit`.

O loader usa a terceira opção. Para cada biblioteca, ele faz uma reserva `MAP_JIT` do tamanho da imagem inteira, no endereço que o kernel escolher, porque `MAP_JIT` não aceita endereço pedido. Depois ele põe os segmentos de dados por cima com `MAP_FIXED` ([`imagem.rs`](../../crates/host/src/imagem.rs)). A reserva única evita que outra thread ocupe um pedaço no meio.

No Apple Silicon, a permissão de escrita em `MAP_JIT` vale por thread. O loader a abre só durante a cópia do código e depois limpa o cache de instruções. Assim nenhuma página fica gravável e executável ao mesmo tempo para uma thread.

`allow-jit` é a única exceção do hardened runtime que vai para a distribuição. O arquivo de permissões tem hoje também `disable-library-validation`, que serve à assinatura local, sem certificado ([`permissoes.plist`](../../compilacao/pacote/permissoes.plist)).

O custo: o código carregado é memória privada do processo, que o sistema não descarta nem relê do arquivo ([ADR 0016](../adr/0016-memoria-do-codigo-carregado.md#consequences)).

## Os shims têm duas camadas

[`crates/shims`](../../crates/shims/src/lib.rs) tem a ABI e o comportamento da bionic, e não conhece o sistema operacional. [`crates/host/src/sistema`](../../crates/host/src/sistema.rs) pede as coisas ao macOS e devolve tipos simples, constantes com os valores do Android e erro já como `errno` do Android ([ADR 0019](../adr/0019-shims-de-bionic-em-duas-camadas.md)). Quem portar para outro sistema reescreve a segunda camada.

- **O que é puro fica nos shims:** `printf` e `scanf`, UTF-8, locales, datas, mensagens de erro. O resultado é o do Android em qualquer hospedeiro. Chamar o `printf` do macOS foi recusado: ele não faz o `long double` de 128 bits do Android e muda com o locale do processo.
- **A sincronização fica dentro do objeto do app.** `pthread_mutex_t`, variável de condição, `pthread_once` e semáforo usam os bytes do próprio objeto, no formato da bionic, sobre a espera por endereço do macOS ([`sincronia.rs`](../../crates/shims/src/sincronia.rs)). Os inicializadores estáticos do Android valem como estão, e nada é alocado. A alternativa recusada era guardar no objeto um ponteiro para um mutex do macOS.
- **Passagem direta** só existe para função com a mesma ABI, sem `errno`, sem estrutura e sem constante diferente, como parte da `libm` e das funções de memória e texto ([`direto.rs`](../../crates/host/src/sistema/direto.rs)).
- **O que é C++** (log, propriedades do sistema, assets, bitmaps) chega por funções C que a cola do Runtime registra ([`ligacoes.h`](../../crates/shims/include/shims/ligacoes.h)).

## A convenção de chamada difere em três pontos

**Argumentos variáveis.** Numa função como `printf`, o Android passa os argumentos variáveis nos registradores que sobram, e a Apple passa todos na pilha. A `va_list`, a estrutura que percorre esses argumentos, também difere: 32 bytes no Android, um ponteiro no macOS. Uma função variádica compilada para o macOS leria os argumentos errados. Cada variádica exportada tem por isso uma entrada em assembly que guarda os registradores e monta a `va_list` do Android ([`variadicas.rs`](../../crates/shims/src/variadicas.rs)).

**Argumentos na pilha.** Quando os registradores acabam, o Android dá 8 bytes a cada argumento, e a Apple dá a cada um o próprio tamanho. Isso afetou dois lugares. Na ponte dos métodos nativos do app, o trampolim converte de um formato para o outro ([`trampolim.rs`](../../crates/loader/src/trampolim.rs)). Dentro do próprio ART, o trampolim genérico de JNI precisou de um patch, porque um método nativo do framework com catorze argumentos derrubava o processo ao medir texto ([`art/0031`](../../patches/art/0031-argumentos-de-pilha-na-abi-da-apple.patch)).

**Inteiros pequenos.** Quem chama no Android não estende um `char` ou um `short` para 32 bits. Código compilado para o macOS conta com essa extensão. A ponte estende antes de chamar o ART ([`jni.rs`](../../crates/loader/src/jni.rs)), e os shims recebem 32 bits e truncam.

## Tipos e constantes: o número certo é o do Android

O mesmo nome vale números diferentes nos dois sistemas. O `errno` 35 é `EDEADLK` no Android e `EAGAIN` no macOS. Os shims guardam um `errno` próprio por thread, com valores do Android, separado do `errno` do macOS ([`errno.rs`](../../crates/shims/src/errno.rs)). Estruturas como `stat` e `dirent`, flags de `open` e `mmap` e números de sinal também são traduzidos ([ADR 0008](../adr/0008-constantes-do-sistema-com-valores-do-android.md)).

O relógio mostrou um erro menos óbvio. O `CLOCK_MONOTONIC` do Linux para quando a máquina dorme, e as esperas contam nele. O equivalente no macOS é o `CLOCK_UPTIME_RAW`, e não o relógio de mesmo nome ([revisões](../../evidencias/degrau-2/revisao-loader-e-shims.md#shims)).

`syscall` é a função da libc que chama o kernel por número. O Runtime atende só os números que as bibliotecas usam, cada um com a própria implementação ([tabela no Degrau 2](../roadmap/degrau-2-biblioteca-nativa.md#estado-das-metas-dos-shims)). Os demais falham com `ENOSYS` e uma linha no log. O mesmo vale para `ioctl`, `fcntl` e `prctl`.

## TLS e exceções de C++

TLS é o armazenamento separado por thread. O loader recusa o TLS nativo do ELF, o segmento `PT_TLS`. Nenhuma das 31 bibliotecas do App âncora tem esse segmento ([levantamento](../pesquisa/orca-mobile-superficie-android.md)). As chaves de `pthread_key_create` são atendidas pelos shims ([`threads.rs`](../../crates/shims/src/threads.rs)), e o teste de C++ do loader usa uma variável `thread_local` com destrutor ([`captura.cpp`](../../crates/loader/tests/nativas/captura.cpp)).

Uma exceção de C++ lançada numa biblioteca e capturada em outra depende de o desenrolador de pilha achar as tabelas de exceção de cada uma. O desenrolador está no código do próprio app, na `libc++_shared.so`, e acha as tabelas por `dl_iterate_phdr`, que o loader implementa sobre a lista das bibliotecas carregadas ([`libdl.rs`](../../crates/loader/src/libdl.rs)). Uma definição fraca de C++, como a tabela de tipo de uma exceção, resolve para um endereço só em todas as bibliotecas que carregam juntas. O teste lança e captura em quatro threads ([`cpp.rs`](../../crates/loader/tests/bibliotecas/cpp.rs)).

Há um limite. Uma exceção de C++ não atravessa uma função do Runtime que chama código do app, como `pthread_once` ou `qsort`: o processo aborta ([limites](../../evidencias/degrau-2/revisao-loader-e-shims.md#limites)).

## A ponte JNI usa a NativeBridge do ART

JNI é a interface pela qual o Java chama código nativo e o nativo chama Java. O ART tem uma interface chamada NativeBridge, feita para aparelhos que rodam bibliotecas de outro processador. O Runtime a implementa no loader ([`ponte.rs`](../../crates/loader/src/ponte.rs), [ADR 0017](../adr/0017-ponte-jni-pela-native-bridge.md)).

- Cada método nativo do app ganha um trampolim, um trecho curto em `MAP_JIT` que troca o primeiro argumento e reorganiza a pilha.
- O código do app recebe uma `JNIEnv` e uma `JavaVM` próprias, com tabelas próprias. As funções variádicas do `JNIEnv` leem os argumentos no formato do Android.
- As bibliotecas JNI do próprio Runtime são compiladas para o macOS e não passam pela ponte.

Um patch pequeno no ART completa três passos que o build de hospedeiro não fazia ([`art/0033`](../../patches/art/0033-native-bridge-no-macos.patch)). Um deles corrigiu um defeito grave: no modo em que o Runtime roda o ART, todo método `@CriticalNative` (um tipo de método nativo sem `JNIEnv`) de um app recebia argumentos errados.

Duas opções foram recusadas: mudar o trampolim de JNI do ART para escolher a ABI por método, e compilar as bibliotecas do Runtime para a ABI do Android ([ADR 0017](../adr/0017-ponte-jni-pela-native-bridge.md#considered-options)).

## O app vê nomes e arquivos do Android

O carregador de bibliotecas do React Native, o SoLoader, procura arquivos: confere se eles existem e lê as dependências antes de carregar. Uma tabela de símbolos em memória não basta. Três peças resolvem isso ([ADR 0018](../adr/0018-nomes-e-arquivos-das-bibliotecas-nativas.md)):

1. `System.mapLibraryName` devolvia `lib<nome>.dylib` no macOS. Um patch faz devolver `.so` ([`libcore/0033`](../../patches/libcore/0033-nome-de-biblioteca-nativa-no-macos.patch)).
2. O Instalador extrai `lib/arm64-v8a/*.so` do APK para a Instalação, a cópia do app e dos dados dele na máquina ([instalar e abrir](instalar-e-abrir.md)).
3. Em `/system/lib64` o app vê arquivos ELF de fachada, gerados a partir da mesma tabela de símbolos que o loader usa ([`fachada_elf.rs`](../../crates/loader/src/fachada_elf.rs)). Cada símbolo aponta para uma instrução de parada, porque o código não está ali. O loader nunca lê esses arquivos.

O loader só lê bibliotecas da Instalação e as de sistema que ele atende. Qualquer outro caminho é recusado.

## Um símbolo que falta falha pelo nome

Não existe função vazia. Se uma biblioteca importa um símbolo forte que o Runtime não tem, o carregamento falha com `cannot locate symbol "<nome>" referenced by "<caminho>"` ([`carregador.rs`](../../crates/loader/src/carregador.rs)). Um símbolo fraco sem definição vira zero, como no Android.

O escopo dos shims é uma lista: os símbolos que o App âncora e o app de teste importam, extraídos por script. A verificação falha se faltar um símbolo da lista e também se os shims exportarem um que ninguém importa ([`cobertura_dos_shims.py`](../../scripts/cobertura_dos_shims.py)). A `libz.so` é um caso extremo: ela existe sem nenhum símbolo, porque uma biblioteca a declara como dependência e não importa nada dela ([`processo.rs`](../../crates/loader/src/processo.rs)).

Cada função dos shims tem teste, e uma biblioteca de conformidade compilada com o NDK (o kit de compilação nativa do Android) chama cada símbolo da lista pelo loader ([`conformidade.rs`](../../crates/shims/tests/conformidade.rs)). Os valores esperados vêm do código da bionic e da documentação. Nenhum foi medido num Android.

## Armadilhas

| Sintoma | Causa | Solução |
|---|---|---|
| O app procura `lib<nome>.dylib` e não acha a biblioteca dele | `System.mapLibraryName` do macOS | [`libcore/0033`](../../patches/libcore/0033-nome-de-biblioteca-nativa-no-macos.patch) |
| `SIGSEGV` ao medir texto | Argumentos de pilha compactados pela ABI da Apple no trampolim do ART | [`art/0031`](../../patches/art/0031-argumentos-de-pilha-na-abi-da-apple.patch) |
| Método `@CriticalNative` recebe argumentos trocados | O ART informava o tipo errado à ponte | [`art/0033`](../../patches/art/0033-native-bridge-no-macos.patch) |
| Uma biblioteca escreve num `Bitmap` e vermelho e azul saem trocados | O Skia, que desenha o Android, usa BGRA no macOS | Skia em RGBA ([Degrau 2](../roadmap/degrau-2-biblioteca-nativa.md#estado-das-metas-dos-shims)) |
| `FUTEX_WAKE` conta threads já acordadas | A espera por endereço do macOS responde assim | Fila própria por endereço ([`futex.rs`](../../crates/shims/src/futex.rs)) |
| Uma biblioteca carregada por `System.load` direto encerra o processo | O `JNI_OnLoad` dela pede outra que o app marca como em carga no próprio código | Carregar pelo código do app ([teste](../../scripts/teste_bibliotecas_do_orca.py)) |

## Números medidos

| O que | Valor | Onde foi medido |
|---|---|---|
| Ligar as 31 bibliotecas do App âncora, sem rodar inicializadores | cerca de 40 ms | MacBook do projeto, 2026-12-22 ([Degrau 2](../roadmap/degrau-2-biblioteca-nativa.md#o-loader)) |
| Carregar e iniciar as 31 fora da VM | 29 ms | idem |
| Código das 31 bibliotecas em memória privada | 29 MB | MacBook M4, macOS 26.7.4 ([ADR 0016](../adr/0016-memoria-do-codigo-carregado.md#consequences)) |
| Cópia extraída das bibliotecas na Instalação | 29 MB a mais em disco | ([ADR 0018](../adr/0018-nomes-e-arquivos-das-bibliotecas-nativas.md#consequences)) |

## Sem resposta ainda

- Nenhum valor esperado dos shims foi medido num Android real.
- O custo da ponte JNI por chamada não foi isolado.
- Descarregar uma biblioteca pela coleta do carregador de classes do Java não foi testado ([relatório do loader](../../evidencias/degrau-2/relatorio-loader.md)).
- Versões de símbolo são ignoradas. Nenhuma das 31 bibliotecas define um nome em mais de uma versão.
- Bibliotecas x86_64, APIs gráficas nativas (EGL, GLES, Vulkan) e áudio nativo estão fora do escopo. As funções de `ANativeWindow` falham com o nome no log.
- O Runtime não executa processo filho, e `popen` falha.
- As bibliotecas do APK não têm sockets: os shims não os oferecem ([rede e certificados](rede-e-certificados.md)).

## Onde ler mais

- [Degrau 2: biblioteca nativa pelo SoLoader](../roadmap/degrau-2-biblioteca-nativa.md)
- [ADR 0016: memória do código carregado](../adr/0016-memoria-do-codigo-carregado.md)
- [ADR 0017: ponte JNI pela NativeBridge](../adr/0017-ponte-jni-pela-native-bridge.md)
- [ADR 0019: shims em duas camadas](../adr/0019-shims-de-bionic-em-duas-camadas.md)
- [Código do loader](../../crates/loader/src/lib.rs) e [dos shims](../../crates/shims/src/lib.rs)
- [React Native e Hermes](react-native-e-hermes.md), o primeiro grande usuário destas bibliotecas
