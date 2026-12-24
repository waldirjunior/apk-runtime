# Superfície Android do Orca Mobile (`android-v0.0.78`, commit `ed1dbb2`)

Data: 2026-12-17. Levantamento estático do APK e do código-fonte na tag. As tabelas estão no [levantamento completo](orca-mobile-superficie-android-completo.md), em inglês.

## Código nativo
- 31 libs arm64, 29,4 MB, todas alinhadas a 16 KB e sem segmento TLS.
- Libs de sistema exigidas: `libc`, `libm`, `libdl`, `liblog`, `libandroid` (11 libs dependem), `libjnigraphics` (6), `libz` (declarada, nenhum símbolo importado).
- Nenhuma dependência de EGL, GLES, Vulkan, mediandk, AAudio ou OpenSL.
- Símbolos importados: libc 259 e libm 56 (exatos, por versionamento); libandroid 16, liblog 4, libjnigraphics 3 (por prefixo de nome).
- Sem `epoll_*`, `eventfd`, `timerfd`, `inotify`, `signalfd`, `memfd_create`, `process_vm_*`, `android_dlopen_ext`.
- `syscall` é importado por 27 libs; os números de syscall usados não foram analisados.
- Nenhuma instrução `svc` real fora da libc.
- `libbarhopper_v3` (ML Kit) faz `dlopen` de `libneuralnetworks.so` e `libcutils.so`, só quando o leitor de QR é criado.

## WebView
- O módulo `orca-mobile-web-shell` exige `WebViewCompat.addWebMessageListener` (Chromium 83+) e `addDocumentStartJavaScript` (Chromium 101+).
- O conteúdo não está no APK: o desktop envia o bundle da página por RPC e o app o serve via `shouldInterceptRequest` em `https://<hash>.orca-mobile-web.invalid/`.
- Não usa `addJavascriptInterface`, `evaluateJavascript`, `WebViewAssetLoader` nem `CookieManager`.
- O terminal usa `react-native-webview` 14.0.1 (ponte `postMessage` sem retorno síncrono).
- WebGL é desativado explicitamente no Android: o xterm usa o renderer DOM (`TerminalWebView.tsx:32`).

## Pareamento e conexão
- Oferta em `orca://pair?code=<base64url JSON>`, por QR (`expo-camera`), colar ou deep link. Colar funciona sem câmera.
- Conexão por WebSocket direto (`ws://`/`wss://`) com criptografia própria (tweetnacl em JS, libsodium nativa opcional) ou relay HTTPS.
- Sem mDNS, WebRTC, biometria ou Tailscale. Credenciais em `expo-secure-store`.

## Inicialização
- `FirebaseInitProvider` e `MlKitInitProvider` rodam antes de `MainApplication.onCreate`.
- `onCreate`: init do SoLoader com mapeamento de SO mesclado, overrides de feature flags do React Native, flag edge-to-edge, listeners do Expo.
- React Native 0.88.1, Expo SDK 58, Hermes bytecode v99, New Architecture, targetSdk 36, minSdk 24. O APK de release inclui `expo-dev-client`.
- A tela inicial é React Native puro: não precisa de WebView, câmera nem áudio. O motor de áudio só é criado em `initialize()`. A checagem de Play Store é null-safe. libsodium tem fallback em JS; o codec gzip/brotli é JVM puro, sem fallback em JS.

## Não determinado
- As strings da página do terminal não aparecem no bundle Hermes do APK, embora o código na tag as importe.
- Overrides exatos de feature flags (dex ofuscado).
- APIs Android usadas por expo-camera, expo-notifications, expo-secure-store e react-native-libsodium (inferidas por referências no dex).

## Consequências para o runtime
- A superfície de shims nativos é pequena e não toca em gráficos: tudo que desenha passa pelo framework.
- O risco "WebGL no WebView" deixa de existir para o app âncora.
- O backend de WebView precisa interceptar requisições `https` e oferecer listener de mensagens e script em document-start. O WKWebView não permite handler para o esquema `https`.
- Pareamento por colar atende a primeira entrega sem câmera; o esquema `orca://` já pertence ao Orca desktop no mesmo Mac.
- Serviços fake que a primeira entrega exige além dos básicos: área de transferência, teclado/IME, conectividade, Keystore (para `expo-secure-store`), notificações (inerte).
