# As licenças do pacote do macOS: o que foi conferido

**Data:** 2026-12-29 · Meta DI.11 da [proposta do Instalador](../roadmap/instalador-proposta.md) · O resumo de uma página, para decidir, está em [`licencas-do-pacote-resumo.md`](licencas-do-pacote-resumo.md)

Leitura técnica, e **não parecer jurídico**. Nenhum advogado revisou. Marcas: **[M]** medido ou executado aqui, **[F]** lido na fonte citada, **[I]** leitura minha.

## Como repetir

| Programa | O que faz | Quando roda |
|---|---|---|
| [`scripts/licencas_do_pacote.py`](../../scripts/licencas_do_pacote.py) | Confere que todo arquivo de `saida/pacote` tem peça, licença aceita e aviso, e grava o `AVISOS.txt` do produto | `scripts/empacotar` grava, e `./verificar` confere |
| [`scripts/inventario_do_framework.py`](../../scripts/inventario_do_framework.py) | Acha o fonte de cada classe e recurso do framework e lê a licença dele | À mão, uma vez por versão do `android-all`. Usa a rede |
| [`scripts/juntar_fontes.py`](../../scripts/juntar_fontes.py) | Junta os fontes que vão na página do binário | À mão, antes de publicar. Não envia nada |

Hoje são 96 arquivos no pacote e 65.828 itens dentro do framework, e o `AVISOS.txt` tem 955 kB [M]. O registro é [`compilacao/licencas/pecas.json`](../../compilacao/licencas/pecas.json), e o inventário, [`framework.tsv`](../../compilacao/licencas/framework.tsv), com uma linha por pacote, projeto, licença e prova. Uma peça que espera decisão aparece em toda verificação, e `licencas_do_pacote.py --para-publicar` falha enquanto houver uma.

## O framework

### De que versão ele é

- O `build.prop` do `android-all` diz `BLR2.250402.052`, com o patch de segurança de 2025-06-05 [F]. **Nenhuma tag nem ramo público do AOSP tem esse nome** [M, na lista de referências do `frameworks/base`].
- O fonte público que corresponde é o da tag `android-16.0.0_r1`, e não o da `r4`, que é a do ART e do libcore ([ADR 0011](../adr/0011-par-java-jni-do-frameworks-base-do-mesmo-fonte.md)).
- **A correspondência foi conferida membro a membro.** Cada classe guarda o nome do arquivo de que saiu. O programa acha esse arquivo na `r1` e exige que o nome de cada campo e método escrito nela esteja no texto dele. Uma classe em que falte um nome não conta como conferida.

| Prova | Classes e recursos | O que quer dizer |
|---|---|---|
| Fonte | 47.180 | O arquivo foi achado, tem o nome de todos os membros, e a licença foi lida no cabeçalho dele ou, sem cabeçalho, na declaração do projeto |
| Gerado | 18.353 | Um gerador do AOSP a fez de um arquivo achado: AIDL, HIDL, proto, aconfig, sysprop, XSD ou `aapt2` |
| Leitura | 295 | Não achei o arquivo. O projeto é deduzido pelo nome do pacote [I] |

**O que isso não prova:** que o código dentro de cada método é igual ao da `r1`. Só compilar do fonte provaria. Os 295 por leitura são `R` e `Manifest`, que o build gera dos recursos, classes que os geradores do Cronet, do AppSearch e do perfetto criam, e umas poucas renomeadas. Todos ficam em projetos sob Apache-2.0, BSD ou domínio público.

### O que há dentro

53.158 classes de 1.708 pacotes, de 75 projetos do AOSP [M]. Os maiores, e todos os que não são só Apache-2.0:

| Projeto | Classes e dados | Licença | Aviso que pede |
|---|---|---|---|
| `frameworks/base` | 34.471 | Apache-2.0, e BSD no `TimeFormatter` | O `NOTICE` dele. O `TimeFormatter` pede citar a Universidade da Califórnia |
| `hardware/interfaces`, `packages/modules/*`, `packages/services/*`, `system/*` e outros do AOSP | 14.743 | Apache-2.0 | O texto da licença |
| `external/libphonenumber` | 2.118 | Apache-2.0 | O texto |
| `external/guava` | 1.936 | Apache-2.0, com trechos em domínio público | O texto |
| `external/bouncycastle` | 1.487 | MIT, na forma da Bouncy Castle | O texto dela |
| `external/cronet` | 947 | BSD-3-Clause | O aviso do Chromium |
| `external/protobuf` | 322 | BSD-3-Clause | O aviso |
| `frameworks/opt/net/ims` | 196 | Apache-2.0, e BSD da Linux Foundation em três | O aviso |
| `external/xz-java` | 119 | Domínio público | Nenhum |
| `external/jsr305` | 64 | BSD-3-Clause | O aviso |
| `external/brotli` | 37 | MIT | O texto |
| `external/icu` | 17 | Unicode-3.0 | O texto |

O pacote `res/` do jar são os três mapas de tipos de arquivo já registrados no [`THIRD_PARTY.md`](../../THIRD_PARTY.md).

### Os recursos

Os 8.361 itens do `framework-res.apk` saem de `frameworks/base/core/res` da `r1` [M, um a um pelo nome]. A pasta declara só a Apache-2.0, com `NOTICE` próprio [F, `core/res/Android.bp`].

- **Imagens:** 6.243 PNG. O `aapt2` os recomprime, e por isso confiro o nome, e não os bytes.
- **Som:** um, o toque `fallbackring.ogg`. **Fontes de letra:** nenhuma.
- **Mapa de altitude** (`assets/geoid_map`): dados do modelo EGM2008, da National Geospatial-Intelligence Agency, do governo dos Estados Unidos [F, o README da pasta]. O AOSP os distribui sob a Apache-2.0.
- **Marcas:** há os desenhos com o nome Android da animação de abertura. A Apache-2.0 não dá direito de marca (seção 6). Distribuir o arquivo é uma coisa, e usar o logotipo para apresentar o nosso produto seria outra [I].

### O que saiu

Quatro peças tinham licença fora do G1. A regra dá três caminhos, e o mais barato servia: **saíram do jar**, em [`framework.py`](../../compilacao/ferramentas/framework.py).

| Peça | Licença | Quem a usava | Classes |
|---|---|---|---|
| Anotações `javax.annotation.concurrent`, em duas cópias | CC-BY-2.5 [F, cabeçalho] | Ninguém | 8 |
| O serviço de permissões do sistema, com uma cópia do Kotlin | BSL-1.0 no `kotlin.math` [F, [lista do Kotlin](https://github.com/JetBrains/kotlin/blob/v2.1.10/license/README.md)] | Só o `SystemServer` | 1.066 |
| `commons-math` | Minpack, uma BSD com cláusula de propaganda, num ajuste de curvas [F, `NOTICE`] | Só um gerador de ruído do `system_server` | 626 |
| Lista de domínios do Guava | O código é Apache-2.0. Os dados vêm da Public Suffix List, que é MPL-2.0 [I] | Só duas classes do Guava, que saíram junto e que ninguém usa | 5 |

**O custo:** 1.705 classes a menos e 3,4 MB a menos no jar [M]. O Runtime não roda o `system_server`. Uma classe a mais deixou de carregar, o `IntervalRandomNoiseGenerator` do `system_server`, que usa o `commons-math`. Ela entrou na lista das que não carregam, que tinha outras do mesmo tipo. As demais carregam como antes [M, `teste_framework_art.py`].

**O que o app sente:** nada fora do ruído [M]. Antes e depois, o `hello-kotlin` abre em 0,46 e 0,45 s e usa 69,9 MB nos dois. O Orca Mobile 0.0.78 abre em 0,85 s nos dois e usa 183,1 e 180,8 MB ([medida](../../evidencias/instalador/framework-antes-e-depois.txt)). A abertura depois de reiniciar o Mac não foi medida.

**Sugestão, fora desta meta:** o resto do `system_server`, umas 9 mil classes em `com.android.server`, também não roda aqui. Tirá-lo encolheria o download, e pede medir o que ainda é citado.

### O que o Robolectric diz

O POM declara Apache-2.0 e diz que distribuir binários compilados do fonte do Android é permitido. Ele não dá nada além das licenças de cada peça, que são as desta página [I]. Nossa obrigação é a mesma de quem compila: os textos, os avisos e dizer o que mudamos, o que o `AVISOS.txt` faz.

## O que nós compilamos

O programa pergunta ao ninja que fontes e cabeçalhos entram em **cada** binário, e confere a licença de cada um contra a que a peça declara [M]. O que ele achou fora da lista geral são as exceções que o G1 já aceita, e nada mais.

| Peça | Licença | Observação |
|---|---|---|
| ART | Apache-2.0, e **GPLv2 com Classpath Exception** só no `openjdkjvm/OpenjdkJvm.cc` | Fonte junto. Leva partes do `art-darwin`, Apache-2.0 |
| Biblioteca Java (`libcore`) | **GPLv2 com Classpath Exception** nos 2.001 arquivos do `ojluni`; Apache-2.0, W3C, MIT e domínio público no resto | Fonte junto |
| Skia, HarfBuzz, FreeType, libpng, libjpeg-turbo, libwebp, Wuffs | BSD, MIT, FTL, libpng, IJG, Apache-2.0 | As licenças por projeto do G1. FreeType e IJG pedem citação |
| BoringSSL, Conscrypt, Bouncy Castle, OkHttp, Apache XML | Apache-2.0 e MIT, com W3C num arquivo | |
| ICU e os dados do CLDR | Unicode-3.0 | [Ver abaixo](#os-dados) |
| zlib, LZ4, LZMA, Expat, SQLite, fdlibm, fmt, TinyXML-2, VIXL, dlmalloc | zlib, BSD, MIT, ISC e domínio público | |
| 69 crates Rust | MIT ou Apache-2.0 em quase todos; BSD, zlib e Unlicense nos outros | Oito, da família do `objc2`, não trazem o texto, que peguei do repositório deles |
| Biblioteca padrão do Rust | MIT ou Apache-2.0, com dados Unicode-3.0 | O aviso vem com o compilador |
| `kotlin-stdlib` 2.5.0, no `servicos.jar` | Apache-2.0, com **BSL-1.0** no `kotlin.math` e BSD no `kotlin.time` | Aceita só para ele em 2026-12-29 |

**A BSL-1.0 passava na verificação** porque o POM do Kotlin só declara a Apache-2.0. O que a contradiz é a lista de licenças do próprio projeto. Três funções, `asinh`, `acosh` e `atanh`, vêm da Boost.

### Os dados

- **ICU:** o arquivo de licença dele cobre os dados, e inclui os dicionários que separam palavras em chinês, japonês, laosiano e birmanês. O japonês vem do IPADIC, com termos próprios: usar, copiar e distribuir é livre, com o aviso [F]. Não é o texto da Unicode-3.0. O dono do projeto o aceitou em 2026-12-29, só para os dados do ICU (`NAIST-2003`).
- **Fuso horário:** a base da IANA é domínio público, e os arquivos do Android em volta dela, Apache-2.0.
- **Roboto:** Apache-2.0. É a única fonte de letra do pacote.
- **Certificados:** nenhum. São os do macOS.

## O CEF

- O dono do projeto já aceitou redistribuí-lo ([G1](../guardrails.md#g1-licenças)). O `CREDITS.html`, com 488 projetos, vai no pacote, e o `AVISOS.txt` aponta para ele, diz que a biblioteca pode ser trocada e modificada, e onde está o fonte.
- **O nosso pacote não leva o CEF tal como veio:** tiramos os idiomas e o Vulkan por software, e a notarização pediria assinar de novo. O código da biblioteca é o mesmo, byte a byte. O G1 diz "sem alteração". A LGPL e a MPL deixam distribuir até uma versão modificada [I]. O dono do projeto confirmou em 2026-12-29 que isto cabe em "sem alteração".

### O fonte

| | Tamanho | O que é |
|---|---|---|
| Chromium 158.0.8127.108, `-lite` | **991 MB** [M, pelo servidor oficial] | O fonte inteiro, sem os dados de teste |
| O mesmo, completo | 4.247 MB | |
| CEF no commit `8900448` | 2,6 MB em `tar.xz` [M] | O código e os patches do CEF |

**A variante menor tem o que a LGPL e a MPL pedem** [I, da lista do [programa que a gera](https://chromium.googlesource.com/chromium/tools/build/+/refs/heads/main/recipes/recipe_modules/chromium/resources/export_tarball.py)]: ela só tira dados de teste, ferramentas de teste do Blink e um JDK. Blink, FFmpeg, libusb, Symphonia e hunspell ficam, com os arquivos que os compilam. Li a versão atual do programa, e não a do dia em que o arquivo foi gerado. Depois abri o arquivo: as cinco estão nele [M].

**O do Chromium foi baixado em 2026-12-29**, com a autorização do dono do projeto, e confere com o SHA-256 publicado. Os 118 patches do CEF aplicam nele, e a versão é a da biblioteca do pacote ([o que foi conferido](../../evidencias/instalador/fontes.txt)) [M]. O CEF não foi compilado a partir dele. As saídas que foram comparadas, para o fonte na mesma página:

| Saída | Custo | Fica bem? |
|---|---|---|
| **A variante menor e o fonte do CEF** (recomendo) | 994 MB para baixar e enviar, uma vez por versão do CEF. Cabe no limite de 2 GiB por arquivo do GitHub | Sim |
| O completo | 4,2 GB, em três partes | Sim, e não acrescenta nada |
| Só um endereço para o servidor do Chromium | Zero | A LGPL deixa apontar para outro servidor, mas a obrigação continua nossa se ele tirar o arquivo [I] |
| Só as pastas sob LGPL e MPL | Dezenas de MB, e um trabalho novo por versão | Arriscado: a escolha das pastas seria nossa, e o Blink não compila sozinho |

## A biblioteca Java

A GPLv2, seção 3, aceita o fonte oferecido no mesmo lugar do binário. O `juntar_fontes.py` faz um arquivo com o repositório no commit do pacote (o nosso código, os patches e os scripts), o `libcore` sem os testes e o `openjdkjvm`. Ele confere que **todo** arquivo sob a GPLv2 que o build compilou está lá. São 7,5 MB, com 4.562 arquivos [M].

## O que não foi conferido

- Se o corpo de cada método do framework é o da `r1`.
- A origem de cada imagem e do som, além do que o AOSP declara para a pasta.
- As licenças dentro do CEF, além do que o `CREDITS.html` e o [levantamento anterior](webview-cef.md) dizem.
- O pacote de Windows e o de Linux, que não existem.
- Patentes, marcas em cada país e regras de exportação de criptografia. O pacote tem criptografia (BoringSSL, Conscrypt), e um advogado deve dizer se publicar o binário pede algum aviso.
