# WebView sobre o CEF: APIs que o provider atende e licenças do pacote

Data: 2026-12-22. Metas D4.1 e início da D4.2 do [Degrau 4](../roadmap/degrau-4-webview.md), sobre o [ADR 0005](../adr/0005-webview-sobre-cef.md).

Marcação: **[F]** fato lido no arquivo citado ou medido neste MacBook; **[I]** inferência.

Fontes lidas, todas fixadas:

| Fonte | Versão | Identificação |
|---|---|---|
| `react-native-webview` (npm) | 14.0.1 | `sha512-lBUuvFk459Mo+5vUNqwzGvn+I8rDJE6zvOulG2hWWudeEOJfWTsQwOfuYnRu+27djUIXrESFfC+EQE3PGu+FWA==` |
| `orca-mobile-web-shell` e o patch do Orca ao `react-native-webview` | `android-v0.0.78` | commit `ed1dbb251852c5893f9e76b671e03e058b742653` |
| `androidx.webkit` (Google Maven, `-sources.jar`) | 1.14.0, a que os dois usam | SHA-256 `714bc9cebdba29d5e336e026367c50ff235bd0090e1949efcbd81537a213176e` |
| `android.webkit` do framework | `android-16.0.0_r1` | `fontes/aosp/frameworks/base/core/java/android/webkit` |
| CEF, pacote mínimo, macOS arm64, canal estável | 158.0.7, Chromium 158.0.8127.108 | SHA-256 `45a375d112040bd5b1aa38df1dedb6152b5bc44fd5cf5ee5fca85a3050aa7647` |

## Parte 1. As APIs (D4.1)

### Como uma chamada chega ao provider

**Pela API do framework.** `android.webkit.WebView` não faz quase nada sozinha: cada método confere a thread e repassa ao `WebViewProvider` que a `WebViewFactoryProvider` do processo criou. O framework guarda essa fábrica em `WebViewFactory.sProviderInstance`; se o campo já está preenchido, `WebViewFactory.getProvider()` o devolve sem procurar o pacote do WebView nem carregar a biblioteca nativa dele [F, `WebViewFactory.java`]. É o ponto de registro do provider do Runtime: nenhuma classe do framework é trocada. `WebView.getCurrentWebViewPackage()` lê o campo vizinho, `sPackageInfo`, que o registro também preenche.

**Pelo AndroidX.** `WebViewCompat` e `WebViewFeature` não usam o `WebViewProvider`. O caminho é outro [F, `WebViewGlueCommunicator.java`]:

1. O AndroidX pede ao framework `WebView.getWebViewClassLoader()`, que é o `getWebViewClassLoader()` da fábrica do provider.
2. Nesse carregador procura, pelo nome, `org.chromium.support_lib_glue.SupportLibReflectionUtil` e chama o método estático `createWebViewProviderFactory()`, que devolve um `InvocationHandler`. Se a classe não existe, o AndroidX diz que nenhum recurso é suportado, sem erro.
3. O `InvocationHandler` atende a `WebViewProviderFactoryBoundaryInterface`: `getSupportedFeatures()` responde ao `WebViewFeature.isFeatureSupported`, e `createWebView(WebView)` dá o objeto por WebView, com `addWebMessageListener`, `removeWebMessageListener` e `addDocumentStartJavaScript`.
4. Só `InvocationHandler` e tipos do Android cruzam a fronteira. Cada lado tem a própria cópia das interfaces de `org.chromium.support_lib_boundary`, e a chamada é refeita pelo nome e pelos parâmetros do método no carregador do outro lado (`BoundaryInterfaceReflectionUtil.dupeMethod`).

Consequências para o desenho:

- O provider fica num jar próprio, com carregador próprio, como o APK do WebView no Android. Se as interfaces de fronteira ficassem no carregador dos serviços do Runtime, o app poderia enxergar as nossas no lugar das dele.
- As interfaces de fronteira não são precisas: o provider atende cada chamada pelo nome do método ([ADR 0024](../adr/0024-provider-de-android-webkit-no-runtime.md)). Este levantamento previa tirá-las do `androidx.webkit` na compilação.
- Os recursos anunciados são só os que o provider atende: `WEB_MESSAGE_LISTENER` e `DOCUMENT_START_SCRIPT:1`. O AndroidX lança `UnsupportedOperationException` para os outros, que é o comportamento de um WebView antigo.

### Tabela

Quem chama: **RN** é o `react-native-webview` 14.0.1, **Orca** é o `orca-mobile-web-shell`. "Sempre" quer dizer em todo WebView criado; "prop" ou "comando", só se o JavaScript do app pedir.

#### Criação, carga e navegação

| API | Quem chama | Meta |
|---|---|---|
| `WebView(Context)` e subclasse de `WebView` | RN, Orca: sempre | D4.3 |
| `loadDataWithBaseURL` | RN: `source.html`, o caminho do terminal do Orca Mobile | D4.3 |
| `loadUrl(String)` | RN: comando e `about:blank`; Orca: a página do host | D4.3 |
| `loadUrl(String, Map)`, `postUrl` | RN: `source.uri` com cabeçalhos ou com `POST` | D4.6 |
| `getUrl`, `getTitle`, `getProgress` | RN: em todo evento | D4.3 |
| `canGoBack`, `canGoForward` | RN: em todo evento | D4.6 |
| `goBack`, `goForward`, `reload` | RN: comando | D4.6 |
| `stopLoading` | RN: comando; Orca: a cada troca de página e no fim | D4.6 |
| `clearHistory` | RN: comando; Orca: ao fim de cada carga | D4.6 |
| `clearCache`, `clearFormData` | RN: comando e `incognito` | D4.6 |
| `onResume`, `onPause` | Orca: ao entrar e sair da janela | D4.6 |
| `destroy` | RN, Orca | D4.3 |
| `evaluateJavascript` | RN: ao ligar mensagens, a cada carga, `postMessage` e `injectJavaScript` | D4.5 |
| `addJavascriptInterface` | RN: só se `WEB_MESSAGE_LISTENER` faltar | Não atendida: erro com o nome |
| `removeJavascriptInterface` | Apps que tiram os objetos antigos do Android | D4.6: sem efeito, porque não há objeto a tirar |
| `loadUrl` e `loadDataWithBaseURL` com `file:///android_asset/` | RN: `source` de um arquivo do APK | D4.4: lido do APK do app; os outros `file:` falham com `onReceivedError` |
| `getCurrentWebViewPackage` (estática, também por `WebViewCompat`) | Orca: nome e versão na tela de erro | D4.6 |
| `setWebContentsDebuggingEnabled` (estática) | RN: só em build de depuração e por prop | D4.6: `false` aceito; `true` é erro com o nome, porque abre porta de escuta (G5) |

#### `WebViewClient`

| Retorno | Quem usa | Meta |
|---|---|---|
| `onPageStarted`, `onPageFinished` | RN, Orca | D4.3 |
| `shouldInterceptRequest(WebView, WebResourceRequest)`, com URL, método, cabeçalhos e `isForMainFrame` | Orca: toda requisição, nunca devolve nulo | D4.4 |
| `onReceivedHttpError` | RN, Orca | D4.4 |
| `onReceivedError`, nas duas formas (a antiga é chamada pela nova) | RN, Orca | D4.4 |
| `shouldOverrideUrlLoading(WebView, WebResourceRequest)`, com `hasGesture` | RN: espera a resposta do JavaScript por até 250 ms; Orca: cancela tudo | D4.6 |
| `doUpdateVisitedHistory` | RN: é o evento de início de carga dele | D4.6 |
| `onRenderProcessGone`, com `didCrash` | RN, Orca | D4.6 |
| `onReceivedHttpAuthRequest`, `onReceivedSslError` | RN: sobrescreve | Nunca chamados: nada vem da rede neste Degrau |

#### `WebChromeClient` e ouvintes

| API | Quem usa | Meta |
|---|---|---|
| `setWebViewClient`, `setWebChromeClient` (aceitam nulo) | RN, Orca | D4.3 |
| `onProgressChanged` | RN | D4.3 |
| `onConsoleMessage` | RN | D4.6 |
| `onCreateWindow` | RN abre outro WebView; Orca responde `false` | D4.6: sem `setSupportMultipleWindows(true)`, o destino abre no próprio WebView; com ele, o retorno é chamado e a janela não abre; aceitar e pedir o outro WebView é erro com o nome (fora do escopo do Degrau) |
| `getDefaultVideoPoster`, `onShowCustomView`, `onHideCustomView`, `onPermissionRequest`, `onGeolocationPermissionsShowPrompt`, `onShowFileChooser` | RN: sobrescreve | Nunca chamados: vídeo, permissões e arquivos estão fora do escopo; a página recebe a negação |
| `setDownloadListener` | RN, Orca: sempre | D4.6: guarda o ouvinte; o download é cancelado e o ouvinte é avisado |

#### `WebSettings`

| API | Quem chama | Meta |
|---|---|---|
| `getSettings`; `javaScriptEnabled` (ler e gravar) | RN, Orca: sempre | D4.3 |
| `domStorageEnabled`, `databaseEnabled` | RN liga o primeiro; Orca desliga os dois | D4.6 |
| `allowFileAccess`, `allowContentAccess`, `allowFileAccessFromFileURLs`, `allowUniversalAccessFromFileURLs` | RN, Orca: `false` | D4.6: `false` aceito; `true` é erro com o nome (guardrail do Degrau) |
| `mixedContentMode`, `cacheMode`, `blockNetworkLoads` | RN, Orca | D4.6: guardados; a rede é fechada em qualquer valor |
| `setSupportMultipleWindows`, `javaScriptCanOpenWindowsAutomatically` | RN, Orca | D4.6 |
| `mediaPlaybackRequiresUserGesture`, `setGeolocationEnabled` | RN: prop; Orca | D4.6: guardados, sem mídia nem localização |
| `builtInZoomControls`, `displayZoomControls`, `loadWithOverviewMode`, `useWideViewPort` | RN | D4.6: guardados; a página tem sempre a largura da View |
| `textZoom`, `minimumFontSize` | RN: `textZoom=100` no terminal | D4.6 |
| `userAgentString`, `getDefaultUserAgent` (estática) | RN: sempre; Orca lê a versão do `Chrome/` | D4.6 |
| `savePassword`, `saveFormData`, `setForceDark`, `getForceDark` | RN: prop | D4.6: guardados; sem efeito no Android 16 com `targetSdk` 33 ou maior |

#### `androidx.webkit`

| API | Quem chama | Meta |
|---|---|---|
| `WebViewFeature.isFeatureSupported` com `WEB_MESSAGE_LISTENER` e `DOCUMENT_START_SCRIPT` | RN o primeiro; Orca os dois, e sem eles a tela não abre | D4.5 |
| `isFeatureSupported` com `FORCE_DARK`, `FORCE_DARK_STRATEGY`, `PAYMENT_REQUEST` | RN: prop | D4.5: `FORCE_DARK` é respondido pelo framework; os outros dois, não suportados |
| `WebViewCompat.addWebMessageListener`, `removeWebMessageListener` | RN: `ReactNativeWebView`, regra `*`; Orca: `orcaBridge`, regra com a origem exata | D4.5 |
| `WebMessageListener.onPostMessage`, com `WebMessageCompat` (`getType`, `getData`), origem, `isMainFrame` e `JavaScriptReplyProxy` | RN, Orca | D4.5 |
| `JavaScriptReplyProxy.postMessage(String)` | Orca: toda mensagem do app para a página, até 640 KiB | D4.5 |
| `WebViewCompat.addDocumentStartJavaScript`, `ScriptHandler.remove` | Orca, com a regra `*`, inclusive em quadros de origem opaca (`srcdoc` com `sandbox`) | D4.5 |

#### Cookies

| API | Quem chama | Meta |
|---|---|---|
| `CookieManager.getInstance`, `getCookie`, `flush` | RN: ao fim de toda carga | D4.6 |
| `removeAllCookies`, `setAcceptThirdPartyCookies` | RN: `incognito` e prop | D4.6 |

Os cookies com prazo e o `localStorage` duram entre as aberturas do app, como no Android; `flush` grava os que ainda estão na memória.

#### Como View

| API | Quem chama | Meta |
|---|---|---|
| Medida, posição, desenho, visibilidade, `setBackgroundColor` (o Orca usa transparente), `setLayerType` | framework, RN, Orca | D4.7 |
| `onTouchEvent`, `onGenericMotionEvent`, `dispatchKeyEvent`, `onCreateInputConnection`, `requestFocus`, `onFocusChanged` | framework; RN e Orca sobrescrevem | D4.8 |
| `onSizeChanged` | framework; RN sobrescreve | D4.9 |
| `onScrollChanged`, `computeHorizontalScrollRange`, `computeVerticalScrollRange`, barras de rolagem, `overScrollMode` | RN: prop `onScroll` | D4.8 |
| `startActionMode` (menu de seleção de texto) | RN, Orca: sobrescrevem | Não atendida: seleção por toque longo não existe com mouse; copiar e colar vão pelo teclado |
| `WindowInsets` | Orca zera antes de a View os ver | D4.7 |

O `WebViewProvider`, o `ViewDelegate` e o `ScrollDelegate` têm mais métodos que esses. Todos os outros lançam `MetodoNaoAtendido` com o nome do método, pela mesma geração usada nos serviços falsos.

### O que pede cuidado

- **A resposta de `shouldOverrideUrlLoading` pode demorar 250 ms** (o RN espera o JavaScript). O CEF pergunta na thread dele, que aqui é a do AppKit; a pergunta tem de ser respondida de forma assíncrona, para a janela não parar.
- **O script de início de documento vale em todo quadro, antes de qualquer script da página.** O bloqueio de rede do Orca depende disso, e a tela dele recusa abrir sem o recurso.
- **A origem do ouvinte de mensagens é conferida no processo do app**, e não só no processo da página, que é o lado menos confiável.

## Parte 2. Licenças do pacote do CEF

### O que há no pacote

[F] `cef_binary_158.0.7+g8900448+chromium-158.0.8127.108_macosarm64_minimal.tar.bz2`: 134 MB para baixar, 358 MB aberto. O que roda é `Chromium Embedded Framework.framework`:

| Arquivo | Tamanho | O que é | Dá para deixar de fora |
|---|---|---|---|
| `Chromium Embedded Framework` | 234 MB | O CEF e o Chromium inteiros, numa biblioteca dinâmica só | Não |
| `Resources/*.pak`, `gpu_shader_cache.bin` | 28 MB | Recursos das páginas internas e cache de shaders | Em parte, a medir |
| `Resources/*.lproj` | 51 MB, 220 pastas de idioma | Textos do Chromium por idioma | Sim, menos o idioma usado |
| `Resources/icudtl.dat`, `v8_context_snapshot.arm64.bin` | 11 MB | Dados do ICU e início do V8 | Não |
| `Libraries/libvk_swiftshader.dylib`, `libvulkan.dylib` | 16 MB | WebGL sem GPU | A medir: WebGL está fora do escopo |
| `Libraries/libcef_sandbox.dylib` | 69 KB | A sandbox dos processos auxiliares | Não |

O código do CEF é BSD-3-Clause (`LICENSE.txt`). O do Chromium também, e ele traz centenas de projetos: o `CREDITS.html` do pacote lista 488. A lista vale para todas as plataformas, então parte dela não está neste binário.

### O que está fora do G1

O G1 aceita Apache-2.0, BSD, MIT, ISC, zlib, Unicode-3.0 e domínio público. Procurei no `CREDITS.html` as licenças que não estão nessa lista e, no binário, os textos e nomes que cada projeto deixa. Os símbolos internos não estão no binário, então "ausente" quer dizer que não achei sinal, não que provei a ausência.

| Projeto | Licença | Está neste binário? | Como está ligado |
|---|---|---|---|
| Blink (parte do WebKit, do KHTML) | LGPL-2.0 ou 2.1, ou posterior, em 980 de 11.108 arquivos de código (823 no `core`); BSD nos outros | Sim [F]: é o motor da página | Estático, dentro da biblioteca do CEF |
| FFmpeg | LGPL-2.1 ou posterior | Sim [F]: `media/filters/ffmpeg_demuxer.cc` e as tabelas de formatos `mov,mp4,m4a,...` e `matroska,webm` | Estático |
| libusb | LGPL-2.1 | Sim [F]: `LIBUSB_DEBUG`, `Failed to initialize libusb` | Estático |
| Symphonia (áudio, em Rust) | MPL-2.0 | Sim [F]: `symphonia_bundle_mp3`, `symphonia_audio_decoder.cc` | Estático |
| hunspell (corretor ortográfico) | MPL-1.1 (a escolhida pelo Chromium; o original é MPL, GPL ou LGPL) | Sim [F]: `spellcheck_hunspell_dictionary.cc` | Estático |
| Eigen (contas do TensorFlow Lite) | MPL-2.0 | Provável [I]: o TensorFlow Lite está no binário | Só cabeçalhos |
| Trechos do Blink que vieram da Mozilla | A maioria sob LGPL-2.1, MPL-1.1 ou GPL-2.0, à escolha de quem recebe; `open_type_caps_support_mpl.cc` só sob a MPL-2.0 | Sim [F]: 16 arquivos do `core` e do `platform` | Estático |
| Trechos do Darwin, do XNU e do Core Foundation | APSL-2.0 | Provável [I] | Estático ou só cabeçalhos |
| Padrões de hifenização | Várias, por idioma, com LGPL, GPL e MPL entre elas | Não achei os dados no pacote; o Chromium os baixa como componente [I] | Dados |
| EasyList | GPL-3.0 ou CC-BY-SA-3.0 | Não achei | Dados |
| liblouis, BRLTTY, Speech Dispatcher, GTK, ScreenAI | LGPL e outras | Não achei; são de Linux, ChromeOS ou baixados à parte | |

Nada que achei no binário está só sob GPL ou AGPL.

O FFmpeg não é a parte principal da questão. Mesmo sem ele, o Blink tem código LGPL e não há CEF sem o Blink. A pergunta para o dono do projeto é se o produto pode redistribuir uma biblioteca separada que contém partes LGPL e MPL.

### O que a distribuição exige

Leitura minha das licenças, não parecer jurídico. As obrigações da LGPL-2.1 (seção 6) e da MPL-2.0 (seção 3), para um produto que carrega a biblioteca oficial, sem alteração, como arquivo separado:

1. **Avisos.** Dizer no produto que ele usa o CEF e o Chromium, com os textos das licenças. O `LICENSE.txt` e o `CREDITS.html` do pacote cobrem isso; os dois vão junto e ficam acessíveis ao usuário.
2. **Fonte das partes LGPL e MPL.** Oferecer o fonte exato da versão embarcada. Tudo é público e fixado pelo commit do CEF e pela tag do Chromium. Apontar só para o servidor de terceiros é o ponto fraco; o seguro é guardar uma cópia nossa do fonte de cada versão distribuída.
3. **Trocar a biblioteca.** O usuário tem de poder usar o produto com uma versão modificada das partes LGPL. O CEF é um framework carregado em tempo de execução, então dá para trocar o arquivo. No macOS, a assinatura com hardened runtime impede carregar uma biblioteca assinada por outro; o usuário precisa poder reassinar o app dele, ou o app declarar `com.apple.security.cs.disable-library-validation`. Decidir isso é parte da distribuição.
4. **Termos do produto.** Não podem proibir modificar essas partes nem a engenharia reversa necessária para depurar a modificação.
5. **Nada disso alcança o nosso código.** O provider e a cola ficam fora da biblioteca e falam com ela pela API do CEF, que é BSD.

Uso no desenvolvimento, sem distribuir, não gera nenhuma dessas obrigações.

Patentes de codecs são outra questão. O binário oficial não traz os codecs proprietários por padrão (o CEF compila com a marca Chromium) [I]; áudio e vídeo estão fora do escopo do produto.

### Dá para tirar o FFmpeg?

**Do binário oficial, não.** Ele está ligado estaticamente na biblioteca única.

**Compilando o CEF do fonte, sim, em princípio.** O Chromium tem a opção `media_use_ffmpeg`, e as vizinhas `media_use_symphonia` e `media_use_libvpx` [F, `media/media_options.gni` na tag 158.0.8127.108]. Não testei se o CEF compila com ela desligada no macOS: o comentário da opção diz que quem a desliga precisa dar outros decodificadores. O custo medido na documentação do CEF é de 16 GB de memória, 32 recomendados, e de 120 a 200 GB de disco. O teto do projeto é de 40 GB (G3), e este Mac tem 79 GB livres. Ou seja, não cabe aqui, e uma máquina de build remota é gasto e exceção ao G2.

O próprio Chromium está trocando o FFmpeg pelo Symphonia: o arquivo da opção fala em "quando o FFmpeg for descontinuado". Isso tira uma parte LGPL e deixa uma MPL.

### Opções para a decisão

| Opção | O que resolve | Custo |
|---|---|---|
| **A. Redistribuir o CEF oficial, sem alteração, como biblioteca separada** (recomendada) | Tudo funciona como está; as obrigações são as cinco acima | Exceção no G1 para o CEF, por projeto, como na pilha gráfica; guardar o fonte de cada versão |
| B. Compilar o CEF sem FFmpeg, Symphonia, libusb e corretor ortográfico | Diminui a lista. O Blink continua LGPL, então as obrigações são as mesmas | Máquina de build com 200 GB, manutenção a cada versão do Chromium |
| C. Não redistribuir: o Instalador baixa o CEF da distribuição oficial na máquina do usuário | Quem distribui é o projeto CEF | O Runtime passa a depender da rede na instalação, e o servidor não promete guardar versões antigas; ainda pede avisos |
| D. WebView do sistema (WKWebView) | Nada é redistribuído | Já recusada no ADR 0005: não intercepta `https` |

A opção A é a mais comum: o Electron e os aplicativos feitos com o CEF distribuem o mesmo código nas mesmas condições [I].

**Decidido pelo dono do projeto em 2026-12-22: a opção A**, com a exceção valendo só para o CEF ([`guardrails.md`](../guardrails.md), G1).
