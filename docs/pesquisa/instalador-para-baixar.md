# O Instalador para baixar: o que foi conferido

**Data:** 2026-12-28 · Sustenta o [ADR 0049](../adr/0049-instalador-para-baixar-com-janela-e-origem-de-versoes.md), proposto, e a [proposta de Degrau](../roadmap/instalador-proposta.md)

Marcas: **[M]** medido ou executado aqui, **[F]** lido na fonte citada, **[I]** leitura minha, **[S]** suposição. O Mac está no macOS 26.7.5. A versão atual do macOS é a 27.3.1 ([lista de 2026-12-21](https://eclecticlight.co/2026/12/21/apple-has-just-released-security-updates-to-macos-27-3-1-26-7-5-15-8-5-and-14-8-10/)), e **nada foi testado nela**. As saídas estão em [`resultados.txt`](../../evidencias/instalador/resultados.txt).

## Os APKs que não servem

Sete APKs pequenos, feitos com as ferramentas do SDK, e o que o `apk-runtime instalar` de `b3485a1` responde [M]. Repetir: [`apks.sh`](../../evidencias/instalador/apks.sh).

| O arquivo | Hoje | Está certo? | Mensagem proposta |
|---|---|---|---|
| `base.apk` de um app dividido (`isSplitRequired`) | **Instala, com saída 0** | Não: o app nasce sem as bibliotecas e as imagens que estão nos outros pedaços | "Este APK é só uma parte do app. Ele foi publicado em pedaços, e o APK Runtime precisa do APK inteiro. Procure com quem publica o app um APK único, às vezes chamado de universal." |
| Um pedaço (`split="config.arm64_v8a"`) | **Instala, com saída 0**, sem nome nem versão | Não | "Este arquivo é um pedaço de um app (config.arm64_v8a), e não o app. …", com o mesmo fim |
| `.apks` ou `.xapk` | Recusa: `sem AndroidManifest.xml` | A recusa sim, o texto não | "Este arquivo junta vários APKs num só (.xapk). O APK Runtime ainda não instala esse formato. …" |
| Só com bibliotecas de outra arquitetura | Recusa: `as bibliotecas nativas do APK são para x86_64, e o Runtime só carrega as de arm64-v8a` | Sim | "Este APK foi feito para outro processador (x86_64). Neste computador, procure a versão arm64-v8a ou a universal." |
| Que cita o Google Play Services | Instala, sem aviso | Instalar sim, calar não | "Este app usa serviços do Google, que o APK Runtime não tem. Notificações, login com o Google, mapas e compras podem não funcionar." Com o botão **Instalar mesmo assim** |
| Que exige uma biblioteca do aparelho (`uses-library`, sem `required="false"`) | **Instala, com saída 0** | Não: o Android recusa a que ele não tem [F, `SharedLibrariesImpl`] | "Este app precisa de uma biblioteca do aparelho que o APK Runtime não tem: org.apache.http.legacy." |
| Feito só para o Android 17 (`minSdkVersion` 37) | **Instala, com saída 0** | Não: o Android recusa [F, `computeMinSdkVersion`] | "Este app pede o Android 17 ou mais novo. O APK Runtime é o Android 16." |
| Um arquivo que não é APK | Recusa: `não é um arquivo ZIP` | A recusa sim, o texto não | "Este arquivo não é um APK, ou o download não terminou." |

**Corrigido no mesmo dia, com o fonte do Android 16.** A primeira versão desta tabela dava a biblioteca de mapas do Google (`com.google.android.maps`) como exemplo da obrigatória. O Android 16 a deixa de lado, mesmo obrigatória (`ComGoogleAndroidMapsUpdater`), e o Instalador faz o mesmo. Um app que a use de verdade instala e falha ao chamar o mapa.

**Os quatro que instalavam passam a ser recusados pela DI.2**, também no comando, e as outras mensagens mudaram junto ([o depois](../../evidencias/instalador/resultados.txt)).

**O Play Services não dá para recusar pela citação.** O Orca Mobile pede a permissão de receber notificações do Google, declara o Firebase, e roda sem nenhum dos dois ([Degrau 5](../roadmap/degrau-5-orca-tela-inicial.md)). Nada no arquivo diz se o app depende deles ou só os aproveita: por isso é um aviso, pelos sinais do manifesto (`com.google.android.c2dm.permission.RECEIVE`, `com.google.android.gms.version`, componentes do Firebase).

**Instalar o conjunto de um app dividido** pede juntar os pedaços certos para a máquina (arquitetura, tela e idioma), conferir que todos têm a mesma chave e dizer ao framework onde está cada um. O framework do Android sabe trabalhar com eles (`splitSourceDirs`). Se os serviços do Runtime sabem entregar isso, não foi visto.

## Quem assinou

O certificado do APK oficial do Orca Mobile 0.0.78 diz `CN=Android, O=Google Inc.` [M, `apksigner`]. É a chave que a Play Store gere para o app [I]. Uma janela que dissesse "assinado por Google Inc." enganaria. O que identifica é o SHA-256 do certificado, e ele só serve para comparar com o anterior, ou com o que o autor publica.

## As versões no GitHub

Conferido em `stablyai/orca`, pela API pública e sem conta [M]:

- 23 versões Android entre as 100 mais recentes, no meio das do Orca de computador e dos símbolos do iOS. A lista inteira tem 11 páginas de 100.
- **O começo da tag já mudou uma vez:** a primeira das 23 é `mobile-android-v0.0.65`, e as outras 22, `android-v`. Se mudar de novo, a procura não acha nada novo. A janela mostra a data da última versão que conhece, para a pessoa poder estranhar.
- **As 23 estão com `prerelease: true`.** `releases/latest` devolve a de computador, `v1.4.325`.
- `git/matching-refs/tags/android-v` devolve só as tags com esse começo, numa chamada. São as 22, em ordem de texto.
- Cada arquivo traz o tamanho e o `digest` com o SHA-256. O da 0.0.78 e o da 0.0.82 batem com os do [`fontes.json`](../../fontes.json).
- De 9 a 28 de dezembro saíram 12 versões, com cerca de 135 MB cada.
- Sem conta, são [60 pedidos por hora](https://docs.github.com/en/rest/using-the-rest-api/rate-limits-for-the-rest-api) por endereço de rede [F]. Uma procura por dia por app gasta dois.

**O que pode dispensar colar o endereço.** O navegador grava num arquivo baixado de onde ele veio: no macOS, `kMDItemWhereFroms`, e no Windows, `Zone.Identifier`. A janela poderia sugerir a origem ao instalar. Não testei com o Safari nem com o Chrome [S].

## O macOS e um app baixado

### Sem conta da Apple

**O que a pessoa faz**, pelo [guia da Apple](https://support.apple.com/guide/mac-help/open-a-mac-app-from-an-unknown-developer-mh40616/mac), que hoje aponta para o macOS 27 [F]: tenta abrir, e o macOS recusa. Vai a Ajustes do Sistema, Privacidade e Segurança, desce até Segurança, clica em **Abrir Mesmo Assim**, digita a senha de login e confirma. O botão fica por cerca de uma hora depois da tentativa. Clicar com Control e escolher Abrir [deixou de servir no macOS 15](https://developer.apple.com/news/?id=saqachfa) [F].

**Uma fonte independente contradiz isso em parte.** Num [teste de agosto de 2026](https://eclecticlight.co/2026/08/11/how-can-you-run-code-that-hasnt-been-notarised/), no macOS 26.6.1, um app com assinatura ad hoc e quarentena só recebeu a oferta de ir para o Lixo [F]. O texto não diz se o autor procurou o botão nos Ajustes. **Só uma pessoa na frente do Mac responde isso**, porque a prova é um aviso na tela. Está pronta, e leva dez minutos: [`quarentena.sh sonda`](../../evidencias/instalador/quarentena.sh) e a meta DI.1.

O que deu para provar sem abrir nenhum aviso [M]:

| Pergunta | Resposta |
|---|---|
| A política do sistema aceita um app ad hoc? | Não, com ou sem a marca (`spctl`: `rejected`). Sem a marca ela não é consultada, e o app roda |
| A marca passa do ZIP para o que sai dele? | Sim, por `ditto`, `unzip` e `tar` |
| Passa para uma cópia? | Sim: `cp`, clone do APFS e a cópia do Rust, que o Instalador usa |
| **Passa para o Runtime instalado?** | **Sim.** Um pacote com a marca, instalado por `runtime instalar`, ficou com ela em 93 de 94 arquivos. O outro é o comando, de que tirei a marca antes, para rodá-lo |
| O que o `curl` baixa tem a marca? | Não |

O Lançador já sai sem a marca ([`lancador.rs`](../../crates/instalador/src/lancador.rs)). O Runtime não saía, e passou a sair no mesmo dia ([`quarentena.rs`](../../crates/instalador/src/quarentena.rs)). O que o macOS faz ao carregar uma biblioteca marcada, de fora do app autorizado, é recusar com "library load disallowed by system policy", segundo [relatos](https://developer.apple.com/forums/thread/683551) [F]. Aqui não provoquei, porque também abre um aviso. No teste, o `preparar-codigo` ficou sem permissão de execução, para nada marcado rodar.

### Com conta

[US$ 99 por ano](https://developer.apple.com/programs/enroll/), e a notarização não custa mais [F]. Se a conta vencer, o que já foi assinado [continua abrindo e instalando](https://developer.apple.com/help/account/certificates/create-developer-id-certificates/); só não sai versão nova [F].

O que falta no pacote para notarizar [M, no de `b3485a1`]:

- `apk-runtime`, `acompanhante`, `lancador`, `preferencias-do-mac` e `preparar-codigo` não têm hardened runtime. `dalvikvm`, `processo-do-app` e `auxiliar-do-cef` têm.
- As 35 bibliotecas têm assinatura ad hoc. Todas pedem a do projeto, com data de um servidor da Apple.
- **O framework do CEF** só tem a assinatura que o linker pôs, e `codesign --verify --strict` a recusa por faltar o registro dos recursos. Precisa ser reassinado, o que muda o arquivo.

**O CEF sob hardened runtime funciona hoje**, com `allow-jit` e `disable-library-validation`, e não pede memória executável sem assinatura. Com todas as peças do mesmo Team ID, a segunda permissão poderia sair. Ela fica, porque é ela que deixa a pessoa trocar a biblioteca do CEF, como a LGPL pede. A notarização a aceita, pelo que o [relatório do WebView](../../evidencias/degrau-4/relatorio-webview.md) anotou; nada nosso foi enviado à Apple.

### A identidade e as senhas

O Keychain entrega a chave do app a quem tem a identidade que a gravou. Sem Developer ID, a identidade é o resumo da assinatura do Lançador ([ADR 0027](../adr/0027-lancador-fino-por-app-com-o-processo-no-runtime.md)).

| Experimento [M] | Resultado |
|---|---|
| O mesmo programa assinado de novo, partindo de um molde com assinatura curta, longa ou nenhuma | A mesma identidade nos três |
| O programa do Lançador de quatro pacotes, de quatro commits, assinado do mesmo jeito | A mesma nos quatro |
| Assinar sem as ferramentas de desenvolvedor da Apple | Funciona: o `codesign` do macOS basta |

- **Passar a ter conta não muda a identidade de quem já instalou**, porque o Lançador é montado e assinado no Mac da pessoa, sem conta, nos dois casos [I, dos experimentos]. Com um molde assinado de verdade com Developer ID, não testei: não há certificado.
- **O que muda é o programa mudar.** Outra versão do compilador, ou uma linha nova nele, dá outra identidade. O app que já tem chaves mantém o Lançador antigo ([ADR 0047](../adr/0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md)). Quem o apagar e refizer perde as senhas.
- **Regravar as chaves para um Lançador novo é possível sem mudar o antigo** [I]: o antigo carrega a `libhost` do Runtime em vigor, e é ela que lê a chave. Falta desenho e teste.

## A interface

| | Resultado |
|---|---|
| `eframe` 0.35.0 (o `egui`) com `rfd` 0.18.0, para escolher arquivo [M] | 153 pacotes no macOS, 139 no Windows e 228 no Linux. Pedem o Rust 1.95 a partir da versão seguinte; o projeto usa o 1.92 |
| O Instalador de hoje, inteiro [M] | 50 pacotes. O `host`, com o AppKit, 11 |
| Licenças fora do G1 no `eframe` [M] | BSL-1.0, OFL-1.1 e Ubuntu-font-1.0, as duas últimas das fontes que ele embute |
| O programa vazio, com um botão, no macOS [M] | 6,7 MB, em release e sem símbolos |
| Slint 1.19.1 [F, crates.io] | GPL-3.0 ou duas licenças próprias: fora do G1 |
| `iced` 0.14.0 e `wry` 0.58.2 [F, crates.io] | MIT, e Apache-2.0 ou MIT. O `wry` mostra uma página no motor do sistema, que no Linux é o WebKitGTK, LGPL |
| GTK 4 pelo `gtk4` 0.11.5 [F] | A ligação é MIT, e o GTK, LGPL |

O G7 pesa mais que o tamanho: uma interface comum chama a janela do sistema por conta própria, fora do `host`.

## As licenças do que se publica

Leitura técnica, e não parecer jurídico. Um advogado não revisou.

### O framework

O `framework.jar` e o `framework-res.apk` saem do `android-all` do Robolectric. O primeiro é convertido para DEX, sem as classes que compilamos do fonte e sem o rastreamento da fila de mensagens.

**É fato:**

- O POM declara Apache-2.0 e diz que o fonte do Android, sob ela, "permite compilar binários do fonte e então distribuir essas versões". O arquivo está no Maven Central, para quem quiser baixar.
- O pacote de fontes que acompanha está vazio, e o jar traz peças de vários projetos. As marcadas com [I] no [ADR 0006](../adr/0006-origem-do-framework.md#licença-de-cada-peça) não foram conferidas no texto de cada arquivo.
- A parte GPL da biblioteca Java (`core-oj`) não está nele. Essa nós compilamos.

**É leitura minha:** a licença vem do código, e não de quem o compilou. A Apache-2.0 deixa redistribuir o binário com a licença, os avisos e a nota do que mudamos. O que o caminho do fonte acrescenta é a certeza de que o binário saiu mesmo daquele código.

| | Compilar do fonte, uma vez, num Linux | Converter no computador da pessoa | Redistribuir com os avisos |
|---|---|---|---|
| O que se publica | O nosso binário | Nada do framework | O que o Robolectric compilou, convertido por nós |
| O que falta saber | Se dá para compilar só o framework, sem a plataforma | Se o conversor roda no nosso ART | A licença de cada peça marcada com [I] |
| Custo para nós | [400 GB de disco e 64 GB de memória](https://source.android.com/docs/setup/start/requirements), umas 6 horas em 6 núcleos [F]. O G3 proíbe a árvore inteira no Mac: seria no PC do dono do projeto, e com exceção | Escrever a conversão e mantê-la nos três sistemas | Um inventário e o arquivo de avisos |
| Custo para a pessoa | Nenhum | Baixar mais 203 MB e esperar: a conversão levou 84 s com 6 núcleos ([medida](../../evidencias/preparacao/limite-de-nucleos.txt)) | Nenhum |
| Ganho | A mesma versão do ART (QPR2), e fim da dependência do Robolectric | Não redistribuímos | Pronto antes |
| Problema | O framework muda de versão, e todos os testes rodam de novo | O `d8` pede Java, e o Runtime não tem um. Um JDK comum é GPLv2, fora do G1. Sem rede, não instala | A prova de origem é a palavra do Robolectric |

**Recomendo** redistribuir com os avisos na primeira versão, depois do inventário, e compilar do fonte em seguida. A obrigação de aviso é a mesma nos dois. **O que não se desfaz:** uma versão publicada não se recolhe.

### O CEF

O dono do projeto já decidiu em 2026-12-22: redistribuir o pacote oficial, com o fonte guardado por nós. Os três caminhos, refeitos para a publicação:

| | Resultado |
|---|---|
| Compilar do fonte | De 120 a 200 GB de disco, a cada versão do Chromium, e as partes LGPL continuam lá ([estudo](webview-cef.md#dá-para-tirar-o-ffmpeg)) |
| Baixar da origem na instalação | 141 MB, sem conversão. O servidor oficial tem hoje 867 versões para o Mac com Apple Silicon, desde 2020 [M], e não promete guardá-las. O app dividido em dois downloads falha pela metade |
| **Redistribuir** | Os avisos, que já vão na pasta `cef/`, e o fonte |

**O fonte cabe numa página de versões do GitHub.** O do Chromium 158.0.8127.108 tem 4,2 GB inteiro e 991 MB na variante sem os dados de teste [M, pelo servidor oficial]. O [limite](https://docs.github.com/en/repositories/releasing-projects-on-github/about-releases) é de 2 GiB por arquivo, sem limite no total [F]. Vai a variante menor, com o fonte do CEF naquele commit, uma vez por versão do CEF. Se ela tem tudo o que as partes LGPL e MPL pedem, falta conferir.

### A biblioteca Java

A GPLv2, seção 3, dá três formas de entregar o fonte. Se o binário é oferecido para copiar de um lugar, **oferecer o fonte para copiar do mesmo lugar conta como entregá-lo** [F, [texto](../../patches/libcore/LICENSE)]. É a mais simples: um arquivo ao lado do binário em cada versão, com o `ojluni`, o `openjdkjvm`, os patches e os scripts que compilam. O `ojluni` ocupa 64 MB aberto [M]. A outra forma, uma promessa por escrito válida por três anos, cria uma obrigação que alguém tem de lembrar.

## O tamanho

O pacote de `b3485a1`, sem refazer nada [M]. Repetir: [`tamanho.sh`](../../evidencias/instalador/tamanho.sh).

| Parte | Aberta | tar.xz | ZIP |
|---|---|---|---|
| CEF | 293,7 MB | 97,2 MB | 135,6 MB |
| `framework.jar` | 98,2 MB | 25,9 MB | 36,3 MB |
| `framework-res.apk` | 36,9 MB | 17,6 MB | 19,7 MB |
| O resto: ART, bibliotecas, ICU, serviços e comando | 82,2 MB | 24,4 MB | 34,0 MB |
| **Soma** | **510,9 MB** | **165,2 MB** | **225,5 MB** |
| **DMG com LZMA** (`ULMO`) | | **175,1 MB** | |

- **Instalado,** o Runtime ocupa 511 MB. Com a versão anterior guardada, são cerca de 1 GB. O `.app` baixado soma outros 511 MB depois da primeira atualização; até lá, o APFS divide os arquivos entre os dois.
- **Cada app** soma o APK duas vezes, depois de uma atualização, e as bibliotecas. No Orca Mobile são 133 MB por APK e 29 MB de bibliotecas.
- **O CEF é mais da metade.** O segundo é o framework.
- Cada atualização do Runtime baixa tudo de novo. O CEF e o framework quase nunca mudam: separá-los em partes que só se baixam quando mudam deixaria a mais comum em 24 MB. Fica como melhoria.
- O pacote para Windows e Linux não existe. O do CEF, que é a maior parte, tem 181 MB comprimido no Windows e 340 MB no Linux, contra 141 MB no Mac [M].

## O que não foi conferido

- O que a pessoa vê ao abrir um app nosso com quarentena, em qualquer versão do macOS. Falta a DI.1.
- O macOS 27.
- Developer ID e notarização: não há conta.
- O Windows e o Linux. O que está escrito deles vem do [estudo](windows.md) e da [página da Microsoft sobre o SmartScreen](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation).
- O tempo para desenhar o ícone de um APK antes de instalar. Ele abre a VM.
