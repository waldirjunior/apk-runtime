# Degrau 5: Orca Mobile na tela inicial

**Estado:** Em andamento (iniciado em 2026-12-23) · **Prazo:** 3 semanas · **Critério de parada:** 6 semanas · **Ordem:** depois do Degrau 3

## Objetivo

O APK oficial do Orca Mobile `android-v0.0.78`, sem modificação, abre no macOS e chega à tela inicial, navegável.

## Depende de

[Degrau 3](degrau-3-react-native.md) concluído, portão P4 decidido a favor de seguir, e os Degraus de otimização que o portão tiver exigido.

## App do Degrau

O Orca Mobile (`dev.orca.app`), baixado do release oficial e conferido por SHA-256. Expo SDK 58, React Native 0.88.1 New Architecture, Hermes.

## Contexto

Do [levantamento do APK](../pesquisa/orca-mobile-superficie-android.md):

- `FirebaseInitProvider` e `MlKitInitProvider` rodam antes de `MainApplication.onCreate`.
- A tela inicial é React Native puro: não usa WebView, câmera nem áudio.
- A checagem de Play Store tolera ausência. O libsodium tem alternativa em JavaScript; a compressão gzip e brotli é Java puro, sem alternativa.
- As credenciais ficam no `expo-secure-store`, que usa o cofre de chaves do Android.
- O APK de release inclui o `expo-dev-client`.
- Não foi determinado quais APIs Android os módulos `expo-secure-store`, `expo-notifications` e `react-native-libsodium` chamam; a lista vem da execução.

## Metas

| Meta | Resultado | Verificação |
|---|---|---|
| D5.1 | O APK é instalado e os provedores de inicialização do Firebase e do ML Kit terminam sem derrubar o app | Marcador de `MainApplication.onCreate` iniciado |
| D5.2 | `MainApplication.onCreate` termina: SoLoader, flags do React Native, módulos Expo | Marcador de `onCreate` concluído |
| D5.3 | As 31 bibliotecas arm64 carregam quando pedidas; as de câmera e de leitura de código só carregam se o app pedir | Lista das bibliotecas carregadas no log, sem erro de símbolo |
| D5.4 | Registro das chamadas a serviços e APIs que o Runtime não atende, durante a abertura | Tabela neste arquivo; cada linha tem destino: implementar, responder como ausente, ou fora da Primeira entrega |
| D5.5 | Cofre de chaves do Android atendido sobre o Keychain do macOS, isolado por Instalação | Um valor gravado pelo `expo-secure-store` sobrevive a fechar e abrir o app e não é visível a outra Instalação |
| D5.6 | Armazenamento local do app funcionando na pasta de dados da Instalação | Uma preferência alterada na tela sobrevive a fechar e abrir |
| D5.7 | Notificações, Play Store e serviços do Google respondem como ausentes, sem erro em tela | Nenhum diálogo de erro; os marcadores de degradação aparecem no log |
| D5.8 | A tela inicial é desenhada, com fontes, ícones e espaçamentos corretos | Captura de tela igual à referência |
| D5.9 | Navegação entre as telas que não dependem de pareamento | Clique sintético leva a cada tela e volta; marcadores de navegação |
| D5.10 | Medições com o app real | `docs/medicoes/degrau-5.md` com os cinco campos |

D5.4 acompanha D5.1 a D5.3 e orienta as demais.

## Estado das metas

| Meta | Estado | Evidência |
|---|---|---|
| D5.1 | Pronta | Marcador `FirebaseApp initialization successful`, antes do SoLoader; `tests/degrau-5-orca-tela-inicial/integracao_do_app.py` |
| D5.2 | Pronta | Marcador `Running "main"`, emitido pelo JavaScript depois do Application e dos módulos Expo; mesmo teste |
| D5.3 | Pronta | O loader escreve no log cada biblioteca que carrega. O teste confere as da tela inicial, que as três da câmera não carregam e que não há erro de símbolo. As 31 carregam, uma a uma, em `scripts/teste_bibliotecas_do_orca.py` (frente Loader) |
| D5.4 | Pronta | [Tabela abaixo](#d54-o-que-o-app-pediu), sem linha sem destino; `scripts/teste_servicos_do_app.py` |
| D5.5 | Pronta | O serviço `keystore2` atende o `AndroidKeyStore` do framework, com a chave mestra de cada Instalação no Keychain ([ADR 0030](../adr/0030-cofre-de-chaves-com-chave-mestra-no-keychain.md)). `scripts/teste_cofre.py` confere, com o app aberto pelo Lançador e sob o sandbox, que o valor sobrevive a fechar, abrir e atualizar, que outra Instalação não o lê nem com os arquivos da primeira, que outro Lançador não recebe a chave, e que a remoção a apaga. O módulo de verdade está no teste do pareamento (`tests/degrau-6-primeira-entrega/pareamento.sh`): o Orca Mobile aberto pelo Lançador guarda a credencial, continua pareado depois de fechar e abrir, e ela não aparece em claro na Instalação |
| D5.6 | Pronta | O tema escuro escolhido em Settings continua depois de fechar e abrir; mesmo teste e `TestesDoSqlite` |
| D5.7 | Pronta | Nenhum erro em tela em nenhuma das telas, e as ausências no log; mesmo teste |
| D5.8 | Pronta | A janela igual a `tests/degrau-5-orca-tela-inicial/referencias/`, que tem uma pasta por versão do app, e as medidas iguais às do fonte do app. Não houve um Android de verdade para comparar, e o dono do projeto aceitou o visual assim em 2026-12-24 ([detalhe](#d58-a-referência-visual)) |
| D5.9 | Pronta | Cinco abas, oito páginas de Settings, a amostra do terminal no WebView, Scan code e Paste code, ida e volta por clique sintético; mesmo teste |
| D5.10 | Medida, menos a abertura a frio | [`docs/medicoes/degrau-5.md`](../medicoes/degrau-5.md), refeita com o JIT em 2026-12-28. Batem a meta a memória (181 MB), a CPU parado (8,7 milhões de instruções por segundo, para até 25 milhões), a rolagem (60,0 quadros por segundo) e nenhum processo residual. As trocas de página ficam em 59,3 quadros por segundo. A abertura a frio pede reiniciar o Mac |

## Descobertas

- **O app abre sem nenhuma mudança nele** e sem código específico para ele no Runtime.
- **O `expo-dev-client` não aparece.** O APK de release o inclui, e a tela que abre é a do app.
- **A tela inicial não precisa de rede, mas o app a procura.** Na abertura ele consulta `api.github.com` atrás de versão nova, sem perguntar antes se há rede. O Runtime agora não deixa sair nada ([ADR 0039](../adr/0039-processo-sem-rede-na-libc-de-fachada.md), e depois o [ADR 0042](../adr/0042-rede-do-app-pela-libc-de-fachada-e-pelo-estado-do-mac.md), que o substitui). Antes disso, nas execuções de 2026-12-23 até as 10:40, esse pedido pode ter saído. Pelo fonte do app, é uma leitura pública das versões, sem credencial nem dado do usuário. Com a rede do Degrau 6, o aviso de versão nova pode aparecer na tela inicial: o teste que compara a imagem precisa continuar sem rede.
- **O terminal do app roda no WebView do Runtime.** A amostra de Settings é a mesma página do terminal, e aparece com as cores e a fonte certas.
- **O Firebase inicializa sem o Play Services**, com a configuração que vem no APK.

### D5.4, o que o app pediu

Na ordem em que apareceu. "Implementado" quer dizer que o Runtime faz o que o Android faz; "ausente", que responde como um aparelho sem aquilo.

| O que faltava | Quem chama | O que se fez | Destino |
|---|---|---|---|
| Os meta-data da aplicação em `getApplicationInfo` | `expo-task-manager`; sem eles o app encerrava | Vêm com `GET_META_DATA` | Implementado |
| Os provedores de conteúdo do manifesto no `bindApplication`, e `publishContentProviders` | Firebase, ML Kit, `androidx.startup` e seis provedores de arquivos | O gerente de atividades os entrega antes de `Application.onCreate`, na ordem do `initOrder` | Implementado |
| `resolveContentProvider` | Os provedores de arquivos, ao iniciar | Os do app, pela autoridade | Implementado |
| A decisão sobre permissão pedida no manifesto (`checkPermission`, `GET_PERMISSIONS`) | Firebase, `expo-notifications` | [ADR 0038](../adr/0038-permissoes-decididas-pelo-manifesto-sem-perguntar.md) | Implementado |
| `IUserManager.isUserUnlocked` | Firebase | O usuário único está sempre desbloqueado | Implementado |
| `registerReceiver`, `unregisterReceiver` e `sendBroadcast` | Firebase, `androidx`, `expo-notifications` | As transmissões do app chegam aos receptores dele. As ordenadas falham com o nome | Implementado |
| Serviço `connectivity` | Firebase, `expo-network` | Um aparelho sem rede: nenhuma ativa, e quem acompanha é registrado e não recebe aviso | Implementado na D6.1 e na D6.2; ausente nos testes que não pedem rede |
| DNS e sockets | A busca de versão nova do app, em `api.github.com`, pelo OkHttp | Nome de fora: `UnknownHostException`; endereço de fora: rede inalcançável; loopback funciona. `TestesSemRede` | Implementado na D6.1; ausente nos testes que não pedem rede |
| Biblioteca `framework-connectivity-jni` | `ConnectivityManager` | O processo não está ligado a rede nenhuma | Implementado; ligar à rede de agora, na D6.2 |
| Serviço `notification` | `expo-notifications`, Firebase Messaging | Desligadas para o app; os canais ficam guardados enquanto ele vive. Publicar falha com o nome | Ausente; push fora da Primeira entrega |
| Serviço `power`, `acquireWakeLock` | Firebase Messaging | A trava de processador só é guardada: o Runtime não suspende o app | Implementado; a que segura a tela acesa falha com o nome |
| `queryIntentReceivers` e `queryIntentContentProviders` | `expo-notifications`, `androidx.emoji2` | Os do app; a fonte de emoji do Google não existe | Implementado |
| `getInstallerPackageName` e `getInstallSourceInfo` | Firebase e a checagem de Play Store do app | Nenhuma loja instalou o app | Implementado |
| Provedor `AndroidKeyStore` | `expo-secure-store`; sem ele o app encerrava antes da primeira tela | O provedor do framework, instalado onde o zygote o instala | Implementado |
| Serviço `keystore2` | O provedor `AndroidKeyStore` | [ADR 0030](../adr/0030-cofre-de-chaves-com-chave-mestra-no-keychain.md): chaves AES em GCM. Só com o app aberto pelo Lançador; sem ele, usar uma chave lança `IllegalStateException` com o motivo | Implementado |
| `android.database.sqlite` | AsyncStorage, onde o app guarda as preferências | [ADR 0037](../adr/0037-sqlite-do-aosp-no-libandroid-runtime.md) | Implementado |
| `stat` e `statvfs` de `/data` e das pastas acima das raízes | SQLite e `StatFs` | Existem para quem passa por elas; ler e escrever continua recusado | Implementado |
| Pedido de permissão em tempo de execução (`startActivity` do controlador de permissões) | Scan code, que pede a câmera; sem ele o app encerrava | A resposta volta na hora, negada; o app mostra "Camera is off" | Ausente; câmera fora da Primeira entrega |
| `resolveIntent` e `startActivity` de um endereço da web | Os links de About, Privacy policy e Support | O navegador do Mac, como outro app instalado. Abre só http e https de servidor público, sem credencial, com o app em primeiro plano e a partir de um clique ou de uma tecla nele ([ADR 0031](../adr/0031-endereco-da-web-aberto-fora-do-sandbox.md)) | Outros esquemas, como `mailto:`, ninguém atende |
| `Configuration.uiMode` e `IUiModeManager.getNightMode` | O tema do app, em Appearance → System | A aparência do macOS, na abertura e quando muda ([ADR 0040](../adr/0040-modo-noturno-pela-aparencia-do-hospedeiro.md)); a página de um WebView segue o tema do app. `scripts/teste_aparencia.py` e o roteiro de integração | Implementado |
| Fuso horário | Todo app | O do Mac, na abertura e quando muda ([ADR 0041](../adr/0041-fuso-idioma-e-hora-pelo-hospedeiro.md)); o Java e as bibliotecas do app usam o mesmo | Implementado |
| Idioma e formato de 24 horas | Todo app | Os do Mac, na abertura e quando mudam ([ADR 0041](../adr/0041-fuso-idioma-e-hora-pelo-hospedeiro.md)), com a região, o primeiro dia da semana e o separador decimal | Implementado |
| WebView | A página Terminal → Font and size, que mostra uma amostra do terminal | O motor do Degrau 4: a página abre, desenha e diz ao app quantas colunas cabem. Sem ele, o app encerrava | Implementado (Degrau 4); precisa da janela do macOS |
| `BLASTBufferQueue.nativeApplyPendingTransactions` | O framework, quando um quadro não produz imagem | As transações guardadas para ele são aplicadas | Implementado |
| Pacotes `com.google.android.gms`, `com.google.android.tts` e `com.android.vending` | Firebase, `expo-speech-recognition` e a checagem de Play Store | `NameNotFoundException` | Ausente, de vez |

Pedidos, ausentes e aceitos por quem chama, sem efeito em tela: `accessibility`, `appops`, `autofill`, `content_capture`, `graphicsstats`, `legacy_permission`, `netstats`, `network_management`, `platform_compat`, `sensitive_content_protection_service`, `thermalservice` e `voiceinteraction`. Destino: fora da Primeira entrega.

O loader e os shims não precisaram de nenhuma correção.

### O que o `expo-secure-store` pede ao cofre

Lido do bytecode do APK. O provedor é o do framework (`android.security.keystore2.AndroidKeyStoreProvider`), sem mudança; o serviço por baixo dele é a D5.5.

| Momento | Chamada |
|---|---|
| Criação do módulo | `KeyStore.getInstance("AndroidKeyStore")` e `load(null)` |
| Primeira gravação | `KeyGenerator` AES pelo provedor do cofre: 256 bits, GCM, `NoPadding`, finalidade `ENCRYPT` e `DECRYPT`, `setUserAuthenticationRequired` conforme a opção; o apelido é `AES/GCM/NoPadding:<serviço>:keystoreUnauthenticated` ou `keystoreAuthenticated` |
| Gravação | `getEntry` do apelido, que tem de ser `SecretKeyEntry`; `Cipher` `AES/GCM/NoPadding` com o IV gerado pelo cofre, e um `doFinal` só |
| Leitura | O mesmo, com `GCMParameterSpec` de etiqueta de 96 bits ou mais |

O texto cifrado, o IV e o tamanho da etiqueta ficam nas `SharedPreferences` `SecureStore`. O formato RSA antigo só serve para ler dado de versão anterior.

**Com o serviço ausente, como era antes da D5.5, o app não mostra erro na tela inicial**: a leitura falha, o app segue como sem computador pareado, e o arquivo `SecureStore` fica vazio. Pelo fonte do app na tag, a gravação repassa a falha a quem chamou: parear sem a D5.5 deve falhar com erro, o que não foi testado.

### D5.8, a referência visual

- **Aceita pelo dono do projeto em 2026-12-24.** Ele não usa o app no celular, e aceitou o visual como está. A comparação com um Android de verdade não foi feita.
- **O apksim instalado não abre este APK.** Rodado sem janela, sem rede e com fim marcado em 2026-12-23 (versão 1.1.17205650), ele encerra no SoLoader, com `libdl.so` não encontrada, como na [sonda](../pesquisa/sonda-apksim-orca-mobile.md) de 2026-12-17.
- **As imagens públicas do app são de outras telas**, no iOS e de versões anteriores.
- **A comparação foi com o fonte do app na tag.** Na tela inicial, em pixels de uma tela de 320 dpi: título de 46 (linha de 23 pt), texto de duas linhas de 84 (21 pt cada), botão a 32 da borda (16 pt), 16 entre os botões (8 pt) e a cor de cada elemento.
- **A borda da barra de abas ocupa duas linhas no claro e uma no escuro.** O React Native traça a borda de 1 pixel centrada na aresta: `#e5e5e5` com meia cobertura sobre o cinza e sobre o branco dá os 237 e 242 da imagem.
- **Na aba Bots só aparece o ícone.** Os textos têm altura zero. O componente vazio tem `flex: 1` dentro de um contêiner sem altura e fora de uma lista rolável, e o cálculo é do Yoga que vem no APK; em Usage e Automations, o mesmo componente está numa lista e aparece certo. Parece defeito do app nesta versão. Não foi conferido num aparelho.

### Idioma, hora e fuso

Medido em 2026-12-23, com o Mac em português do Brasil, 24 horas e fuso de São Paulo: o app via `en_US`, 12 horas e GMT, três horas à frente do relógio do Mac. Os três passaram a vir do Mac, na abertura e com o app aberto ([ADR 0041](../adr/0041-fuso-idioma-e-hora-pelo-hospedeiro.md)).

O JavaScript foi conferido no Hermes do `rn-template`, com um bundle que imprime o que vê. Em `pt-BR` e São Paulo, o `Date`, que usa a libc, e o `Intl`, que usa o Java, dizem os dois 09:00 para as 12:00 em UTC, e o número sai `1.234,5`.

**O Orca Mobile tem tradução**, e com o Mac em português ele abre em português. Quando o idioma muda com ele aberto, o texto muda na hora, sem recriar a Activity, porque o manifesto dele trata `locale`.

Os testes usam valores sintéticos (`scripts/teste_fuso.py`, `scripts/teste_idioma.py` e o roteiro de integração). A troca de idioma nos Ajustes do próprio Mac está na [conferência manual](degrau-5-conferencia-manual.md). As de fuso e de formato de hora não foram conferidas ali: nenhuma tela do Orca Mobile sem pareamento mostra hora.

### O que mais se viu no Runtime

- **A Activity que trata uma mudança de configuração nunca era avisada.** O `ActivityThread` descarta a configuração sem número de sequência, supondo outra mais nova a caminho, e o Runtime não o dava. Valia também para o tamanho e a escala da janela: o layout acompanhava, mas o `onConfigurationChanged` do app não rodava. Corrigido, com teste no `hello-webview`.
- **O Java só conhecia o fuso GMT.** O libcore do Android 16 lê a base de fusos de `etc/tz/versioned/9`, e o pacote só a tinha em `etc/tz`: `TimeZone.getTimeZone("America/Sao_Paulo")` respondia GMT. Corrigido, com o módulo de fusos completo.
- **Erro de rede nos canais do NIO vinha sem texto.** O ART só preenchia a mensagem em glibc e bionic (`JVM_GetLastErrorString`), e a exceção dizia `NioSocketError`; o tipo dela já era o certo. Corrigido na D6.1 (`patches/art/0085`).

### O que o Degrau 6 precisa saber

- **Rede.** O app aberto pelo usuário tem a rede do Mac, e o aberto por um teste, não ([ADR 0042](../adr/0042-rede-do-app-pela-libc-de-fachada-e-pelo-estado-do-mac.md)). O WebView tem a rede fechada à parte, no motor (`glue/cef/requisicoes.h`). Com rede, o app procura versão nova ao abrir, e o aviso pode mudar a tela inicial: o teste que compara a imagem precisa continuar sem ela.
- **WebView.** A amostra do terminal abre no app oficial, dentro do sandbox. Só com a janela do macOS: sem janela, abrir essa página encerra o app.
- **Pareamento.** Só **Paste code** serve, porque a câmera é negada. O cofre de chaves (D5.5) só abre com o app aberto pelo Lançador.
- **CPU parado.** O React Native pede um callback a cada quadro com a janela à vista, com ou sem o que desenhar ([Degrau 3](degrau-3-react-native.md#cpu-parado)). O app herda esse custo, que com o nterp cabe na meta: 16,9 milhões de instruções por segundo.

## Fora do escopo

- Pareamento, conexão e terminal (Degrau 6).
- Câmera e leitura de QR, áudio, notificações push.
- Qualquer mudança no APK. Ele é usado como publicado.
- Telas do `expo-dev-client`.

## Testes unitários

- Cofre de chaves sobre o Keychain: gravar, ler, apagar, chave ausente, duas Instalações com a mesma chave, remoção da Instalação apaga as entradas.
- Cada serviço falso criado ou ampliado por D5.4: contrato por método, incluindo a resposta "ausente".
- Shims acrescentados: conformidade por função.
- Instalador: APK com várias arquiteturas escolhe arm64 e extrai só as bibliotecas dela.

## Validação

- **Automática, verificação local:** baixa o APK oficial, confere o SHA-256, instala, executa, confere marcadores, captura de tela da tela inicial e navegação. A captura não contém dado pessoal: o app está sem pareamento.
- **Manual:** com os comandos em [`degrau-5-conferencia-manual.md`](degrau-5-conferencia-manual.md); o que ainda falta conferir está no [aceite da Primeira entrega](aceite-da-primeira-entrega.md).
  1. Baixar o APK `android-v0.0.78` do release oficial e instalar pelo comando. Esperado: Instalação criada.
  2. Abrir. Esperado: tela inicial em até 3 s, visual igual ao do app no celular.
  3. Percorrer as telas alcançáveis sem pareamento. Esperado: nenhuma tela em branco, nenhum diálogo de erro.
  4. Fechar e abrir de novo. Esperado: preferências mantidas.
  5. Olhar o Monitor de Atividade com o app parado. Esperado: dentro das metas.
  6. Fechar. Esperado: nenhum processo do Runtime.

## Guardrails do Degrau

- O APK não é versionado. Fica em pasta fora do versionamento e é conferido por SHA-256 a cada execução.
- Nenhum caminho de código específico para o pacote `dev.orca.app`. O que o Orca Mobile precisa entra como comportamento geral do Runtime.
- Serviço do Google ausente responde como ausente. Não se simula Play Services.
- Nenhuma credencial real em teste automático.

## Definição de concluído

Além da lista comum em [`qualidade.md`](../qualidade.md):

- [ ] D5.1 a D5.10 concluídas.
- [x] Tabela de D5.4 sem linha sem destino.
- [ ] Medições dentro das metas, ou desvio aprovado pelo dono do projeto e anotado.
- [ ] Roteiro manual executado pelo dono do projeto.
- [x] Portão P5 decidido: a conta Apple Developer não será aberta agora.

### O que falta para fechar

Conferido em 2026-12-24, no `main` de `2e619ff`. Nada disto é código do Degrau. A CPU parado saiu da lista: com o nterp, o app gasta 16,9 milhões de instruções por segundo, para a meta de 25.

| O que falta | De quem depende |
|---|---|
| A abertura a frio (D5.10), em três reinicializações do Mac, com `medir-abertura-a-frio.sh`. A meta é de 3 s | Medida, com alguém para reiniciar |
| As trocas de página ficam em 59,3 quadros por segundo com o JIT, e em 59,2 sem ele, para a meta de 60 ([medida](../medicoes/degrau-5.md#2026-12-28-com-o-jit)) | Decisão do dono do projeto: aceitar o desvio |
| O [Degrau 3](degrau-3-react-native.md#o-que-falta-para-fechar) concluído, de que este depende | Coordenador, com o que falta lá |
| O roteiro de conferência, agora no [aceite da Primeira entrega](aceite-da-primeira-entrega.md) | Conferência do coordenador |
| O teste de integração em três verificações locais seguidas, e o registro de conclusão | Coordenador: a verificação só roda o teste de um Degrau marcado como concluído. Chamado à parte em 2026-12-24, ele passa com a 0.0.78 e com a 0.0.82, em cerca de 4 minutos |

O dono do projeto decidiu o portão P5 e aceitou em 2026-12-24 os ADRs [0037](../adr/0037-sqlite-do-aosp-no-libandroid-runtime.md), [0038](../adr/0038-permissoes-decididas-pelo-manifesto-sem-perguntar.md), [0040](../adr/0040-modo-noturno-pela-aparencia-do-hospedeiro.md) e [0041](../adr/0041-fuso-idioma-e-hora-pelo-hospedeiro.md) e a ressalva da D5.8.

## Riscos e saída

| Risco | Saída |
|---|---|
| Um módulo Expo depende de API Android que exige um serviço grande | D5.4 mostra cedo; se o módulo não é usado na Primeira entrega, responde como ausente |
| Firebase ou ML Kit derrubam o app na inicialização por falta de serviços do Google | Atender o mínimo que os faz desistir com elegância, como em um aparelho sem Play Services |
| O cofre de chaves do Android pede operações criptográficas que o Keychain não expõe do mesmo jeito | Guardar a chave no Keychain e fazer a operação no processo; registrar em ADR |
| O visual diverge por fonte ou densidade | Corrigir no desenho; a referência é o app em um aparelho Android real |

## Registro de conclusão

| Campo | Valor |
|---|---|
| Data | |
| Commit | |
| Saída da verificação local | |
| Medições | [`docs/medicoes/degrau-5.md`](../medicoes/degrau-5.md), sem a abertura a frio |
| Decisão do portão P5 | Dono do projeto, 2026-12-24: a conta não será aberta agora |
| Conferência do dono do projeto | |
