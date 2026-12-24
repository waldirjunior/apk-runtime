---
status: accepted
---

# O motor das páginas: o CEF no processo do app, dentro do laço da janela, com dois auxiliares

Como o CEF do [ADR 0005](0005-webview-sobre-cef.md) entra no Runtime: o motor (`glue/cef/`) roda no processo do app, com a GPU e a rede do Chromium em threads dele, e a thread principal passa a rodar o laço de mensagens do CEF no lugar do da janela, um laço só. Ficam fora do processo do app o da página e o do armazenamento, com a sandbox do Chromium e hardened runtime. A rede é fechada, e nada do que o Chromium liga por padrão abre pedido do macOS nem grava fora da Instalação. A página na janela é o [ADR 0023](0023-camada-da-pagina-atras-da-janela-do-app.md). Aceito pelo dono do projeto em 2026-12-23.

## Como funciona

- **O laço.** O CEF precisa da thread principal, que é a da janela (`[NSApp run]`, [ADR 0014](0014-camada-de-hospedeiro-da-janela.md)). No primeiro WebView, a camada de hospedeiro para o laço dela e chama `CefRunMessageLoop` na mesma thread, que roda o próprio `[NSApp run]` com as fontes do Chromium registradas nele: teclado, janela e página saem do mesmo laço, sem temporizador do Runtime. Quando o motor encerra, o laço da janela volta. A `NSApplication` do processo é a subclasse que o Chromium exige (`CrAppControlProtocol`), criada pela camada de hospedeiro desde o início, porque depois não há como trocar.
- **Os processos.** `in-process-gpu` e `NetworkServiceInProcess2` põem a GPU e a rede no processo do app, como o WebView do Android faz. `renderer-process-limit=1`, sem isolamento por site e sem processo de reserva, deixa um processo para as páginas. O serviço de armazenamento não tem opção de rodar no app: é o segundo auxiliar.
- **A sandbox.** Os auxiliares só leem dentro da pasta do executável principal. Por isso o framework, o `auxiliar-do-cef` e as licenças ficam em `cef/`, ao lado do `processo-do-app`. O auxiliar é assinado com hardened runtime e duas exceções: `allow-jit`, que o V8 usa, e `disable-library-validation`, sem a qual ele não carrega o framework, de outra assinatura.
- **Dentro do perfil do app.** Um app aberto pelo Lançador ou por `apk-runtime executar` roda no perfil do [ADR 0029](0029-sandbox-por-perfil-proprio-na-inicializacao.md), que os auxiliares herdam, e o macOS não aplica a sandbox do Chromium por cima. O motor sabe disso pelo ambiente que a abertura do app prepara (`crates/host/src/lancamento.rs`), que traz também a pasta temporária do Chromium e um pacote do macOS só com o identificador do Lançador, porque o perfil só deixa as portas com esse nome. O auxiliar confere sozinho em que caso está, e sem sandbox nenhuma não roda.
- **O alocador do processo.** O Chromium troca o alocador do processo inteiro quando a biblioteca dele carrega, e supõe que só há uma thread: a zona do sistema sai da lista por um instante, e o `free` de outra thread derruba o processo. No Runtime a VM já está rodando. A saída é a do próprio Chrome: antes da primeira thread, o processo põe na frente uma zona provisória, que só repassa à do sistema e que o Chromium reconhece pelo nome e troca no lugar dela (`crates/host/src/zona_de_alocacao.rs`). Vale para todo app com janela, porque nessa hora ainda não se sabe se ele usa WebView; custa uma chamada a mais por alocação.
- **As requisições.** Toda requisição da página vira um evento para o app, que responde quando quiser: cabeçalhos, e o corpo em partes de até 1 MiB, com a leitura da página segurando a próxima. O que o app não intercepta falha com `ERR_INTERNET_DISCONNECTED`. O que não passa pela interceptação (WebSocket, WebRTC, WebTransport) para no resolvedor de nomes, que não acha nome nem endereço nenhum. Não depende da permissão `INTERNET` nem do estado de rede do lançamento, porque é fechado em qualquer um. O teste conta as conexões e as consultas de DNS do processo, e são zero. Quem abrir a rede para as páginas precisa consultar o mesmo estado que a libc de fachada.
- **As regras de mensagem e os scripts de início** rodam no processo da página, na criação do contexto de cada quadro, antes de qualquer script dela. Uma carga espera o processo da página confirmar as regras em vigor. A origem de cada mensagem é conferida outra vez no processo do app.
- **O ritmo.** Uma página que ninguém vê, por estar sem lugar na tela ou com a janela toda coberta ou minimizada, desenha 4 vezes por segundo, como o app ([ADR 0032](0032-relogio-de-quadros-lento-com-a-janela-coberta.md)), sem deixar de ser visível para ela mesma. A camada de hospedeiro avisa o motor quando a janela é coberta.
- **Voltar no histórico** carrega a página de novo pelo app: o Chromium guardaria viva a página que saiu, e o WebView do Android não a guarda, a não ser que o app peça.
- **Os eventos** vão do CEF para o app por uma fila só, que uma thread do app lê bloqueando. Nenhuma thread do CEF entra no ART. As chamadas do app vão para a thread do CEF como tarefas.
- **Fora do processo do motor nada muda no Mac do usuário:** a chave do Chromium fica na memória, em vez do item "Chromium Safe Storage" do Keychain; mDNS, busca de aparelhos na rede local, notificações nativas e atualização de componentes ficam desligados; e o perfil fica em `dados/app_webview` na Instalação.
- **O que fica no disco.** Como no WebView do Android, os cookies com prazo e o `localStorage` duram entre as aberturas do app e saem com a Instalação. Os cookies são cifrados com uma chave fixa do Chromium, porque a do Keychain está desligada: quem lê a Instalação os lê. O histórico de endereços está desligado, os erros de script da página vão ao console do app, e não ao `cef.log`, e as respostas do app não entram no cache. `scripts/teste_cef.py` procura o conteúdo das páginas nesses arquivos.

## O que foi medido

Com o programa de teste da D4.2 (`glue/cef/teste_da_pagina.cc`, `scripts/teste_cef.py`) e o experimento que o antecedeu, no MacBook do projeto:

| Configuração | Processos, com o do app | Memória |
|---|---|---|
| Padrão do CEF | 7 | 219 MB |
| GPU no app, sem reserva | 4 | 148 MB |
| GPU e rede no app (a escolhida) | 3 | cerca de 120 MB de pegada |

- Parado, com a página aberta: 0,16% a 0,18% de um núcleo, somando app e auxiliares, em quatro execuções com a máquina ocupada por outros builds. Antes de `disable-stack-profiler`, o amostrador de pilhas do Chromium acordava o processo cerca de 53 vezes por segundo.
- Os números com o Runtime em volta são os da D4.10.

## Considered Options

- **`external_message_pump`**, em que o app chama o CEF quando ele pede: recusada, embora fosse o caminho previsto para a frente. O CEF não avisa do trabalho adiado que surge dentro da própria chamada, e o programa de exemplo dele compensa consultando 30 vezes por segundo; e cada chamada gira até 10 ms à toa. As duas coisas contrariam a regra de não ter temporizador fixo nem CPU parado.
- **`multi_threaded_message_loop`**: não existe no macOS.
- **O motor num processo próprio**, com o app falando com ele: recusada. Soma um processo e leva a textura e cada evento por mais uma fronteira. O CEF já isola a página.
- **`single-process`**: recusada. Tira a página da sandbox e o Chromium não a mantém para produção.

## Consequences

- Depois do primeiro WebView, a memória que o processo aloca, inclusive a do ART e a do Skia, vem do alocador do Chromium.
- Um defeito na GPU ou na rede do Chromium derruba o app, como no WebView do Android.
- Depois de encerrado, o CEF não volta no mesmo processo. O motor nasce no primeiro WebView e só encerra com o app.
- Quando uma carga falha, o Chromium abre a página de erro num segundo processo de página, que some na carga seguinte; o da página pode terminar nesse meio-tempo e dar lugar a um novo. É o isolamento de páginas de erro dele, sem opção para desligar.
- No início, o Chromium roda `/usr/bin/profiles status -type enrollment` para saber se a máquina é gerenciada. É leitura local, sem opção para desligar.
- O CEF ocupa 280 MB no pacote, sem os idiomas e o Vulkan por software. O pacote oficial é redistribuído sem alteração, pela exceção do [G1](../guardrails.md): tirar arquivos inteiros da pasta não altera nenhum.
- Subir a versão do CEF é repetir o teste: os nomes das opções do Chromium não são interface estável, e uma que suma deixa de valer sem aviso. O teste confere os efeitos (processos, Keychain, rede, arquivos, CPU), e não os nomes.

## Nota de 2026-12-24

O corpo de uma resposta do app vai ao motor em partes de 64 KiB ([`Requisicoes.kt`](../../services/src/webview/kotlin/apkruntime/webview/Requisicoes.kt)). O limite de 1 MiB, citado acima, é do que já foi entregue e a página ainda não leu: passando dele, quem entrega espera ([`requisicoes.h`](../../glue/cef/requisicoes.h)).
