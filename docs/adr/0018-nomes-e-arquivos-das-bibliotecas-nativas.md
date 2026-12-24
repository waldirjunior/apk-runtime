---
status: accepted
---

# O app vê as bibliotecas nativas com nome e arquivo do Android

Para o código do app, uma biblioteca nativa se chama `lib<nome>.so` e é um arquivo: as dele ficam em `/data/app/<pacote>/lib/arm64`, extraídas do APK pelo Instalador, e as de sistema do Android ficam em `/system/lib64`, como arquivos ELF de fachada. As bibliotecas do próprio Runtime continuam em arquivos `.dylib`. Fecha a escolha que o [ADR 0012](0012-caminhos-do-android-no-processo-inteiro.md) deixou para este Degrau e detalha a fachada do [ADR 0004](0004-shims-de-host-em-vez-de-bionic-real.md). Aceito pelo dono do projeto em 2026-12-23, no fechamento do Degrau 2.

## O que o código mostra

- O SoLoader 0.12.1, o do React Native 0.88, monta o nome do arquivo com `System.mapLibraryName` e o procura em `nativeLibraryDir`, no APK e em `/system/lib64`. Antes de carregar uma biblioteca do app ele lê o `DT_NEEDED` do arquivo e carrega cada dependência.
- `System.mapLibraryName` devolvia `lib<nome>.dylib` no macOS (`ojluni`, `jvm_md.h`). Com isso nem o SoLoader nem o `DexPathList` do framework achariam as bibliotecas do APK.
- A Sonda do apksim morreu porque não havia arquivo `libdl.so` em `/system/lib64`.

## Como funciona

- **Nome.** `patches/libcore/0033` faz `System.mapLibraryName` devolver `.so`. O `dlopen` da libc de fachada, que é por onde o ART abre as bibliotecas do Runtime, acha pelo nome `libx.so` o arquivo `libx.dylib` ao lado, se não houver um `libx.so`.
- **Bibliotecas do app.** O Instalador extrai `lib/arm64-v8a/*.so` do APK para `lib/arm64/` da Instalação, mesmo quando o manifesto diz que o app as lê de dentro do APK. A fachada as mostra só para leitura no caminho que o serviço de pacotes informa. APK que só tem bibliotecas de outra arquitetura é recusado ao instalar.
- **Bibliotecas de sistema.** `gerar-fachada-de-sistema` (`crates/loader`) grava, ao montar o pacote, um ELF por biblioteca que o loader atende, a partir da mesma tabela de símbolos que ele usa para ligar. O arquivo diz o nome, as dependências e os símbolos; cada símbolo aponta para uma instrução de parada, porque o código está no processo, e não ali. O loader nunca lê esses arquivos: `/system/lib64/libc.so` é a tabela.
- **De onde se carrega (G6).** O loader só lê bibliotecas das raízes da Instalação, resolvidos os links simbólicos, e atende as de sistema pela tabela. Qualquer outro caminho é recusado com a mensagem do Android.

## Considered Options

- **Renomear as bibliotecas do Runtime para `.so`:** recusada. `liblog` e `libz` existem dos dois lados: o arquivo do Runtime ocuparia o nome do de fachada.
- **Carregar direto de dentro do APK:** adiada. A pasta vem primeiro na ordem do SoLoader, e nenhum app da Escada precisa.
- **Arquivos de fachada vazios, só com o nome:** recusada. Quem lê os símbolos do arquivo, como faz uma ferramenta de diagnóstico, veria uma biblioteca que não corresponde à do processo.

## Consequences

- A Instalação guarda as bibliotecas duas vezes, no APK e extraídas. No Orca Mobile são 29 MB a mais.
- Biblioteca de sistema que o loader não atende não tem arquivo, e o app recebe o erro de biblioteca ausente ao procurá-la, como num aparelho sem ela.
- O nome `liblog.so` em `/system/lib64` é o do Android. Código do Runtime que abra uma biblioteca própria pelo nome usa `.dylib`.
