---
status: accepted
---

# O SQLite do framework é o do AOSP, compilado no `libandroid_runtime`

O `android.database.sqlite` do framework chama nativos que o Runtime não tinha, e o Orca Mobile guarda as preferências dele num banco (`RKStorage`, do AsyncStorage). O Runtime compila o SQLite do AOSP (`external/sqlite`, 3.44.3, a versão do Android 16) e as seis fontes de `core/jni` que o ligam ao Java. Aceito pelo dono do projeto em 2026-12-24; proposto em 2026-12-23, na meta D5.6 do [Degrau 5](../roadmap/degrau-5-orca-tela-inicial.md).

## Como funciona

- **O módulo é o do `Android.bp`:** o `libsqlite` com o `libsqlite3_android`, que registra em cada banco as funções e as ordenações do Android (`LOCALIZED`, `PHONE_NUMBERS_EQUAL`), sobre o ICU do libcore. As opções de compilação são as do Android: arquivo temporário na memória, `auto_vacuum`, apagamento seguro, FTS3 e FTS4.
- **Licença:** o SQLite é de domínio público, e a parte do Android é Apache-2.0. As duas estão na lista do G1.
- **O `CursorWindow` fica sem `Parcel`** (`patches/frameworks/base/0075`), porque o Runtime não tem o `libbinder` ([ADR 0010](0010-binder-parcel-e-fila-de-mensagens-dentro-do-processo.md)). Quem consulta e quem responde estão no mesmo processo.
- **Os arquivos passam pela fachada.** O SQLite confere o caminho pasta por pasta, a partir de `/data`, e pergunta o tamanho do bloco do volume de `/data`. No Android essas pastas existem e respondem a quem só passa por elas. A fachada passou a fazer o mesmo, para qualquer programa, e continua a recusar quem lista, abre ou escreve nelas ([ADR 0012](0012-caminhos-do-android-no-processo-inteiro.md)).

## Considered Options

- **O SQLite do macOS (`libsqlite3.dylib`):** recusada. É API do sistema fora da camada de hospedeiro (G7), muda de versão com o macOS e não tem as funções do Android.
- **Reescrever os nativos em Rust sobre um crate de SQLite:** recusada. São 2.400 linhas de JNI que o AOSP já dá, e o comportamento que o app vê é o delas.
- **Biblioteca à parte, carregada quando alguém abre um banco:** recusada. Quase todo app abre um, e o SQLite cabe em cerca de 1 MB do `libandroid_runtime`.

## Consequences

- `CursorWindow` entre processos falha pelo nome (`nativeCreateFromParcel`, `nativeWriteToParcel`).
- `external/sqlite` segue a tag do `frameworks/base` (`android-16.0.0_r1`, [ADR 0011](0011-par-java-jni-do-frameworks-base-do-mesmo-fonte.md)): os dois mudam juntos.
