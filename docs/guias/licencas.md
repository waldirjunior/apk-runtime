# Licenças: o que entrou, o que ficou de fora e por quê

Este guia responde que código de terceiros o Runtime usa, que projetos parecidos foram deixados de lado por causa da licença, e como a regra é conferida a cada mudança.

Estado: a lista de licenças aceitas está fechada e é conferida por um programa; o que falta é a revisão de um advogado e a decisão sobre redistribuir o `framework.jar`.

Nada aqui é parecer jurídico. É a leitura técnica que o projeto fez e registrou.

## O problema

Quase tudo de que um runtime Android precisa já foi escrito por alguém. O Android é aberto, e há projetos que rodam apps Android em Linux, Windows e macOS. O código estar publicado não quer dizer que ele possa entrar em outro produto. A licença diz em que condições.

O projeto decidiu cedo que nenhum código sob GPL ou AGPL entra no Runtime ([ADR 0002](../adr/0002-zero-gpl-no-runtime.md)). Essas licenças pedem que o programa que incorpora o código seja distribuído sob a mesma licença. Código sem licença declarada também fica fora: sem ela, ninguém deu permissão de uso.

Isso obrigou a reescrever peças que já existiam. Em troca, o projeto pôde escolher a própria licença.

## A licença do próprio projeto

O código do projeto é aberto, sob a Mozilla Public License 2.0 ([ADR 0048](../adr/0048-projeto-aberto-sob-a-mpl.md), [`LICENSE`](../../LICENSE)). Quem distribui uma versão com arquivos do projeto alterados publica essas alterações. O resto do programa em que esses arquivos entram fica sob a licença que o autor dele escolher.

Duas partes do repositório não estão sob a MPL:

- **O que foi adaptado de outro projeto** continua sob a licença de origem. O [`NOTICE`](../../NOTICE) lista cada arquivo.
- **Um patch** segue a licença do arquivo que altera ([`patches/README.md`](../../patches/README.md)). Os da biblioteca Java do Android seguem sob a GPLv2 com Classpath Exception.

## O que pode entrar

Entra código sob Apache-2.0, BSD, MIT, ISC, zlib, Unicode-3.0 ou em domínio público ([guardrails, G1](../guardrails.md)). Há exceções, e cada uma vale só para o projeto citado:

| Exceção | Licença | Por que foi aceita |
|---|---|---|
| `libcore/ojluni`, a biblioteca Java do Android, e `openjdkjvm`, a parte do ART que a atende. Os dois derivam do OpenJDK | GPLv2 com Classpath Exception | Sem ela não há framework. A exceção permite ligar código sob outra licença a esse código ([ADR 0002](../adr/0002-zero-gpl-no-runtime.md)) |
| FreeType, que lê e desenha fontes | FreeType License, e nunca a alternativa GPLv2 | O texto do Android depende dele |
| libpng e libjpeg-turbo, que leem imagens | As licenças próprias de cada um | O mesmo |
| `org.w3c.dom`, no `libcore`, e o `apache-xml` | Licença de software da W3C, de 2002 | São parte da biblioteca Java. O texto acompanha o produto ([`third_party/w3c`](../../third_party/w3c/LICENSE)) |
| CEF, o Chromium embutível, sem alteração e como biblioteca separada | BSD, com partes sob LGPL e MPL dentro do pacote | Não há WebView sem um motor de páginas ([guardrails, G1](../guardrails.md#g1-licenças)) |

Os avisos que essas licenças pedem estão em [`THIRD_PARTY.md`](../../THIRD_PARTY.md), com a origem e o commit de cada projeto.

## Por que o caso do CEF é diferente

O pacote oficial do CEF é uma biblioteca só, de 234 MB, com o Chromium inteiro. O inventário achou partes sob LGPL (o Blink, que é o motor da página, o FFmpeg e a libusb) e sob MPL (Symphonia e hunspell) ([inventário](../pesquisa/webview-cef.md#o-que-está-fora-do-g1)).

Compilar o CEF sem o FFmpeg não resolveria. O Blink tem arquivos sob LGPL, e não existe CEF sem o Blink. A decisão foi redistribuir o pacote oficial, sem mudar nada nele, e cumprir o que as licenças pedem:

1. Mostrar os avisos do CEF e do Chromium.
2. Oferecer o fonte de cada versão distribuída, com cópia própria.
3. Permitir que o usuário troque a biblioteca por uma modificada.
4. Não proibir a modificação nos termos do produto.

O terceiro item encontra um obstáculo do macOS. Com a proteção que a Apple exige para distribuir (hardened runtime), um processo só carrega bibliotecas assinadas pela mesma equipe. Ou o Runtime mantém o direito que afrouxa isso, ou explica ao usuário como reassinar o pacote ([relatório](../../evidencias/degrau-4/relatorio-webview.md#o-que-as-próximas-etapas-precisam-saber)). A escolha ficou para quando houver distribuição.

## O que ficou de fora

### Projetos que resolvem o mesmo problema

O projeto não copia nem adapta código de nenhum destes ([guardrails, G1](../guardrails.md)). As licenças foram levantadas em 2026-12-17 ([fontes públicas](../pesquisa/fontes-publicas.md)) e, para o Windows, em 2026-12-24 ([estudo](../pesquisa/windows.md#o-que-já-existe)).

| Projeto | Motivo |
|---|---|
| [ATL](https://gitlab.com/android_translation_layer/android_translation_layer), [WineDroid](https://github.com/sohzm/winedroid), [Waydroid](https://github.com/waydroid/waydroid) | GPL-3.0 |
| Anzu, Mac.apk, Shiraz | GPL-3.0 ou AGPL-3.0 |
| `bionic_translation`, do ATL | Nenhuma licença declarada |
| libhybris | Licença mista, não confirmada |
| Tradutores de ARM para x86 (`libhoudini`, `libndk_translation`) | Fechados, com termos que não cobrem este uso ([pesquisa](../pesquisa/traducao-arm64-x86_64-windows.md)) |

A `bionic_translation` mostra por que conferir. Uma primeira anotação do projeto dizia que ela era MIT. A conferência no repositório mostrou que não há arquivo de licença, e que ela deriva de outro projeto também sem licença ([correção](../pesquisa/fontes-publicas.md#correções-a-notas-anteriores)).

### HotSpot, o plano B

Havia um caminho mais curto para rodar Java no macOS: traduzir o DEX, o formato do Android, para o bytecode do HotSpot, a máquina virtual do OpenJDK. Um projeto aberto já faz isso. O HotSpot é GPLv2, e pela leitura do projeto a Classpath Exception vale para a biblioteca de classes, e não para a máquina virtual. Ele ficou como plano B, e adotá-lo exigiria rever a regra ([ADR 0003](../adr/0003-art-portado-em-vez-de-hotspot.md)). O porte do ART funcionou, e o plano B não foi preciso.

### Peças do próprio Android

O AOSP também tem partes que não passam na regra:

| Peça | O que é | O que o Runtime perde |
|---|---|---|
| DNG SDK, da Adobe, e `piex` | Leitura de fotos RAW no Skia | Fotos RAW ([patch](../../patches/external/skia/0001-codec-raw-fora-no-macos.patch)) |
| `libultrahdr` e `image_io` | JPEG com mapa de ganho, sob termos da Adobe | `YuvImage`, usado por câmera ([patch](../../patches/frameworks/base/0002-yuvimage-fora-do-registro-de-hospedeiro.patch)) |
| Cabeçalhos do kernel do Linux (`linux/input.h`) | GPL-2.0 com nota de syscall | Nada: a tabela de teclas é gerada dos cabeçalhos do NDK ([ADR 0010](../adr/0010-binder-parcel-e-fila-de-mensagens-dentro-do-processo.md#keycharactermap)) |
| As autoridades certificadoras do Android | Licença fora da lista | Nada: o app usa as do macOS ([rede e certificados](rede-e-certificados.md)) |
| A imagem do sistema do SDK | Os termos proíbem redistribuir | Nada: o framework vem de outro pacote ([ADR 0006](../adr/0006-origem-do-framework.md)) |

O nativo que depende de uma dessas peças não vira uma função vazia. Ele não é registrado, e a chamada falha com o nome do método.

### Partes de um projeto aceito

Mesmo num projeto aceito, nem todo arquivo tem a mesma licença. O FreeType traz scripts de build sob GPL, e o libpng traz exemplos sob GPL. O projeto baixa só as pastas que compila, com o motivo do que ficou de fora em [`fontes.json`](../../fontes.json).

## O que foi aproveitado de outros

| Projeto | Licença | O que veio dele |
|---|---|---|
| [`tiann/art-darwin`](https://github.com/tiann/art-darwin) | Apache-2.0 | O ponto de partida do porte do ART. Cada patch derivado cita o commit de origem ([`patches/`](../../patches/README.md)) |
| [`aglose/apksim`](https://github.com/aglose/apksim), que não é a ferramenta de mesmo nome do Google | Apache-2.0 | Referência para o loader e os shims ([`third_party/apksim`](../../third_party/apksim/NOTICE)) |
| bionic, a libc do Android | BSD-2-Clause | Algoritmos e tabelas dos shims ([`THIRD_PARTY.md`](../../THIRD_PARTY.md)) |

## Como a regra é conferida

Um programa roda na Verificação local, o comando único que confere cada mudança, e também antes de cada commit ([`guardrails.py`](../../scripts/guardrails.py)). Ele falha quando encontra:

- uma dependência de Rust ou de Java com licença fora da lista;
- uma pasta em `third_party/` sem origem, commit e licença registrados;
- um arquivo com o texto da GPL fora do lugar previsto;
- um binário baixado sem registro, ou com o SHA-256 diferente do registrado;
- um arquivo de código sem o aviso da licença dele;
- uma licença de exceção usada por outro projeto que não o dela.

A verificação completa confere também a licença de cada arquivo que o build compilou de fato ([`licencas_do_build.py`](../../scripts/licencas_do_build.py)). As outras regras olham o que foi baixado ou declarado, e esta olha o que entra no Runtime.

O último item da lista importa. Aceitar a licença do FreeType para o FreeType não a libera para o próximo projeto que apareça com ela.

O que o programa não vê é a origem de uma ideia. Quem lê um projeto GPL e depois escreve a mesma função pode acabar copiando. Para isso há uma regra de trabalho: toda mudança que importa ou adapta código declara de onde veio.

## Armadilhas

| Sintoma | Causa | Solução |
|---|---|---|
| Um projeto parece ter licença permissiva e não tem nenhuma | A anotação veio de segunda mão | Abrir o arquivo de licença no repositório, e também o do projeto de que ele deriva |
| Um patch no `ojluni` é barrado pela varredura de GPL | O diff traz o cabeçalho GPLv2 do arquivo original | A regra aceita o texto só em `patches/libcore/` e só em arquivo designado para a Classpath Exception ([ADR 0002](../adr/0002-zero-gpl-no-runtime.md)) |
| O JUnit não entra nos testes | EPL, fora da lista | Os testes em Kotlin usam TestNG ([`build.gradle.kts`](../../services/build.gradle.kts)) |
| A licença do pacote não descreve o conteúdo | Um pacote reúne peças de vários projetos | Tabela por peça, como a do [ADR 0006](../adr/0006-origem-do-framework.md#licença-de-cada-peça) |

## Sem resposta ainda

- **Os termos do SDK do Android.** O build usa ferramentas do SDK, como o `d8`, para montar o próprio Runtime. O que os termos do SDK permitem nesse caso não foi confirmado.
- **Um advogado não revisou nada disto.** Os documentos pedem essa revisão antes de qualquer distribuição.
- **O `framework.jar` pode ser redistribuído?** Hoje ele vem do pacote do Robolectric, que declara Apache-2.0. Nada dele é redistribuído até haver decisão. O caminho seguro é compilar o framework do fonte uma vez, num Linux ([ADR 0006](../adr/0006-origem-do-framework.md)).
- **Tirar arquivos do pacote do CEF é modificá-lo?** O Runtime deixa de fora os idiomas que não usa. A leitura do projeto é que não, e ela espera confirmação ([relatório](../../evidencias/degrau-4/relatorio-webview.md#o-que-as-próximas-etapas-precisam-saber)).
- **A `d3dcompiler_47.dll` do CEF para Windows** é da Microsoft e não aparece na lista de créditos do pacote ([windows e linux](windows-e-linux.md)).

## Onde ler mais

- [ADR 0002](../adr/0002-zero-gpl-no-runtime.md), a regra e a exceção da biblioteca Java.
- [ADR 0048](../adr/0048-projeto-aberto-sob-a-mpl.md), a licença do projeto e as que foram recusadas.
- [ADR 0006](../adr/0006-origem-do-framework.md), a licença de cada peça do framework.
- [`THIRD_PARTY.md`](../../THIRD_PARTY.md), o registro e os avisos.
- [Licenças do pacote do CEF](../pesquisa/webview-cef.md#parte-2-licenças-do-pacote-do-cef).
- [O que já existe publicado](../pesquisa/fontes-publicas.md), projeto a projeto.
