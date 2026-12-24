---
status: accepted
---

# WebView implementado sobre CEF atrás de um provider próprio

A API `android.webkit` é atendida por um provider próprio que delega ao CEF, compilado para o sistema hospedeiro, com a página entregue como textura compartilhada e composta por GPU na janela do app. Decidido em 2026-12-18.

## Considered Options

- **WebView do Chromium para Android carregado pelo loader ELF**, como no apksim: rejeitado. Puxa a superfície gráfica nativa do Android (EGL, GLES, buffers de hardware), o que obrigaria a trazer o ANGLE e a ampliar muito os shims.
- **WebView do sistema hospedeiro** (WKWebView, WebView2): rejeitado. Não permite interceptar requisições `https`, que o App âncora exige, e se comporta de forma diferente em cada sistema.

## Consequences

- A cola entre `android.webkit` e o CEF não existe publicada e precisa ser escrita, incluindo `shouldInterceptRequest`, `addWebMessageListener` e `addDocumentStartJavaScript`.
- O CEF usa processos auxiliares, então um app com WebView deixa de ser um único processo.
- O comportamento pode divergir do WebView do Android em pontos que só aparecem app a app.
