---
status: accepted
---

# O provider de android.webkit fica num jar próprio, registrado no lugar do pacote do WebView

`android.webkit` do framework fica como é. O Runtime põe o provider dele no campo em que o `WebViewFactory` guarda o do pacote do WebView do Android, e o provider repassa as chamadas ao motor das páginas ([ADR 0022](0022-motor-das-paginas-no-processo-do-app.md)). Aceito pelo dono do projeto em 2026-12-23.

## Como funciona

- **O registro** (`WebViewDoRuntime.kt`): ao preparar o processo do app, o Runtime preenche `WebViewFactory.sProviderInstance` e `sPackageInfo`. O objeto registrado abre o `webview.jar` e a biblioteca nativa só na primeira chamada: um app sem WebView não carrega nada disso.
- **O carregador próprio.** `webview.jar` tem um carregador filho do dos serviços, como o APK do WebView no Android. É nele que o AndroidX procura `org.chromium.support_lib_glue.SupportLibReflectionUtil`.
- **O AndroidX** fala com o provider por `InvocationHandler`, e as chamadas são refeitas pelo nome do método. O provider atende por nome e chama o app pelas interfaces do carregador do app. O Runtime não leva cópia das interfaces de fronteira. Anuncia só `WEB_MESSAGE_LISTENER` e `DOCUMENT_START_SCRIPT:1`; o resto o AndroidX já recusa ao app.
- **Fora da tabela, erro com o nome.** As classes base são geradas do framework (`nao_atendidos.py`, `services/interfaces-do-webview.txt`): todo método abstrato lança `MetodoNaoAtendido` com o nome da API, e o provider sobrescreve os que atende.
- **As threads.** Os eventos do motor chegam numa thread só, que os passa à de interface. As requisições vão a threads de fundo, sem limite de quantas e sem nenhuma viva quando não há trabalho: o app pode demorar em `shouldInterceptRequest` sem parar a interface. Com um limite, as respostas que não acabam paravam todos os WebViews do processo, até a navegação que as cancelaria, porque o motor só as cancela quando o documento seguinte entra.
- **Documento em memória** (`loadDataWithBaseURL`): o motor navega ao endereço da base, e o provider responde ele mesmo à requisição do documento. Sem base, o endereço é do Runtime, com uma política que torna a origem opaca, e o app vê `about:blank`. O endereço `data:` daria o mesmo, mas o Chromium o limita a 2 MB, e o terminal do Orca Mobile chega por aqui. O provider guarda os documentos das últimas 50 entradas, pelo endereço, para voltar a eles. Se duas entradas do histórico têm o mesmo endereço, uma dada pronta e outra não, as duas mostram a mais nova.
- **Arquivos do APK** (`file:///android_asset/`): o provider os lê do próprio app, mesmo com `allowFileAccess` desligado, como no Android. Qualquer outro `file:` falha com `ERR_ACCESS_DENIED`, inclusive `file:///android_res/`.
- **Janelas.** Sem `setSupportMultipleWindows`, o destino de `window.open` e de `target=_blank` abre no próprio WebView, depois de `shouldOverrideUrlLoading`. Sem um gesto, só com `javaScriptCanOpenWindowsAutomatically`.
- **O Comando do macOS.** As Views recebem Cmd+C, V, X e A como Ctrl, e a página, com a tecla Meta: um terminal copia e cola com o Comando, e o Ctrl+C dele continua indo ao programa. Cmd+Z e Cmd+Shift+Z desfazem e refazem num campo da página.
- **`POST` e cabeçalhos próprios**: o motor só busca o endereço; o provider mostra ao app o método e os cabeçalhos que ele pediu. Nada disso iria à rede.

## Considered Options

- **Trocar `WebViewFactory` ou `WebView` por classes nossas**: recusada. Contraria a regra de rodar o framework como ele é, e cada versão do Android pediria refazer a troca.
- **Um pacote de WebView falso, achado pelo `WebViewUpdateService`**: recusada. Pede um APK, um serviço e o carregamento por `RELRO` do Android para chegar ao mesmo campo.
- **Copiar as interfaces de fronteira do AndroidX**: recusada. Só servem para o compilador; os dois lados já se falam por nome.

## Consequences

- O que o app lê dentro de um retorno (`canGoBack`, `getProgress`, `getUrl`, `getTitle`) já é o daquele momento. O Chromium só atualiza parte disso quando a carga para de todo, e o motor lê o histórico e fecha o progresso antes de cada aviso.
- `javaScriptEnabled` e `domStorageEnabled` valem na primeira carga; mudar depois é erro com o nome. `minimumFontSize` e os cookies de terceiros são do processo, e não de cada WebView: o último valor pedido vale para todos.
- As páginas de todos os WebViews dividem um processo auxiliar. Se ele acaba, cada WebView recebe `onRenderProcessGone`, e o app que não trata um deles termina, como no Android.
- Até a primeira pintura com conteúdo de um documento, o Chromium descarta toques e cliques.
- Os dois campos do `WebViewFactory` são privados: subir a versão do framework é conferir que continuam lá. O teste do Degrau falha se não.
- Testes: unitários do provider em `services/src/test/kotlin/apkruntime/webview/`; o caminho inteiro, com uma linha por API, em `scripts/teste_webview.py`.
