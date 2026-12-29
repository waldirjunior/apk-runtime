# Degrau 4: WebView sobre CEF

**Estado:** Concluído em 2026-12-24 (iniciado em 2026-12-22) · **Prazo:** 4 semanas · **Critério de parada:** 8 semanas · **Ordem:** depois do Degrau 1; pode andar junto com os Degraus 2 e 3

## Objetivo

Um app Android que usa `android.webkit.WebView` mostra uma página no macOS, servida por interceptação de requisição, com troca de mensagens entre a página e o app, entrada de teclado e redimensionamento.

## Depende de

[Degrau 1](degrau-1-app-kotlin-em-janela.md) concluído. Não depende dos Degraus 2 e 3.

## App do Degrau

`apps/hello-webview`: app Kotlin com um WebView em tela cheia e uma barra nativa com um botão por cima da área do app. A página não existe na rede: o app a serve por `shouldInterceptRequest` em um endereço `https` de domínio inválido, como o Orca Mobile faz. A página mostra uma grade de texto desenhada em DOM, ecoa o que é digitado, informa o próprio tamanho em colunas e linhas, e troca mensagens com o app nos dois sentidos. Marcador de log em cada etapa.

## Contexto

- O Orca Mobile precisa de: interceptar `https`, `WebViewCompat.addWebMessageListener`, `WebViewCompat.addDocumentStartJavaScript`, e a ponte de mensagens do `react-native-webview` 14.0.1.
- O WebGL é desativado no Android pelo próprio Orca Mobile; o terminal usa desenho em DOM.
- O CEF entrega a página como textura compartilhada no macOS. Ninguém publicou um provider de `android.webkit` sobre o CEF.
- As funções de `WebViewCompat` passam por uma camada de compatibilidade do AndroidX que conversa com o provider por interfaces próprias. O provider precisa atendê-las; como exatamente, é a primeira meta.

## Metas

| Meta | Resultado | Verificação |
|---|---|---|
| D4.1 | Lista fechada das APIs de WebView que o `react-native-webview` 14.0.1 e o módulo `orca-mobile-web-shell` chamam, e de como o AndroidX chega ao provider | Tabela neste arquivo: API, quem chama, meta que a atende |
| D4.2 | CEF embutido no Runtime, renderizando fora da tela para textura compartilhada, com os processos auxiliares sob hardened runtime | Uma página de teste local é renderizada para um buffer e comparada com a referência |
| D4.3 | Provider de `android.webkit` registrado no framework; `WebView` instancia e carrega HTML dado em memória | Marcador de página carregada |
| D4.4 | `shouldInterceptRequest` atende requisições `https` com resposta dada pelo app, incluindo cabeçalhos e tipo de conteúdo | A página servida pelo app carrega com script, estilo e uma imagem |
| D4.5 | Script em início de documento e listener de mensagens, pelas funções de `WebViewCompat` | A página recebe o valor injetado antes do próprio script e troca mensagens nos dois sentidos |
| D4.6 | Demais APIs da lista de D4.1 | Um marcador por API |
| D4.7 | A textura da página é composta por GPU na janela, na posição e no recorte da View; a barra nativa aparece por cima | Captura de tela igual à referência, com a barra visível sobre a página |
| D4.8 | Mouse, rolagem, teclado e foco chegam à página; foco alterna entre a página e a barra nativa | Texto sintético aparece na grade; clique no botão nativo funciona depois de digitar na página |
| D4.9 | Redimensionar a janela redimensiona a página | A página informa o novo número de colunas e linhas |
| D4.10 | Fechar o app encerra os auxiliares do CEF; medição de memória e CPU parado com a página aberta | Zero processos 5 s depois de fechar; medições em `docs/medicoes/degrau-4.md` |

D4.1 e D4.2 andam juntas. D4.3 depende das duas.

### Andamento

- **D4.1, concluída em 2026-12-22.** A tabela das APIs, com quem chama e a meta que atende cada uma, e o caminho do AndroidX até o provider estão em [`webview-cef.md`](../pesquisa/webview-cef.md#parte-1-as-apis-d41), junto da pesquisa que a sustenta.
- **D4.2, concluída em 2026-12-22.** `scripts/compilar-cef` monta o motor e `scripts/teste_cef.py` o confere sem o ART: a página na janela igual à referência ([`motor-360x640.png`](../../tests/degrau-4-webview/referencias/motor-360x640.png)), dois auxiliares com hardened runtime e na sandbox, nenhum depois do fim, menos de 1% de CPU parado, nenhuma conexão, nenhum arquivo fora da pasta de dados e o Keychain intocado. O programa de teste (`glue/cef/teste_da_pagina.cc`) já exercita por dentro a interceptação, as mensagens, os scripts de início, a entrada e o histórico, que a D4.3 em diante liga ao `android.webkit`. Decisões nos ADRs [0022](../adr/0022-motor-das-paginas-no-processo-do-app.md) e [0023](../adr/0023-camada-da-pagina-atras-da-janela-do-app.md).
- **D4.3 a D4.7 e D4.9, prontas em 2026-12-22.** O `apps/hello-webview` roda no Runtime. `scripts/teste_webview.py` confere, na janela nativa de teste: a página servida por `shouldInterceptRequest`, com estilo, script e imagem; o valor injetado antes do script dela; as mensagens nos dois sentidos; a janela com a barra nativa por cima igual à referência ([`hello-webview-360x640.png`](../../tests/degrau-4-webview/referencias/hello-webview-360x640.png)); as colunas e linhas novas a cada tamanho; e uma linha por API da tabela, com as de fora dela recusadas pelo nome. Decisões no ADR [0024](../adr/0024-provider-de-android-webkit-no-runtime.md).
- **D4.8, pronta em 2026-12-22.** Clique, teclado com acentos, Backspace e foco entre a página e a barra, no mesmo teste. A roda do mouse e o trackpad chegam à página pelo `ACTION_SCROLL` que a camada de hospedeiro entrega a qualquer app (Degrau 3, D3.5): um ponto rolado no macOS é um dp rolado na página. O ponteiro é o do macOS, e o ícone que a página pede para ele não vale.
- **D4.10, pronta em 2026-12-23.** `tests/degrau-4-webview/integracao.sh` instala, abre, digita, fecha e remove o app três vezes: os processos acabam em 0,1 s, e nada fica fora da Instalação. Parado, o app soma 171,9 MB de pegada em três processos e gasta 0,36% de um núcleo ([medições](../medicoes/degrau-4.md)). A conferência que só uma pessoa faz está em [`degrau-4-conferencia-manual.md`](degrau-4-conferencia-manual.md). O que ficou por verificar e o que as próximas etapas precisam saber, no [relatório da frente](../../evidencias/degrau-4/relatorio-webview.md).

## Descobertas

- A bomba de mensagens externa do CEF não serve a um app parado: ela não avisa de todo trabalho adiado e gira até 10 ms por chamada. O laço da janela dá lugar ao do CEF, que roda o mesmo `[NSApp run]`.
- A sandbox do Chromium só deixa os auxiliares lerem dentro da pasta do executável principal: o framework fica ao lado do `processo-do-app`.
- A textura que o CEF entrega vale só durante a chamada; ficar com ela mostra quadros pela metade.
- O CEF não avisa quando um campo de texto recebe o foco sem o teclado virtual do sistema; quem avisa é o processo da página, pela troca do nó em foco.
- `canGoBack` e `getProgress` do Chromium ficam atrasados em relação ao aviso de que a página terminou, e o `react-native-webview` lê os dois nesse aviso: o motor os acerta antes.
- O Chromium rola pela árvore do último quadro que apresentou, e descarta toques até a primeira pintura com conteúdo de um documento. Um teste que muda a página e age no mesmo instante fala com a página antiga.
- As preferências de fonte do navegador do CEF não chegam à página, porque as do perfil passam por cima.
- Carregar a biblioteca do CEF com a VM rodando derrubava o processo em 7% das aberturas (5 em 70, sempre um `free` ou `malloc` de uma thread da VM dentro do Chromium): ele troca o alocador do processo e supõe que só há uma thread. Só apareceu repetindo o teste dezenas de vezes.
- O motor pode pôr a página no lugar antes de a janela nativa abrir, porque o WebView nasce no `onCreate`. A camada de hospedeiro exigia a janela, e o app caía em 6 de 100 aberturas. O teste do motor passou a criar a página antes da janela, o que torna a ordem fixa.
- No Android, a página carregada no `onCreate` começa sem tamanho, e o script dela pode rodar assim. A grade do app do Degrau quebrava a primeira linha com zero colunas quando a imagem decodificava antes do tamanho (3 em 150 aberturas); ela passou a esperar o tamanho.
- No perfil de sandbox do app (ADR 0029), o Chromium só acha os auxiliares se o identificador do pacote dele for o do Lançador. O caminho comprido da pasta temporária, que preocupava por causa do limite de 104 bytes de um soquete, não atrapalhou.
- O CEF conta quase tudo em pontos, mas a posição da rolagem vem em pixels da tela. Numa tela Retina o app via a página rolada em dobro. Os testes só tinham rodado em monitor de escala 1; agora rodam nas duas escalas, seja qual for o monitor.
- O leitor de JSON do CEF devolve 0 quando se pede um número com fração e o valor é inteiro: o app via a página sem nada para rolar.
- Um conjunto limitado de threads para as requisições trava: a página velha só solta as dela quando a nova entra, e a nova precisa de uma thread para entrar.
- O Chromium guarda viva a página que saiu e a mostra ao voltar, sem pedir nada ao app. O WebView do Android vem com isso desligado, e o cache escondia um defeito do provider ao voltar para um documento dado pronto.
- A página de erro de uma carga sobe em outro processo e pode terminar depois de outras cargas já terem entrado. O motor avisava `onPageFinished` mesmo assim, e um teste do histórico falhava 1 vez em 34.
- Uma página visível desde a criação roda antes de o WebView entrar na janela, e via a densidade 1 numa tela Retina. A tolerância de pixels do teste escondia; agora ele confere o `devicePixelRatio`.
- Ao voltar ou avançar, o Chromium só avisa o título depois do fim da carga. O app lia em `onPageFinished` o título da página anterior, sempre; os testes não viam porque liam um instante depois. O motor agora o tira da entrada do histórico.
- O Chrome mata o próprio processo se o encerramento passar de 10 s. Com a máquina ocupada, uma escrita do perfil segurou o fim por até 6 s, e uma vez o teste do motor passou do prazo. O teste agora desliga esse vigia; o app sai antes, no prazo dele.
- Desligar o motor com um quadro ainda a caminho na GPU derrubava o processo dentro do `CefShutdown`, 35 vezes em 40 quando a página fechava assim que carregava. O Chromium só termina a cópia quando a página pergunta por ela, e a página já não existe: esperar 1 s depois de fechá-la não mudava nada (19 em 20). O motor abre uma última página, vazia, e desliga quando o quadro dela chega, porque a GPU termina as cópias em ordem (0 em 160). Só o programa de teste passava por isso: o app sai sem desligar o motor, e o Orca Mobile fechou 20 vezes pela janela com o terminal aberto sem cair.
- Por sair sem desligar o motor, o processo perde o que a página gravou logo antes: no programa de teste, saindo na hora como o app, o `localStorage` e os cookies se perderam em 18 de 18, e o IndexedDB ficou em todas. Fechar a página e gravar os cookies antes de sair guardou os cookies em 18 de 18 e o `localStorage` em 13. Desde 2026-12-29 o processo desliga o motor antes de sair, e nada disso se perde ([ADR 0046](../adr/0046-motor-das-paginas-desliga-depois-de-a-janela-sumir.md)).
- Fechar o app no primeiro segundo depois de a página carregar demora mais: o Chromium prende a thread principal de 0,5 a 1 s ao destruir a primeira página. Com a página aberta há alguns segundos, o motor inteiro desliga em 0,2 s.
- O `localStorage` vive no processo do serviço de armazenamento, que o grava em poucos milissegundos quando o processo da página acaba, sem depender do motor. Fechar a página pelo motor espera a GPU, e com o app preso isso às vezes não cabia no prazo.
- O AppKit do macOS 26 não leva a `terminate:` o evento de sair que vem do Dock e do fim da sessão, e responder a ele que o app não sai interromperia o desligamento do Mac. A primeira versão do fechamento só tratava o `terminate:` e teria deixado esse caso de fora.
- Enquanto um processo vive, o macOS não abre outro do mesmo app, nem com o antigo fora do Dock: manda a ele um pedido de reabrir. Os pedidos que chegam com a thread principal ocupada esperam na fila.
- O perfil do Chromium grava cookies e `localStorage` mesmo sem pedido, e também gravava o histórico de endereços e os erros de script das páginas. Os documentos diziam que tudo ficava na memória.
- `MimeTypeMap` e `URLConnection.guessContentTypeFromName` não conheciam `svg`, `woff2`, `wasm` nem `apk`, em nenhum app: o conversor do framework descartava os dados do mapa de tipos, que ficam fora da pasta da classe que os lê, e ninguém instalava o mapa, que no Android é o `RuntimeInit` que instala.
- O Chromium abre um processo só para notificações do macOS no início, mesmo com `disable-notifications`; desligam-no as opções `NativeNotifications` e `SystemNotifications`.

## Fora do escopo

- WebGL, vídeo, áudio, câmera e microfone na página.
- Downloads, janelas abertas pela página, permissões de site.
- Navegação para a internet aberta. O app do Degrau e o Orca Mobile só carregam conteúdo servido por interceptação.
- APIs de WebView fora da lista de D4.1.

## Testes unitários

- Provider: conversão de requisição e de resposta (método, cabeçalhos, tipo de conteúdo, corpo vazio, corpo grande, resposta nula que significa "não interceptar").
- Regras de origem para o listener de mensagens: origem permitida, origem recusada, curinga.
- Codificação das mensagens entre os processos: texto, texto vazio, texto com caracteres fora do ASCII, mensagem maior que o limite.
- Ordem de injeção: o script de início de documento roda antes de qualquer script da página.
- Camada de hospedeiro: conversão de posição e recorte da View em geometria da camada da página.

## Validação

- **Automática, verificação local:** instala e executa `apps/hello-webview`, confere marcadores e captura de tela, injeta texto e redimensionamento, com a composição por GPU.
- **Manual:**
  1. Instalar e abrir o app. Esperado: grade de texto na janela, barra nativa por cima.
  2. Digitar um parágrafo com acentos. Esperado: eco na grade, sem atraso perceptível.
  3. Redimensionar a janela. Esperado: a página informa colunas e linhas novas, sem borrão.
  4. Clicar no botão da barra nativa e voltar a digitar na página. Esperado: o foco alterna certo.
  5. Deixar parado um minuto. Esperado: CPU perto de zero, somando os auxiliares.
  6. Fechar. Esperado: nenhum processo do Runtime nem do CEF.

## Guardrails do Degrau

- O CEF entra como binário oficial ou compilado do fonte oficial, com versão e licença em `THIRD_PARTY.md`.
- API de WebView fora da lista de D4.1 lança erro com o nome dela. Nada devolve sucesso sem fazer.
- O provider não permite que a página leia arquivos do hospedeiro nem acesse a rede além do que o app pediu.
- O perfil de dados do CEF fica dentro da Instalação.

## Definição de concluído

Além da lista comum em [`qualidade.md`](../qualidade.md):

- [x] D4.1 a D4.10 concluídas.
- [x] Tabela de D4.1, com todas as linhas atendidas. Ela ficou em [`webview-cef.md`](../pesquisa/webview-cef.md#parte-1-as-apis-d41), junto da pesquisa, e não neste arquivo. A `addJavascriptInterface` é recusada pelo nome, de propósito: o `react-native-webview` só a chama quando falta o ouvinte de mensagens, que existe.
- [x] Medições registradas; a soma de memória com a do Degrau 3 é comparada com a meta de 700 MB e o resultado fica anotado.
- [x] Roteiro manual executado. Quem roda é o coordenador, por decisão do dono do projeto de 2026-12-19 ([a conferência](#a-conferência-de-2026-12-24)).
- [x] Da lista comum: o teste de integração do Degrau em três execuções seguidas da verificação local. As saídas estão no [registro](#registro-de-conclusão).

### A conferência de 2026-12-24

Pelo coordenador, com a janela na frente e entrada de verdade do macOS, no pacote do commit `f9dd045`. As imagens estão em [`evidencias/degrau-4/conferencia-2026-12-24/`](../../evidencias/degrau-4/conferencia-2026-12-24/LEIA.md).

| Passo | Resultado |
|---|---|
| Abrir | Em 1,8 a 3,3 s, sem pedido do macOS |
| Digitar com acentos | Certo |
| Colar de fora, desfazer e refazer | Certo |
| Copiar tudo | A área de transferência recebeu o texto inteiro, com acentos e japonês |
| Recortar tudo e desfazer | A grade esvazia, e o texto volta |
| Avisar a página e continuar digitando sem clicar | `aviso 1 do app` aparece, e o texto seguinte vai para a página |
| Redimensionar pela borda | De 360x672 para 521x782; a grade foi de 40x27 para 59x32, nítida |
| Parado | De 0,1% a 0,3% de um núcleo, somando os auxiliares |
| Fechar pelo botão | O app sai com código 0, e nenhum processo fica |

**Ressalvas:**

- **O passo "Parado" foi um `top` de 8 s**, com a janela possivelmente coberta, e não um minuto à vista. O minuto à vista está na medição automática: 0,36%.
- **Não conferidos:** o emoji pelo painel do macOS, a inércia do trackpad e a troca entre monitores. A validação deste arquivo não os pede; a [conferência manual](degrau-4-conferencia-manual.md) os lista.

## Riscos e saída

| Risco | Saída |
|---|---|
| A camada de compatibilidade do AndroidX exige do provider algo que não dá para atender sobre o CEF | Registrar o ponto exato; a alternativa é o WebView do Chromium para Android carregado pelo loader ELF, que reabre o [ADR 0005](../adr/0005-webview-sobre-cef.md) |
| A composição da textura com Views nativas por cima não fica correta | Restringir a Primeira entrega a WebView sem Views sobrepostas, se o Orca Mobile permitir; conferir no Degrau 6 |
| Os auxiliares do CEF estouram a meta de memória | Reduzir processos e recursos do CEF ao necessário para conteúdo local; levar o número ao dono do projeto |
| App Sandbox e a sandbox própria do CEF entram em conflito | Tratar junto com a decisão do portão P3 |

## Registro de conclusão

| Campo | Valor |
|---|---|
| Data | 2026-12-24 |
| Commit | `797d4a2`, o das duas primeiras verificações; este registro entrou no commit seguinte |
| Saída da verificação local | Três completas seguidas, todas verdes, com a integração deste Degrau em três voltas em cada uma: [a primeira](../../evidencias/degrau-4/fechamento-1-verificacao-local.log), [a segunda](../../evidencias/degrau-4/fechamento-2-verificacao-local.log) e a do pull request que traz este registro, com o resultado no texto dele |
| Versão do CEF | 158.0.7+g8900448+chromium-158.0.8127.108 |
| Medições | [`docs/medicoes/degrau-4.md`](../medicoes/degrau-4.md) |
| Conferência | Rodada pelo coordenador em 2026-12-24, no pacote do commit `f9dd045`, com o resultado esperado em todos os passos e [duas ressalvas](#a-conferência-de-2026-12-24). ADRs 0022, 0023 e 0024 aceitos pelo dono do projeto em 2026-12-23 |
