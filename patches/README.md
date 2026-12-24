# patches

Patches sobre os fontes do AOSP baixados em `fontes/aosp/`. Um assunto por arquivo, com o motivo no cabeçalho e, quando vier de `tiann/art-darwin`, o commit de origem. Uma subpasta por projeto do AOSP, com o mesmo caminho do projeto (por exemplo, `patches/art/`).

Em `patches/frameworks/base/` ficam patches no código nativo do `frameworks/base` (o JNI e as bibliotecas de C++ que o Runtime compila). Classe Java do framework alterada é outra coisa: entra com registro próprio em `patches/frameworks/`, com o motivo, pela regra do [Degrau B](../docs/roadmap/degrau-b-framework-sem-janela.md). Há uma alteração, em `MessageQueue` e `Looper`: [o rastreamento fora da fila de mensagens](frameworks/rastreamento-fora-da-fila-de-mensagens.md).

Um patch segue a licença do arquivo que altera. O que toca o `libcore/ojluni`, que é do OpenJDK, fica sob a GPLv2 com Classpath Exception e diz no cabeçalho o arquivo mudado e a data, como a licença pede (seção 2a). O texto dela está em [`libcore/LICENSE`](libcore/LICENSE). O mesmo vale para o patch de `art/` que muda o `openjdkjvm/OpenjdkJvm.cc`, que o AOSP também distribui sob essa licença.
