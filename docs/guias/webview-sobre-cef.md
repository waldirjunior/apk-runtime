# WebView sobre CEF

Este guia responde como o `android.webkit.WebView` de um app Android mostra uma página no macOS, sem o Android em volta. Ele cobre a escolha do motor, a ligação com o framework, os processos, o desenho na janela, a rede da página, a entrada e o custo.

Estado: em `main`, um app com `WebView` serve a própria página por interceptação, troca mensagens com ela, recebe teclado, clique e rolagem e acompanha o tamanho da janela; a página não alcança a rede.

## O problema

`WebView` é a classe do Android que mostra uma página web dentro de um app. Ela quase não faz nada sozinha. O framework (o código Java da API do Android) repassa cada método a um **provider**, um objeto que no aparelho vem do pacote do WebView, um APK do sistema com o Chromium dentro ([pesquisa](../pesquisa/webview-cef.md#como-uma-chamada-chega-ao-provider)).

O Runtime não tem esse pacote. Ele roda o app como um processo do macOS, sem máquina virtual, com o ART (a máquina que executa o DEX, o bytecode do Android) e o framework reais do AOSP (o código aberto do Android). As classes do framework vêm pré-compiladas, e o ART é compilado do fonte ([ADR 0006](../adr/0006-origem-do-framework.md)). Alguém precisa fazer o papel do provider.

Há uma exigência a mais. O App âncora, Orca Mobile, serve a página do terminal dele por **interceptação**: a página tem um endereço `https` que não existe na rede, e o app responde às requisições dela. Sem interceptação, o app não funciona ([Degrau 4](../roadmap/degrau-4-webview.md#contexto)).

## Por que CEF, e não o WebView do Android nem o do macOS

CEF (Chromium Embedded Framework) é o Chromium empacotado como biblioteca, para ser embutido em outro programa. Três caminhos foram comparados ([ADR 0005](../adr/0005-webview-sobre-cef.md)):

| Caminho | Por que entrou ou saiu |
|---|---|
| WebView do Chromium para Android, carregado como as bibliotecas do APK | Recusado. Ele puxa a pilha gráfica nativa do Android (EGL, GLES, buffers de hardware), o que ampliaria muito a tradução para o macOS |
| `WKWebView`, o navegador embutido do macOS | Recusado. Não permite interceptar requisições `https`, e se comporta de um jeito diferente em cada sistema |
| CEF, compilado para o sistema da máquina | Escolhido. Tem interceptação e entrega a página como textura na GPU |

O preço é claro. A cola entre `android.webkit` e o CEF não existia publicada e foi escrita no projeto. O app com `WebView` deixa de ser um processo só. O comportamento pode divergir do WebView do Android em pontos que só aparecem app a app.

## O provider entra sem trocar classe do framework

O framework guarda o provider num campo privado, `WebViewFactory.sProviderInstance`. Se o campo já está preenchido, o framework o devolve sem procurar pacote nenhum. O Runtime preenche esse campo, e o vizinho `sPackageInfo`, quando prepara o processo do app ([`WebViewDoRuntime.kt`](../../services/src/main/kotlin/apkruntime/servicos/WebViewDoRuntime.kt), [ADR 0024](../adr/0024-provider-de-android-webkit-no-runtime.md)).

O que é registrado ali é um objeto vazio. Ele só abre o `webview.jar` e a biblioteca nativa na primeira chamada, e um app sem `WebView` não carrega nada disso. O `webview.jar` tem um carregador de classes próprio, como o APK do WebView no Android.

Duas alternativas foram recusadas: trocar `WebView` ou `WebViewFactory` por classes do projeto, o que pediria refazer a troca a cada versão do Android, e simular o pacote do WebView inteiro, o que pede um APK, um serviço e um carregamento especial para chegar ao mesmo campo.

### O AndroidX chega por outro caminho

Muitos apps não chamam só o framework. A biblioteca `androidx.webkit` tem funções como `addWebMessageListener`, e ela não usa o provider do framework. Ela procura, pelo nome, uma classe no carregador do provider e conversa com ela por `InvocationHandler`, um objeto Java que recebe qualquer chamada de método.

Os dois lados refazem a chamada pelo nome do método. O Runtime não leva cópia das interfaces do AndroidX ([`PonteDoAndroidX.kt`](../../services/src/webview/kotlin/apkruntime/webview/PonteDoAndroidX.kt)). Ele anuncia só dois recursos, `WEB_MESSAGE_LISTENER` e `DOCUMENT_START_SCRIPT:1`. O AndroidX recusa os outros ao app, como faz num WebView antigo.

### O que não é atendido falha pelo nome

As classes base do provider são geradas do framework. Todo método que o provider não sobrescreve lança um erro com o nome da API. Nada devolve sucesso sem fazer. A lista do que é atendido saiu de ler o `react-native-webview` 14.0.1 e o módulo de página do App âncora, método por método ([tabela](../pesquisa/webview-cef.md#tabela)). `addJavascriptInterface` é recusada de propósito: o `react-native-webview` só a chama quando falta o ouvinte de mensagens, e ele existe.

## Um laço de mensagens só, na thread principal

No macOS, a janela e o teclado vivem na **thread principal**, que roda um laço esperando eventos (`[NSApp run]`). O CEF também exige essa thread. Dois laços não cabem nela.

A direção prevista era o modo de bomba externa (`external_message_pump`), em que o app chama o CEF quando ele pede. Ela falhou em dois pontos. O CEF não avisa de todo trabalho adiado, e o programa de exemplo dele compensa consultando 30 vezes por segundo. Cada chamada ainda pode girar até 10 ms sem nada para fazer. As duas coisas quebram a regra do projeto de não gastar CPU parado.

A solução foi inverter. No primeiro `WebView`, o Runtime para o laço dele e chama `CefRunMessageLoop` na mesma thread. Esse laço roda o mesmo `[NSApp run]`, com as fontes de evento do Chromium registradas nele ([`motor.cc`](../../glue/cef/motor.cc), [ADR 0022](../adr/0022-motor-das-paginas-no-processo-do-app.md)). A `NSApplication` do processo já nasce com a subclasse que o Chromium exige, porque não há como trocar depois.

Os eventos do CEF vão ao app por uma fila, que uma thread do app lê bloqueando. Nenhuma thread do CEF entra no ART.

## Três processos em vez de sete

Na configuração padrão, o CEF abriu sete processos, contando o do app. O Runtime ficou com três ([medição](../adr/0022-motor-das-paginas-no-processo-do-app.md#o-que-foi-medido)):

```mermaid
flowchart LR
    subgraph app["Processo do app"]
        art["ART e framework"]
        motor["Motor CEF"]
        gpu["GPU do Chromium"]
        rede["Rede do Chromium"]
    end
    motor --> pagina["Auxiliar da página (renderer)"]
    motor --> arm["Auxiliar de armazenamento (StorageService)"]
```

| Configuração | Processos | Memória, só o motor |
|---|---|---|
| Padrão do CEF | 7 | 219 MB |
| GPU no processo do app, sem processo de reserva | 4 | 148 MB |
| GPU e rede no processo do app (a escolhida) | 3 | cerca de 120 MB |

A GPU e a rede no processo do app copiam o que o WebView do Android faz. Todas as páginas dividem um processo auxiliar, limitado por `renderer-process-limit=1`. O serviço de armazenamento não tem opção para rodar no app.

As opções que desligam processos e serviços do Chromium não são uma interface estável. Uma delas pode sumir numa versão nova sem aviso. Por isso o teste confere os efeitos, e não os nomes: quantos processos há, se o Keychain foi tocado, quantas conexões saíram, que arquivos foram gravados e quanta CPU se gasta ([`teste_cef.py`](../../scripts/teste_cef.py)). A mesma lista desliga o que abriria um diálogo do macOS ou gravaria fora da pasta do app, como o item do Chromium no Keychain, as notificações e a atualização de componentes.

Fechar o app encerra os auxiliares, depois de o motor gravar o que as páginas guardaram ([abaixo](#fechar-sem-perder-o-que-a-página-guardou)). O ritmo também cai quando ninguém vê a página: com a janela coberta ou minimizada, ela desenha 4 vezes por segundo, sem deixar de ser visível para ela mesma ([`pagina.cc`](../../glue/cef/pagina.cc)).

## O alocador de memória do processo é trocado

Quando a biblioteca do CEF carrega, o Chromium troca o alocador de memória do processo inteiro. **Alocador** é quem atende `malloc` e `free`. No macOS ele é uma lista de **zonas**. O Chromium tira a zona do sistema da lista, põe a dele na frente e devolve a do sistema. Ele supõe que só há uma thread.

No Runtime, a VM já está rodando com muitas threads. Se uma delas chama `free` no intervalo, o sistema não acha a dona do endereço e o processo cai. A queda apareceu em 5 de 70 aberturas, sempre num `free` ou `malloc` de uma thread da VM. Nenhuma execução isolada mostrava o defeito ([descobertas](../roadmap/degrau-4-webview.md#descobertas)).

O Chrome tem uma saída para si mesmo, que o CEF não oferece a quem o usa. O Runtime a repete: antes de criar a segunda thread, ele põe na frente uma zona provisória, que só repassa à do sistema e tem o nome que o Chromium reconhece. Ao carregar, o Chromium troca essa zona, e a do sistema nunca sai da lista ([`zona_de_alocacao.rs`](../../crates/host/src/zona_de_alocacao.rs)). Vale para todo app com janela, porque nessa hora ainda não se sabe se ele usará `WebView`. O custo é uma chamada a mais por alocação.

Depois do primeiro `WebView`, a memória do processo, inclusive a do ART e a do Skia (a biblioteca de desenho do Android), vem do alocador do Chromium. Código nativo que inspecione zonas precisa saber disso.

## A página é uma Camada atrás da janela, com um recorte

O desenho do app e o desenho da página são separados. A página não passa pela hierarquia de Views. Ela é uma **Camada** própria dentro da Janela nativa, atrás da Camada da Janela do app onde o `WebView` está. O `WebView` abre um recorte transparente no lugar dela, como o `SurfaceView` faz no Android. A barra ou o menu que o app desenha por cima continua por cima ([ADR 0023](../adr/0023-camada-da-pagina-atras-da-janela-do-app.md)). O modelo das Camadas está em [janela e Quadros](janela-e-quadros.md).

O CEF desenha fora da tela e entrega cada Quadro numa **IOSurface**, uma imagem na memória que a GPU compartilha entre processos. A composição final é do Core Animation, na GPU.

Três caminhos falharam ou foram deixados:

| Tentativa | Por que não |
|---|---|
| Copiar a textura para o `Canvas` do app | O desenho do app é em CPU. Cada Quadro da página redesenharia a janela inteira |
| Pôr a textura do CEF direto na Camada, sem cópia | A textura só vale durante a chamada, e a escrita seguinte não espera o sistema soltá-la. A janela mostrava Quadros pela metade |
| Recortar a página em volta das Views do app | O Runtime teria de saber a forma de cada View que cobre a página |

O que funciona é copiar, na CPU, só a área que mudou para um buffer próprio da página ([`paginas.rs`](../../crates/host/src/hospedeiro/paginas.rs)). Uma página parada não entrega Quadro nenhum. A lista suspensa de um `<select>` é outra Camada da mesma página ([`pagina.cc`](../../glue/cef/pagina.cc)).

A página pode nascer antes da janela. O app cria o `WebView` no `onCreate`, e a janela só abre depois. A camada de hospedeiro exigia a janela, e o app caía em 6 de 100 aberturas. Hoje o lugar e o último Quadro ficam guardados até ela existir.

O recorte tem limites. Um `WebView` com fundo transparente mostra a cor da janela, e não as Views atrás dele. Rotação, escala animada e transparência do `WebView` inteiro não chegam à página.

## Interceptação de requisições

Toda requisição da página vira um evento para o app. O provider chama `shouldInterceptRequest` em threads de fundo e devolve ao motor o status, os cabeçalhos e o corpo em partes. O motor guarda no máximo 1 MiB ainda não lido, e a leitura da página segura o resto ([`requisicoes.cc`](../../glue/cef/requisicoes.cc), [`ProvedorDaPagina.kt`](../../services/src/webview/kotlin/apkruntime/webview/ProvedorDaPagina.kt)).

**O número de threads não tem limite, e isso é necessário.** Com um limite de 12, respostas que nunca terminavam paravam todos os `WebView` do processo. Nem a navegação que as cancelaria avançava, porque o motor só as cancela quando o documento seguinte entra, e ele precisava de uma thread ([relatório](../../evidencias/degrau-4/relatorio-webview.md#revisão-independente)).

O que o app não intercepta falha com `ERR_INTERNET_DISCONNECTED`. Há uma exceção: `file:///android_asset/` é lido do APK do app, como no Android. Outro `file:` falha com `ERR_ACCESS_DENIED`.

`loadDataWithBaseURL`, o documento dado pronto em memória, também passa por aqui. O motor navega ao endereço da base, e o provider responde a essa requisição. O endereço `data:` faria o mesmo, mas o Chromium o limita a 2 MB ([`DadosEmMemoria.kt`](../../services/src/webview/kotlin/apkruntime/webview/DadosEmMemoria.kt)).

### A página não alcança a rede

A rede do app e a rede da página são caminhos diferentes. O Chromium não passa pela libc de fachada do Runtime, onde as regras de rede do app valem. Por isso a página fica fechada em qualquer caso. A interceptação recusa o que o app não serve, e uma regra do resolvedor de nomes (`MAP * ~NOTFOUND`) barra o que não passa por ela, como WebSocket e WebRTC. O teste conta conexões e consultas de DNS do processo, e são zero. Veja [rede e certificados](rede-e-certificados.md).

## Mensagens e scripts de início

Um **script de início** roda em cada documento antes de qualquer script da página. O App âncora depende disso para o bloqueio de rede da página. As regras de mensagem e os scripts rodam no processo da página, quando o contexto JavaScript de cada documento é criado, inclusive em iframes ([`renderizador.cc`](../../glue/cef/renderizador.cc)). Uma carga espera o processo da página confirmar as regras em vigor. A origem de cada mensagem é conferida outra vez no processo do app, o lado mais confiável.

O que o app lê dentro de um retorno precisa estar certo na hora. O Chromium atualiza `canGoBack`, `getProgress` e o título depois do aviso de fim de carga, e o `react-native-webview` os lê nesse aviso. O motor os acerta antes de avisar.

## O tipo MIME não conhecia `svg` nem `wasm`

Este defeito não era do CEF. **Tipo MIME** é o nome do formato de um arquivo, como `image/svg+xml`. `MimeTypeMap` e `URLConnection.guessContentTypeFromName` não conheciam `svg`, `woff2`, `wasm` nem `apk`, em nenhum app. O libcore (a biblioteca Java do Android) traz um mapa mínimo, e no Android quem instala o completo é o código de arranque do processo (`RuntimeInit`). O Runtime não passa por ele. Faltavam os dois passos: o conversor do framework descartava os dados do mapa, e ninguém instalava o mapa. Hoje o processo do app faz a instalação ([`ProcessoDoApp.kt`](../../services/src/main/kotlin/apkruntime/servicos/ProcessoDoApp.kt)).

A lição vale além do `WebView`: o que o Android faz no arranque do processo precisa ser procurado e repetido. Há mais casos em [framework sem o sistema](framework-sem-o-sistema.md).

## Copiar e colar com o Comando

No macOS, copiar é Cmd+C. Num terminal, Ctrl+C interrompe o programa. As duas teclas precisam chegar diferentes à página. No primeiro teste, Cmd+V chegava como Ctrl+V.

As Views do Android recebem Cmd+C, V, X e A como Ctrl, para os campos nativos funcionarem. A página recebe a tecla com o modificador Meta, o do Comando ([`VistaDaPagina.kt`](../../services/src/webview/kotlin/apkruntime/webview/VistaDaPagina.kt)). No Chromium para macOS, os atalhos de edição vêm do menu do sistema, que o Runtime não usa. Por isso o motor trata A, C, V, X, Z e Y quando a página não usou a tecla ([`pagina.cc`](../../glue/cef/pagina.cc)).

O clique chega à página como toque. A rolagem da roda e do trackpad chega como rolagem. O ponteiro é o do macOS, e o ícone de ponteiro que a página pede não vale.

## O sandbox do Chromium dentro do perfil do app

O **sandbox** é a regra do macOS que limita o que um processo alcança. O Chromium põe os auxiliares no dele. O Runtime põe o app inteiro num perfil próprio, e o macOS não aplica um sandbox por cima de outro. Há dois casos:

- **App aberto de uma Instalação:** os auxiliares herdam o perfil do app, e o do Chromium fica desligado. A página alcança o mesmo que o app.
- **Fora do perfil:** o do Chromium é obrigatório. O auxiliar confere em que caso está e não roda sem nenhum ([`auxiliar.cc`](../../glue/cef/auxiliar.cc)).

Dentro do perfil, o Chromium só achou os auxiliares quando o identificador do pacote dele passou a ser o do **Lançador** (o app fino do macOS que representa o app Android). Quem abre o app prepara um pacote mínimo com esse identificador ([`lancamento.rs`](../../crates/host/src/lancamento.rs)). O resto do perfil está em [isolamento e segredos](isolamento-e-segredos.md).

Os dados da página ficam dentro da Instalação. Cookies com prazo e `localStorage` duram entre as aberturas. Os cookies são cifrados com uma chave fixa do Chromium, porque o Keychain está desligado para ele: quem lê a Instalação os lê.

## Fechar sem perder o que a página guardou

O Chromium não grava na hora. O `localStorage` vai ao disco cinco segundos depois da escrita, e os cookies em até trinta. No Android isso não aparece: o processo do app continua vivo depois de a tela fechar. O Runtime saía assim que a Activity terminava, e o que a página tinha acabado de gravar sumia.

Hoje a janela some na hora, e o processo desliga o motor antes de sair ([ADR 0046](../adr/0046-motor-das-paginas-desliga-depois-de-a-janela-sumir.md)). Ele grava os cookies, fecha as páginas, o que grava o `localStorage`, e termina. Vale para todo jeito de fechar, também `System.exit`. O prazo é de 3,3 s, e quem está nele no fim ainda guarda o `localStorage`: o Runtime encerra o processo da página, e o serviço de armazenamento, que é outro, grava na hora ([`fechamento.rs`](../../crates/host/src/hospedeiro/fechamento.rs), [`teste_fim_da_pagina.py`](../../scripts/teste_fim_da_pagina.py)).

O motor só desliga com o laço da thread principal livre. O AppKit, ao receber do macOS o evento de sair, roda outro laço por dentro à espera da resposta do app. Por isso o Runtime trata esse evento ele mesmo ([`macos.rs`](../../crates/host/src/hospedeiro/macos.rs)).

## Licença e redistribuição

O código do CEF é BSD, mas a biblioteca oficial traz partes sob LGPL e MPL ligadas nela, entre elas parte do Blink, o motor de página. O pacote do Runtime redistribui o binário oficial do CEF como biblioteca separada, sem alterar a biblioteca, e retira arquivos inteiros que não usa (os idiomas e o Vulkan por software). As obrigações e a exceção que o projeto abriu para isso estão em [licenças](licencas.md).

## Armadilhas

| Sintoma | Causa | Solução |
|---|---|---|
| Queda em 5 de 70 aberturas, num `free` de thread da VM | O Chromium troca o alocador supondo uma thread só | Zona provisória antes da segunda thread ([`zona_de_alocacao.rs`](../../crates/host/src/zona_de_alocacao.rs)) |
| App caía em 6 de 100 aberturas | A página nasce no `onCreate`, antes de a janela existir | A Camada da página existe sem janela ([`paginas.rs`](../../crates/host/src/hospedeiro/paginas.rs)) |
| Grade da página quebrava com zero colunas, 3 em 150 | O script roda antes de a página ter tamanho | A página de teste espera o tamanho ([descobertas](../roadmap/degrau-4-webview.md#descobertas)) |
| Quadros pela metade na janela | A textura do CEF só vale durante a chamada | Cópia da área alterada ([ADR 0023](../adr/0023-camada-da-pagina-atras-da-janela-do-app.md)) |
| Rolagem em dobro em tela Retina | O CEF conta em pontos, mas a posição da rolagem vem em pixels | Converter a posição, e testar nas escalas 1 e 2 ([descobertas](../roadmap/degrau-4-webview.md#descobertas)) |
| Todos os `WebView` param | Limite de threads para requisições, com respostas presas | Sem limite ([`ProvedorDaPagina.kt`](../../services/src/webview/kotlin/apkruntime/webview/ProvedorDaPagina.kt)) |
| `onPageFinished` de uma carga antiga, 1 vez em 34 | A página de erro sobe em outro processo e termina tarde | O motor descarta o aviso atrasado ([`pagina.cc`](../../glue/cef/pagina.cc)) |
| Queda ao desligar o motor, 35 em 40 com a página recém-carregada | Um quadro a caminho na GPU termina depois de o Chromium desfazer quem o receberia | Uma última página, vazia: o motor desliga quando o quadro dela chega ([`motor.cc`](../../glue/cef/motor.cc)) |
| O `localStorage` e os cookies recém-gravados sumiam ao fechar | O processo saía com o motor ligado, e o Chromium grava depois | O motor desliga antes de o processo sair ([`fechamento.rs`](../../crates/host/src/hospedeiro/fechamento.rs)) |
| Voltar não chamava o app | O cache de voltar e avançar do Chromium mantém a página viva | Cache desligado, como no WebView do Android ([`motor.cc`](../../glue/cef/motor.cc)) |
| Cmd+V chegava como Ctrl+V | O Comando era traduzido para Ctrl também na página | Meta para a página, Ctrl para as Views ([relatório](../../evidencias/degrau-4/relatorio-webview.md#revisão-independente)) |
| `svg` e `wasm` sem tipo | Mapa MIME completo não instalado | [`ProcessoDoApp.kt`](../../services/src/main/kotlin/apkruntime/servicos/ProcessoDoApp.kt) |
| App via a página sem nada para rolar | O leitor de JSON do CEF devolve 0 ao pedir fração de um valor inteiro | Conferir o tipo antes de ler ([`pagina.cc`](../../glue/cef/pagina.cc)) |

## Números medidos

Medidos no MacBook do projeto (10 núcleos, arm64), com a janela de teste de 360 x 640 em escala 1 e a página pequena do app de teste, em 2026-12-23, quando não dito outra coisa.

| O que | Valor | Onde foi medido |
|---|---|---|
| Pegada de memória parada, três processos somados | 171,9 MB | [Degrau 4](../medicoes/degrau-4.md) |
| Dela, processo do app, auxiliar da página e de armazenamento | 122,0, 30,8 e 19,1 MB | [Degrau 4](../medicoes/degrau-4.md) |
| Soma dos picos de cada processo | 284,7 MB | [Degrau 4](../medicoes/degrau-4.md) |
| CPU parada, com um campo focado | 0,36% de um núcleo | [Degrau 4](../medicoes/degrau-4.md) |
| Fim de todos os processos depois de fechar, em 2026-12-29 | 0,71 s | [Degrau 4](../medicoes/degrau-4.md#2026-12-29-o-que-a-página-guarda-ao-fechar) |
| Pacote do Runtime e, dele, a pasta do CEF | 480 MB e 280 MB | [Degrau 4](../medicoes/degrau-4.md) |
| Abrir, na conferência de 2026-12-24 | 1,8 a 3,3 s | [conferência](../roadmap/degrau-4-webview.md#a-conferência-de-2026-12-24) |
| Animação na página, à vista e coberta | 9 a 15% e 1,1% de um núcleo | [relatório](../../evidencias/degrau-4/relatorio-webview.md#revisão-independente) |

## Sem resposta ainda

- Tela Retina: a memória foi medida só em escala 1. Uma tela de escala 2 tem quatro vezes os pixels. Com um terminal aberto no Orca Mobile, a soma medida foi de 451 MB ([Degrau 6](../medicoes/degrau-6.md)).
- A cópia na CPU com a página inteira mudando o tempo todo não foi comparada com uma cópia na GPU.
- WebGL, vídeo, áudio, câmera, downloads, permissões de site e navegação na internet aberta estão fora do escopo ([Degrau 4](../roadmap/degrau-4-webview.md#fora-do-escopo)).
- Emoji pelo painel do macOS, inércia do trackpad e troca entre monitores não foram conferidos por uma pessoa.
- Duas entradas do histórico com o mesmo endereço, uma dada pronta e outra não, mostram as duas a mais nova. `file:///android_res/` falha, embora o Android o atenda.
- O `WebView` aberto por muito tempo dentro do perfil, com uma página grande, não foi testado.
- O usuário precisa poder trocar a biblioteca do CEF. Com uma assinatura de desenvolvedor, isso depende de manter a validação de bibliotecas desligada nos processos que a carregam ([relatório](../../evidencias/degrau-4/relatorio-webview.md#o-que-as-próximas-etapas-precisam-saber)).
- Até a primeira pintura com conteúdo de um documento, o Chromium descarta toques e cliques. Um teste que age no mesmo instante fala com a página antiga.
- Um app fechado à força, ou que chama o `exit` de uma biblioteca nativa, ainda perde o que a página gravou nos últimos segundos.

## Onde ler mais

- [Degrau 4](../roadmap/degrau-4-webview.md): metas, descobertas e conferência.
- [ADR 0022](../adr/0022-motor-das-paginas-no-processo-do-app.md): o motor, o laço, os processos e o alocador.
- [ADR 0023](../adr/0023-camada-da-pagina-atras-da-janela-do-app.md): a página atrás da janela.
- [ADR 0024](../adr/0024-provider-de-android-webkit-no-runtime.md): o provider.
- [ADR 0046](../adr/0046-motor-das-paginas-desliga-depois-de-a-janela-sumir.md): o fechamento.
- [APIs e licenças](../pesquisa/webview-cef.md): a tabela do que é atendido.
- [`glue/cef`](../../glue/cef/motor.cc) e [o provider](../../services/src/webview/kotlin/apkruntime/webview/Fabrica.kt): o código.
- [`apps/hello-webview`](../../apps/hello-webview/src/main/kotlin/apkruntime/hellowebview/MainActivity.kt): o app de teste.
