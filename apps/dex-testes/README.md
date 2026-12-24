# dex-testes

Conjunto DEX de teste do [Degrau 0](../../docs/roadmap/degrau-0-art-macos.md), meta D0.1. Programas de linha de comando, um por capacidade da VM, cada um terminando no marcador `MARCADOR d0 <capacidade>`.

| Pasta ou arquivo | Conteúdo |
|---|---|
| `java/dextestes/` | Um programa por capacidade: classes e herança, exceções, reflexão, threads e sincronização, coleta de lixo sob pressão, strings e coleções, arquivos, sockets locais, JNI e a convenção de chamada do JNI com muitos argumentos de tamanhos mistos (`AbiJni`, do Degrau B, B.6, que prende a ABI arm64 da Apple no trampolim genérico de JNI do ART) |
| `jni/` | Biblioteca nativa dos programas de JNI, compilada para o hospedeiro contra o `jni.h` do `libnativehelper` do AOSP |
| `esperado/` | A saída exata de cada programa, um arquivo por programa |
| `programas.json` | Classe, capacidade, opções da VM e argumentos de cada programa. `{pasta_vazia}` é uma pasta nova e vazia; `{biblioteca_jni}` é o caminho absoluto da biblioteca nativa |

## Regras

- A saída esperada vem da especificação da linguagem Java e das APIs usadas, não da execução em alguma VM. Só aparece na saída o que a especificação fixa: nada de mensagem de exceção lançada pela VM, ordem de mapa por hash, número de porta, tempo ou endereço de objeto.
- Os programas compilam contra a API pública do Android 36 (`android.jar` do SDK), com linguagem Java 8, e viram DEX pelo `d8` do SDK. Nada do SDK vai para a saída.
- `scripts/compilar-dex-testes` gera `saida/dex-testes/`: `classes/`, `dex-testes.jar` (DEX) e `libdextestes_jni.dylib`. Os testes unitários (`scripts/teste_dex_testes.py`) conferem essa árvore e rodam os programas na JVM do hospedeiro para provar que eles produzem a saída esperada; divergência ali é defeito do programa ou da saída esperada, e se corrige pela especificação.
- A execução no ART do macOS é das metas D0.5 e D0.6.
