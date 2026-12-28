# crates

Código Rust do Runtime, um crate por peça: camada de hospedeiro, loader, shims, fachada de sistema, Instalador, Lançador e linha de comando. Todos fazem parte do workspace definido no `Cargo.toml` da raiz.

`host` é a camada de hospedeiro e a fachada de sistema. `instalacao` é o formato de uma Instalação (o `instalacao.json`, as pastas e a regra do nome do pacote), que a fachada lê e o Instalador escreve. `instalador` é o comando `apk-runtime`, que instala, abre, lista e remove apps, e a lógica da janela que fará o mesmo (`painel`); `scripts/empacotar` o põe na raiz do pacote do Runtime. `loader` carrega as bibliotecas ELF do APK, liga-as aos shims e faz a ponte JNI entre a ABI do Android e a do hospedeiro ([ADR 0016](../docs/adr/0016-memoria-do-codigo-carregado.md), [ADR 0017](../docs/adr/0017-ponte-jni-pela-native-bridge.md)). `shims` são as funções de `libc`, `libm`, `liblog`, `libandroid` e `libjnigraphics` que as bibliotecas ELF dos apps importam, com a ABI do Android traduzida para a do hospedeiro.

Só os crates `host`, `loader` e `shims` podem usar `unsafe`. Os demais declaram `#![forbid(unsafe_code)]` na raiz do crate, e a verificação local falha se faltar. Só o crate `host` chama API do sistema operacional.
