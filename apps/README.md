# apps

Fontes dos apps de teste da Escada, uma subpasta por app. Os apps são compilados a partir daqui para `saida/`; nenhum binário (APK, DEX, JAR, classe compilada, biblioteca nativa) é versionado nesta pasta.

`hello-kotlin/` é o app dos Degraus B e 1: uma Activity com layout de texto, botão e campo de texto, compilada em APK por `scripts/compilar-hello-kotlin` com as ferramentas direto (aapt2, o Gradle com o plugin Kotlin, d8, zipalign e apksigner com uma chave de depuração gerada em `saida/`).

`hello-jni/` é o app do Degrau 2: uma Activity que carrega com o SoLoader duas bibliotecas em C++ (`nativo/`), compiladas com o NDK para arm64, e mostra o resultado de cada capacidade nativa. `scripts/compilar-hello-jni` compila as bibliotecas e monta o APK, com o que os scripts dos apps têm em comum em `scripts/lib/apk.sh`.

`rn-template/` é o app do Degrau 3: o template do React Native 0.88.1 com New Architecture e Hermes, numa tela com botão, campo de texto, lista, animação e colagem. As versões estão travadas em `package-lock.json` e nos lockfiles do Gradle; `scripts/compilar-rn-template` instala as dependências e compila numa cópia em `saida/`, com os binários nativos dos AARs oficiais do Maven, e `--travar` refaz as travas.

`hello-webview/` é o app do Degrau 4: um WebView em tela cheia com uma barra nativa por cima, e a página dele, em `assets/`, servida só pelo próprio app num endereço que não existe na rede. Usa `androidx.webkit`, e é compilado por `scripts/compilar-hello-webview`, com os mesmos passos (`scripts/lib/app.sh`).

`hello-rede/` é o app de rede do Degrau 6 (D6.1 e D6.2): uma Activity que fala por HTTPS e por WebSocket com o servidor de teste, pelo `HttpsURLConnection` e pelo OkHttp 4.9.2, a versão do Orca Mobile, mostra o resultado de cada prova e acompanha a conectividade. As portas do servidor vêm de um arquivo nos dados do app. `scripts/compilar-hello-rede` o compila com os mesmos passos, e também sem a permissão INTERNET.
