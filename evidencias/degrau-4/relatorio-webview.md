# Relatório da frente WebView, Degrau 4

Data: 2026-12-23.

O `hello-webview` instala, abre e roda no Runtime. A página, servida pelo app por `shouldInterceptRequest` num endereço `https` de domínio inválido, aparece na janela com a barra nativa por cima, recebe mouse, rolagem e teclado, acompanha o tamanho da janela e troca mensagens com o app nos dois sentidos. Fechar o app encerra todos os processos do CEF. O Degrau não está declarado concluído: faltam a conferência manual e o aceite dos três ADRs.

## Metas e commits

| Meta | Commit | Estado |
|---|---|---|
| D4.1, tabela das APIs e licenças do CEF | `8ec7dcd` | Pronta |
| D4.2, CEF fora da tela, na janela | `9b35607` | Pronta |
| Decisão do CEF no G1 | `4a37937` | Registrada |
| D4.3 a D4.7 e D4.9, provider, interceptação, mensagens, composição e tamanho | `4580697` | Prontas |
| D4.8, mouse, rolagem, teclado e foco | `46a40e1`, `e72824c` | Pronta |
| Três defeitos raros na abertura | `6c01ce9` | Corrigidos |
| D4.10, fim dos processos e medições | `7714b4d`, `b98e1b3`, `eeac2e5` | Pronta |
| Correções nos testes | `42f0ef7`, `e4ba404` | Feitas |
| O WebView dentro do sandbox do app (ADR 0029) | `69f7353`, `2e4f47c` | Pronto |
| Rolagem em tela Retina, e testes nas duas escalas | `b33a781` | Corrigida |
| Correções da revisão independente | `ee743fa`, `8e3f923`, `eb95503` | Em `main` |
| Tipos de arquivo do Android, e copiar, colar e desfazer na conferência manual | `7151d92`, `814044a` | Prontos; entram pela integração seguinte |
| O título certo em `onPageFinished` ao voltar e avançar, e o teste do motor sem o vigia de 10 s do Chrome | `1775bcd`, `4928925` | Prontos; entram pela integração seguinte |

Medições: 171,9 MB de pegada somada em três processos, 0,36% de CPU parado, fim em 0,11 s e 480 MB de pacote, 280 MB deles do CEF ([`degrau-4.md`](../../docs/medicoes/degrau-4.md)).

## Última verificação completa

Os commits até `b33a781` entraram em `main` pela integração única de 2026-12-23, com a verificação completa verde ([`pilha-unica-verificacao-local.log`](../degrau-6/pilha-unica-verificacao-local.log)). Os dois primeiros commits da revisão entraram na seguinte. O último, `eb95503`, entrou com a integração de `5fd00f4`, também com a verificação completa verde ([`fechamento-1-verificacao-local.log`](../degrau-2/fechamento-1-verificacao-local.log)). Os commits que vêm depois dele ainda não passaram por uma.

O que rodei e passou no conteúdo das correções: os 192 testes do crate `host`, os de Kotlin, `scripts/teste_cef.py` e `scripts/teste_webview.py` (três rodadas seguidas antes do rebase e uma sobre `b580c16`), com 0 pixels fora das referências nas escalas 1 e 2, e três voltas de `tests/degrau-4-webview/integracao_do_app.py` dentro do sandbox do app.

Antes da revisão, no conteúdo de `b33a781`: `scripts/teste_cef.py` e `scripts/teste_webview.py` nas escalas 1 e 2, com 0 pixels fora das referências; `tests/degrau-4-webview/integracao.sh`, três voltas dentro do sandbox do app, em tela Retina; e os 161 testes do crate `host`. A compilação completa do zero foi antes, sobre `ec0def8`.

**Falha no caminho até ela.** Em 2026-12-23, a primeira tentativa da etapa de compilação parou no teste `datas_com_os_marcadores_do_android`, do crate `shims` (`crates/shims/src/arquivos/testes.rs:356`): a data de acesso do arquivo virou a hora da execução entre a escrita e a leitura dela. A suspeita é outro processo lendo o arquivo, sem prova. Ao repetir a suíte 210 vezes, o `abrir_com_os_sinalizadores_do_android` (`:132`) falhou duas: ele supõe que o descritor duplicado é maior que o original, e outra thread pode ter liberado um menor. Os dois são intermitentes, já estavam em `main` e foram passados à frente Shims pelo coordenador. Repeti a etapa sem mudar nenhum deles.

## Revisão independente

O coordenador apontou 11 pontos por leitura. Confirmei cada um com um teste que falhasse antes de corrigir. Dois não se sustentaram, e estão ditos abaixo.

| Ponto | O que o teste mostrou | Agora |
|---|---|---|
| 1. Cmd+C e Cmd+V no terminal | Cmd+V chegava à página como Ctrl+V | Cmd+C, V, X e A copiam, colam, cortam e selecionam, com os eventos `copy` e `paste`; Ctrl+C chega como tecla. Cmd+Z e Cmd+Shift+Z desfazem e refazem num campo da página. Os campos nativos não mudaram |
| 2. Threads das requisições | 12 respostas presas paravam todos os WebViews, até a navegação que as cancelaria | Sem limite de threads; 40 presas, inclusive as que ignoram o cancelamento, não param nada |
| 3. `file:///android_asset/` | Falhava em silêncio | Lido do APK do app; os outros arquivos falham com `onReceivedError` |
| 4. "Sem rede" no CEF | **Não se sustenta.** Zero conexões e zero consultas de DNS, por requisição, `dns-prefetch`, `preconnect`, WebSocket, WebRTC e WebTransport | Fechado em qualquer estado de rede. O pedido feito de dentro de um service worker não foi exercitado: o registro dele é recusado antes |
| 5. WebView fora da janela, e janela coberta | Nunca anexado, ele já ficava visível, como no Android; retirado da janela, ficava escondido, ao contrário do Android. Coberta, uma animação gastava o mesmo que à vista | Visível nos dois casos. Sem ninguém ver, desenha 4 vezes por segundo |
| 6. `window.open` e `target=_blank` | Não abriam nada | Abrem no próprio WebView, depois de `shouldOverrideUrlLoading` |
| 7. `onCreateWindow` | O erro não era lançado | Lançado, com o nome |
| 8. `setForceDark`, `removeJavascriptInterface` | Os dois lançavam | O primeiro é guardado; o segundo não tem efeito, e está na tabela |
| 9. Voltar a um `loadDataWithBaseURL` | O cache de páginas do Chromium escondia o defeito. Sem ele, o app era chamado no lugar do documento | O documento volta. O cache fica desligado, como no WebView do Android |
| 10. Origem da mensagem | **Não reproduzido.** Mais de um milhão de mensagens durante trocas de página, no quadro principal e num iframe, e nenhuma com a origem trocada | Sem mudança |
| 11. Cookies e `localStorage` | O contrário do que os documentos diziam: já duravam entre as aberturas | Documentos corrigidos. O histórico de endereços e os erros de script, que também iam ao disco, não vão mais |

Os testes que faltavam existem: auxiliares órfãos depois de `kill -9`, o conteúdo da página fora de `dados/app_webview` e do `cef.log`, e copiar e colar por Cmd com uma área de transferência só do teste.

CPU em porcentagem de um núcleo, somando app e auxiliares, 8 a 10 s por medida, com a máquina ocupada por outros trabalhos:

| Página | À vista | Coberta, antes | Coberta, agora |
|---|---|---|---|
| Animação contínua | 9 a 15 | 10,8 | 1,1 |
| Cursor piscando num campo | 0,5 a 1,3 | não medido | 0,6 a 1,2 |

O cursor pede poucos quadros por segundo, e o ritmo lento quase não muda o custo dele.

A falha intermitente de `canGoForward`, que a frente Rede encontrou 1 vez em 34, era do motor: a página de erro de uma carga pode terminar depois de outras cargas, e o app recebia o `onPageFinished` atrasado. Um teste novo o reproduz em 5 de 6 execuções sem a correção, e em nenhuma de 6 com ela.

Dois pontos ficam com limite: duas entradas do histórico com o mesmo endereço, uma dada pronta e outra não, mostram as duas a mais nova; e `file:///android_res/` falha com `onReceivedError`, embora o Android o atenda.

## Defeitos achados por repetição

Nenhum dos três aparecia numa rodada só. Depois das correções, 150 aberturas seguidas passaram, outras 60 depois do primeiro rebase, e 63 no conteúdo final, dentro do sandbox do app.

| Defeito | Frequência | Correção |
|---|---|---|
| O Chromium troca o alocador do processo e supõe uma thread só; com a VM rodando, um `free` derrubava o app | 5 em 70 | Zona de alocação provisória, posta antes da segunda thread, como o Chrome faz |
| A camada de hospedeiro exigia a janela aberta para receber a página, que nasce no `onCreate` | 6 em 100 | A página existe sem janela; o teste do motor agora a cria antes dela |
| A página do app de teste quebrava a primeira linha com zero colunas | 3 em 150 | A página espera ter tamanho |

Um quarto defeito só aparecia em tela Retina, e a frente Orca Mobile o encontrou quando o monitor externo saiu: o app via a página rolada em dobro. Junto dele corrigi outro, de qualquer escala: o tamanho do que rola chegava 0 ao app. Os testes agora rodam nas escalas 1 e 2, seja qual for o monitor.

## Decisões, em ADRs propostos

- **0022:** o motor roda no processo do app, com a GPU e a rede do Chromium, e dois processos auxiliares. Não segue a direção que recebi, de usar a bomba de mensagens externa do CEF: ela não avisa de todo trabalho adiado e gira até 10 ms por chamada. O laço do CEF toma o lugar do da janela na mesma thread.
- **0023:** a página é uma camada própria atrás da janela do app, que abre um recorte para ela.
- **No 0022, o sandbox do app.** O ADR 0029 entrou em `main` enquanto eu trabalhava, e o WebView não abria dentro do perfil dele. Agora abre, por `apk-runtime executar` e pelo Lançador. Como o 0029 já registra, a página fica só com o sandbox do app, sem o do Chromium por cima. Fora do perfil, o do Chromium continua obrigatório.
- **0024:** o provider fica no `webview.jar`, com carregador próprio, e atende o AndroidX pelo nome dos métodos, sem cópia das interfaces dele.

Outras, sem ADR:

- Os quadros da página passam de BGRA, a ordem do CEF, para RGBA, a dos buffers da janela desde a mudança da Shims (`2782d83`), na mesma cópia que já existia.
- A rolagem é a da frente do React Native (D3.5). Eu tinha feito outra ao mesmo tempo e a descartei no rebase: a de `main` guarda a fração de pixel e não dobra a inércia.
- Os atalhos Ctrl+C, V, X, A, Z e Y valem na página, e os mesmos com o Comando.
- `scripts/lib/app.sh` compila os apps só em Kotlin, sobre o `scripts/lib/apk.sh`. O `hello-kotlin` passou a usá-lo.

## O que não foi verificado

- **A conferência manual** ([roteiro](../../docs/roadmap/degrau-4-conferencia-manual.md)): clique, teclado e trackpad do sistema. Os testes fazem os eventos dentro do processo.
- **A troca de monitor com a janela aberta**, entre um de escala 1 e a tela Retina. Os testes cobrem as duas escalas, cada uma desde a abertura.
- **Copiar e colar com a área de transferência real.** Os testes trocam a do processo por uma só deles, para não tocar na do usuário.
- **A causa de uma falha da integração do Degrau.** Um processo saiu entre duas leituras do script de medição. Não se repetiu em 27 voltas, e o log não guardou qual era. Tirei a corrida do script; se voltar, o nome do processo aparece.
- **O Orca Mobile.** A tabela da D4.1 foi conferida API por API, mas nenhuma página dele rodou.
- **A memória com o React Native junto**, que a definição de concluído compara com a meta de 700 MB. Depende do Degrau 3.
- **O WebView por muito tempo dentro do perfil**, com página grande. Os testes ficam segundos nele.
- **A abertura pelo Lançador** num teste automático. Conferi uma vez, por um script avulso, com raiz e chaveiro temporários: abre, digita, fecha e é removido sem deixar processo. O teste de integração usa `apk-runtime executar`, que percorre o mesmo caminho.

## O que as próximas etapas precisam saber

1. **Assinatura (D6.10).** A decisão sobre o CEF exige que o usuário possa trocar a biblioteca. Com hardened runtime, um processo só carrega biblioteca da mesma equipe ou da Apple. `compilacao/pacote/permissoes.plist` diz que `disable-library-validation` sai com o certificado do produto. Se sair, o CEF trocado pelo usuário não carrega. Para o `processo-do-app` e o `auxiliar-do-cef`, a permissão precisa ficar, ou o produto precisa documentar como reassinar o pacote inteiro. A notarização aceita essa permissão.
2. **"Sem alteração" (D6.10).** O pacote do Runtime leva o binário do CEF intacto, mas sem os idiomas não usados nem o Vulkan por software, que são arquivos inteiros. A assinatura Developer ID reassina o framework, o que muda o arquivo. Entendo que nada disso é modificação da biblioteca, mas é leitura minha, a confirmar com quem revisar as licenças.
3. **Arquivos dentro do processo do app.** A `libwebview_cef` usa a libc de fachada: código nosso ali só abre caminho do Android. O que precisa de caminho do macOS é feito na abertura do app, em `crates/host/src/lancamento.rs`.
4. **Ordem na abertura (Degraus 3 e 5).** O alocador do processo passa a ser o do Chromium no primeiro WebView. Código nativo que troque ou inspecione zonas de `malloc` precisa saber disso.
5. **Ajustes do processo.** `minimumFontSize` e cookies de terceiros valem para todos os WebViews do app: o último valor pedido vence.
6. **Versão do CEF.** As opções do Chromium que desligam processos e serviços não são interface estável. `scripts/teste_cef.py` confere os efeitos; rode-o a cada troca de versão.
7. **Chamadas do Chromium sem opção de desligar.** No início ele roda `/usr/bin/profiles status -type enrollment`, e uma carga que falha abre um segundo processo de página por um instante. Dentro do perfil, a consulta é negada, sem efeito.

8. **Tipos de arquivo.** `MimeTypeMap` e `URLConnection.guessContentTypeFromName` só conheciam o mapa mínimo do libcore, em qualquer app. Agora usam o do Android. Os dados já vinham no `android-all` e são de domínio público e Apache-2.0 ([`THIRD_PARTY.md`](../../THIRD_PARTY.md)); nada foi baixado.

## Diferenças entre a especificação e o que existe

- A D4.8 fala em mouse, mas o clique continua chegando como toque, como no Degrau 1. Só a rolagem chega como mouse.
- O item "Tabela de D4.1 neste arquivo" da definição de concluído: a tabela está em `docs/pesquisa/webview-cef.md`, com link no arquivo do Degrau.

## Textos para o coordenador

- `docs/roadmap/README.md`: o Degrau 4 passa a "Em andamento".
- `docs/roadmap/degrau-6-primeira-entrega.md`, D6.10: entram os itens 1 e 2 acima.
