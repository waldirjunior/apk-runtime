---
status: accepted
---

# Binder, Parcel e fila de mensagens dentro do processo, sem o driver de binder

Os nativos de `android.os.Binder`, `android.os.Parcel` e `android.os.MessageQueue` são código do Runtime, porque a biblioteca de runtime de hospedeiro do AOSP só os tem no Linux (`host_linux` em `frameworks/base/core/jni/Android.bp`, sobre o `libbinder` e o `Looper` do `libutils`). Todo objeto binder está no próprio processo; o `Parcel` tem o formato de dados do Android; a espera da fila de mensagens é da camada de hospedeiro. A lógica fica no crate `host` (`crates/host`, Rust); a cola de JNI (`glue/jni`, C++) só converte entre o Java e a interface em C de `crates/host/include/host/`. Proposto em 2026-12-19, na meta B.2 do [Degrau B](../roadmap/degrau-b-framework-sem-janela.md); Aceito pelo dono do projeto em 2026-12-19, no fechamento do Degrau B.

## O que o código mostra

Conferido no `frameworks/native` (`libs/binder`) e no `frameworks/base` baixados:

- O `libbinder` tem uma variante sem o driver do kernel (`libbinder_sdk`, `libbinder_rpc_no_kernel`; sem `BINDER_WITH_KERNEL_IPC`). Nela o `Parcel.cpp` guarda os dados, mas em 12 pontos (gravar e ler objeto binder, descritor de arquivo, `appendFrom` com objetos, token de interface) um `Parcel` que não é de binder por RPC para em `LOG_ALWAYS_FATAL("Binder kernel driver disabled at build time")`. O framework grava binder e descritor em `Parcel` comum (`Bundle`, `Intent`, o token de toda interface AIDL). Compilar o `Parcel.cpp` no macOS pede também os ajustes de `endian.h`, `SOCK_CLOEXEC` e `MSG_CMSG_CLOEXEC` das partes de RPC.
- O JNI do `Parcel` e do `Binder` no AOSP (`android_os_Parcel.cpp`, `android_util_Binder.cpp`) depende do `libbinder` e do `JavaBBinder`, também só Linux.
- A `MessageQueue` do Android 16 dorme em `nativePollOnce` com prazo, é acordada por `nativeWake` de qualquer thread e observa descritores (`nativeSetFileDescriptorEvents`), devolvendo os eventos ao Java por `dispatchEvents`.

## Como funciona

- **Parcel** (`crates/host/src/parcel.rs`): os dados com as regras do `Parcel` do Android 16, conferidas no `Parcel.cpp`: little-endian, cada escrita em múltiplo de 4 bytes com o enchimento zerado, `String16` e `String8` com comprimento e NUL, o crescimento da capacidade (`(tamanho + pedido) * 3 / 2`, mínimo 128), o token de interface (política de StrictMode, fonte de trabalho, cabeçalho `SYST`, nome), a recusa de ler objeto como dado e os códigos de estado do `libbinder` com os valores do Android. O objeto binder e o descritor ocupam os 24 bytes de um `flat_binder_object`, com o deslocamento na tabela de objetos: o valor do binder é a referência que a cola deu ao objeto Java (global, contada pelos `Parcel` que a guardam), e o do descritor é uma cópia de posse do `Parcel`. O blob vai sempre no próprio `Parcel`. 56 nativos, os 56 da classe, com o comportamento visto pelo Java de `android_os_Parcel.cpp` (mesmos retornos, exceções e mensagens).
- **Binder** (`glue/jni/binder.cpp`): identidade de chamada, política de StrictMode e fonte de trabalho por thread, como o `IPCThreadState`; a identidade é a do processo, salvo o que o Java troca com `clearCallingIdentity` e `restoreCallingIdentity`. Chamada a serviço dentro do processo é chamada de método Java (`Stub.asInterface` acha o objeto local por `queryLocalInterface`), nunca transação. `BinderInternal.getContextObject`, o registro de serviços, é a meta B.3.
- **MessageQueue** (`crates/host/src/fila.rs`): kqueue com um evento de usuário para acordar e os filtros de leitura e escrita para os descritores; erro e desligamento do outro lado viram `EVENT_ERROR`, como no Android.
- **Process e Trace**: `setArgV0Native` dá o nome à thread (o macOS não troca o nome do processo), `sendSignal` traduz o sinal pela tabela do [ADR 0008](0008-constantes-do-sistema-com-valores-do-android.md); `Trace` e as categorias do Perfetto com o rastreamento desligado, o comportamento de aparelho sem rastreador.
- **Serviços falsos** (B.3 e B.5): cada um é um objeto Java do processo que estende o `Stub` da interface AIDL do framework por uma classe base gerada do `classes.jar` (`compilacao/ferramentas/nao_atendidos.py`), em que todo método falha com o nome do serviço e do método; o serviço sobrescreve só o que atende. Um método novo numa versão nova do framework nasce recusado.
- **Memória compartilhada com o `system_server`** (`ApplicationSharedMemory`, B.5): o gerente de atividades falso a cria e entrega ao app só para leitura, pelos nativos do `core/jni` do r1; os dois lados estão no mesmo processo, e a região é o ashmem de hospedeiro do `libcutils`, um arquivo temporário já apagado.
- **Nativos de plataforma sem o recurso do Android** (B.5): o `GraphicsEnvironment` responde como um aparelho sem driver de GPU atualizável, sem ANGLE e sem estatísticas de GPU (`glue/jni/ambiente_grafico.cpp`), porque o Runtime desenha com o Skia na CPU; o `libstats_jni` e o `libframework-connectivity-tiramisu-jni`, que o framework carrega pelo nome, são bibliotecas do Runtime que carregam sem registrar nativo (sem statsd o átomo é descartado; a contagem de tráfego por uid é eBPF do Linux).
- **Canal de entrada** (B.6): o `InputChannel` é um par de sockets locais de datagrama do crate `host` (`crates/host/src/entrada.rs`; o macOS não tem `SOCK_SEQPACKET` para socket local), e o `InputEventReceiver` observa o lado da janela na fila de mensagens, como o Android. O serviço de janelas abre o par e entrega o lado da janela; neste Degrau o lado do sistema não publica evento, e evento que chegue ao receptor para o processo com o nome. Os nativos de `Parcel` do canal não são registrados: o canal não cruza processo.
- Nativo que o caminho ainda não pediu não é registrado: falha com `UnsatisfiedLinkError` e o nome do método, nunca com sucesso falso.

## KeyCharacterMap

O mapa de caracteres de teclado entra na mesma regra (B.6): os nativos de `android.view.KeyCharacterMap` são do Runtime, com o leitor de arquivos `.kcm` no crate `host` (`crates/host/src/mapa_de_teclas.rs`) e o registro em `glue/jni/mapa_de_teclas.cpp`. O `KeyCharacterMap` do `libinput` (`frameworks/native/libs/input`) não entra porque depende do `Parcel` do `libbinder` (`readFromParcel` e `writeToParcel`, no `KeyCharacterMap.cpp` e no `Input.cpp`, que o `getEvents` puxa pelo `KeyEvent`), de cabeçalhos gerados pelo `aidl` em C++ (`android/os/IInputConstants.h` e outros, incluídos por `input/Input.h`; o `IInputConstants` é uma interface AIDL, e o cabeçalho gerado inclui `binder/IInterface.h`) e, pela tabela de nomes de tecla do `InputEventLabels.cpp`, de cabeçalhos UAPI do kernel (`linux/input.h`, `linux/input-event-codes.h`, GPL-2.0 WITH Linux-syscall-note), fora pelo [ADR 0002](0002-zero-gpl-no-runtime.md).

- O leitor aceita o formato que o `Virtual.kcm` do `frameworks/base` usa (tipo do teclado, blocos de tecla com rótulo, comportamentos por combinação de modificadores, caracteres literais, `none`, `fallback`) e recusa, com o arquivo e a linha, o resto do formato (`map`, `number`, `replace`) e o que não for do formato. A busca do comportamento segue o `libinput`: o último declarado primeiro, e CTRL, ALT e META exatos.
- A tabela de nomes de tecla e os bits de estado meta são gerados no build (`crates/host/build.rs`) do `android/keycodes.h` e do `android/input.h` do NDK (Apache-2.0), não copiados à mão.
- Registrados só o descarte, `nativeGetKeyboardType` e `nativeGetCharacter`; os demais falham pelo nome, e os de `Parcel` não existem, porque o serviço `input` falso entrega o mapa no mesmo processo. O serviço `input` tem só o teclado virtual (id -1), com o mapa do `/system/usr/keychars/Virtual.kcm` do pacote.
- O `MotionEvent` e o `KeyEvent` nativos, que o Degrau 1 vai precisar para as teclas e o ponteiro do macOS, ficam para uma decisão no início dele (o `Input.cpp` do AOSP com patches, ou nativos próprios). Decidido no Degrau 1: ver o [ADR 0014](0014-camada-de-hospedeiro-da-janela.md).

## Considered Options

- **`Parcel` do `libbinder` sem o driver:** recusado. Para o processo ao gravar binder ou descritor em `Parcel` comum; fazê-lo funcionar é reescrever, por patch, o caminho de objetos do kernel em 12 pontos de `Parcel.cpp`, e ainda trazer o `android_util_Binder.cpp`.
- **`libbinder` com o driver:** impossível; não há driver de binder no macOS.
- **Os nativos em Java por reescrita de bytecode**, como o Ravenwood faz com a `MessageQueue`: o ART não tem reescrita de bytecode, e substituir a classe vai contra a regra do Degrau de zero substituição.
- **A lógica em C++ na cola:** recusado pela arquitetura; a camada de hospedeiro é Rust e só ela chama o sistema (kqueue, `fcntl`, `kill`).

## Consequences

- Os bytes de dados de um `Parcel` são os do Android; `marshall` recusa `Parcel` com objetos, como no Android. O binder e o descritor só valem dentro do processo, que é o que o Runtime tem.
- Blob grande vai no próprio `Parcel`, sem memória compartilhada; `getOpenAshmemSize` é sempre 0.
- O uid de chamada é o uid do Android do processo, o da Instalação, que o crate `host` lê da fachada ([ADR 0012](0012-caminhos-do-android-no-processo-inteiro.md), seção do uid); o uid do macOS fica na fronteira com o hospedeiro.
- Os testes do formato e da fila são unitários em Rust (`cargo test -p host`); a cola é coberta pelo programa da B.2 na verificação local.

## Nota de 2026-12-24

A regra de não substituir classe do framework ganhou uma exceção depois deste ADR. `MessageQueue` e `Looper` saem da montagem do framework sem as chamadas de rastreamento, que não faziam nada e custavam um terço das chamadas de cada mensagem ([registro](../../patches/frameworks/rastreamento-fora-da-fila-de-mensagens.md)). O desenho do Binder, do `Parcel` e da fila não muda.
