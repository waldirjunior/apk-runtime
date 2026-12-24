---
status: accepted
---

# A ponte JNI entre as duas ABIs pela NativeBridge do ART

As bibliotecas do APK entram no ART pela interface NativeBridge dele (`art/libnativebridge`, Apache-2.0), feita para bibliotecas nativas de outra ABI. O Runtime implementa a versão 8 dela no loader (`crates/loader/src/ponte.rs`), e o código do app recebe uma `JNIEnv` e uma `JavaVM` próprias. As bibliotecas JNI do próprio Runtime continuam na ABI da Apple e não passam pela ponte. Aceito pelo dono do projeto em 2026-12-23, no fechamento do Degrau 2.

## O que o código mostra

Lido em `android-16.0.0_r4`:

- O `libnativeloader` de hospedeiro (`native_loader.cpp`, ramo sem `ART_TARGET_ANDROID`) tenta o `dlopen` do sistema e, se ele falha e `NativeBridgeIsSupported` aceita o caminho, carrega pela ponte. A biblioteca fica marcada, e o ART pede à ponte cada método nativo dela, com o nome e a descrição curta (`shorty`).
- No `RegisterNatives` (`jni_internal.cc`), o ART pergunta à ponte se cada ponteiro é dela (`isNativeBridgeFunctionPointer`, versão 8) e troca o que for por um trampolim. A troca (`GenerateNativeBridgeTrampoline`) só compila com `ART_TARGET_ANDROID`; fora dele, devolve o ponteiro como veio.
- `PreInitializeNativeBridge` (`native_bridge_art_interface.cc`) não faz nada no macOS, porque cria um espaço de montagem do Linux. Sem ela a ponte fica no estado errado e a inicialização falha.

## Como funciona

- O ART recebe `-XX:NativeBridge` e `-Xforce-nb-testing`. Um patch pequeno (`patches/art/0033`) faz no macOS os dois passos acima: a preparação, sem o espaço de montagem, e o trampolim do `RegisterNatives`. Ele também faz o ART dizer à ponte quando um método é `@CriticalNative`, o que o modo restrito escondia. O resto do ART não muda (corrigido em 2026-12-23, depois do aceite).
- **Trampolim.** Um por método: 32 bytes em memória `MAP_JIT` ([ADR 0016](0016-memoria-do-codigo-carregado.md)), que levam a uma entrada comum. Ela troca a `JNIEnv` do ART pela do app e passa os argumentos da pilha do formato da Apple, em que cada um ocupa o próprio tamanho, para o do Android, em que cada um ocupa 8 bytes. `JNI_OnLoad` e `JNI_OnUnload` trocam a `JavaVM`. O método `@CriticalNative` com tudo em registradores é chamado direto.
- **`JNIEnv` do app.** Um objeto por thread, com tabela própria. A maioria das funções troca o ambiente e salta para a do ART. As que recebem um inteiro menor que 32 bits o estendem antes, porque a ABI da Apple conta com isso e a do Android não garante. As variádicas e as de `va_list` leem os argumentos no formato do Android (`shims::variadicas`) pela descrição do método e chamam a forma `...A` do ART.
- **`JavaVM` do app.** Uma, também com tabela própria: os ambientes que ela entrega são os do app. Pedido de JVMTI volta `JNI_EVERSION`.

## Considered Options

- **NativeBridge do ART (escolhida).** Interface pública e estável do projeto, usada em aparelhos com processador de outra arquitetura; o ART já faz a busca do símbolo, a ligação ao carregador de classes e a troca dos ponteiros registrados.
- **Trampolim genérico de JNI do ART com a ABI escolhida por método:** recusada. É mudança no caminho quente do ART, em C++ e em montagem, e não resolve a `JNIEnv`.
- **Compilar as bibliotecas JNI do Runtime para a ABI do Android:** recusada. Elas chamam o ART, o libc++ e o sistema, que são da ABI da Apple, e o problema só mudaria de fronteira.
- **Uma `JNIEnv` só, que descobre quem chama pelo endereço de volta:** recusada. Custa uma busca por chamada e falha com chamada em cauda.

## Consequences

- Chamar um método nativo do app custa a mais uma entrada em montagem e uma função em Rust. O interpretador do ART pesa muito mais; o Degrau 3 mede.
- Os trampolins ficam até o fim do processo. O mesmo método pedido de novo recebe o mesmo.
- O ART procura o `JNI_OnLoad` como o `dlsym` do Android, também nas dependências da biblioteca.
