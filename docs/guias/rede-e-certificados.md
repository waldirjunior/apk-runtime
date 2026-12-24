# Rede e certificados

Este guia responde como um app Android usa a rede do Mac sem máquina virtual, como o projeto corta a rede quando precisa e de onde vêm as autoridades certificadoras.

Estado: em `main`, o app aberto pelo usuário tem a rede do Mac só de saída, sabe quando ela muda e confia nas autoridades do macOS; a queda real da rede e o sono do Mac ainda não foram conferidos.

## O problema

No Android, a rede de um app passa por três coisas que o Runtime não tem. O kernel Linux aplica a permissão INTERNET e derruba as conexões de uma rede que caiu. O serviço `connectivity`, que roda no `system_server` (o processo central do sistema), diz ao app que rede existe. Uma pasta do sistema guarda as **autoridades certificadoras**, os certificados de raiz em que o TLS (a criptografia do HTTPS) confia.

No Runtime, o app é um processo comum do macOS. O código do Android dentro dele chama a libc (a biblioteca C que faz a ponte com o kernel) para abrir sockets. Cada uma das três coisas precisa de um substituto.

## A regra fica na libc de fachada

A **libc de fachada** é o conjunto de funções do projeto que se põe entre o código do Android e a libc do macOS. Ela já traduzia os caminhos de arquivo ([framework sem o sistema](framework-sem-o-sistema.md)). `socket`, `bind`, `listen`, `connect`, `sendto` e `getaddrinfo` também passam por ela ([`exportacoes_da_rede.rs`](../../crates/host/src/exportacoes_da_rede.rs), [ADR 0042](../adr/0042-rede-do-app-pela-libc-de-fachada-e-pelo-estado-do-mac.md)).

Duas saídas mais simples falham.

**Só o serviço `connectivity`.** O serviço dizia ao app que não havia rede. Isso é apenas informação. O Orca Mobile, o App âncora, não a consulta antes de procurar versão nova no GitHub, e o pedido saía pela rede do Mac ([ADR 0039](../adr/0039-processo-sem-rede-na-libc-de-fachada.md)).

**O sandbox do macOS.** O **sandbox** é a regra do sistema que limita o que um processo alcança. Ao negar a rede, ele responde `EPERM`. O Android traduz `EPERM` como falta da permissão INTERNET: o app recebe `SecurityException` e encerra.

Na libc de fachada, cada recusa volta com o `errno` que o Android daria.

### O sandbox continua por baixo

O perfil do app permite conexão de saída por IP e a resolução de nomes, e não permite escuta ([`perfil.sb`](../../crates/host/src/sandbox/perfil.sb)). Ele não decide quando há rede. Uma regra de rede por modo no sandbox foi recusada: o filtro `localhost` do perfil não aceita a forma `::ffff:a.b.c.d`, um endereço IPv4 escrito como IPv6, que é como o Java do Android conecta. Os testes perderiam o loopback, a rede do computador consigo mesmo. O resto do perfil está em [isolamento e segredos](isolamento-e-segredos.md).

### O que o app pode fazer

| Operação | Com rede | Sem rede | O app vê |
|---|---|---|---|
| Conectar ou enviar para este computador | sim | sim | |
| Conectar ou enviar para fora | sim | `ENETUNREACH` | Rede inalcançável |
| Ler ou escrever numa conexão que a rede levou | `ECONNABORTED` | `ECONNABORTED` | `SocketException: Software caused connection abort` |
| Procurar um nome | sim | `EAI_NODATA` | `UnknownHostException` |
| Criar socket de internet sem a permissão INTERNET | `EPERM` | `EPERM` | `SocketException` |
| Escutar, ou escolher a porta | `EACCES` | `EACCES` | `BindException` ou `SocketException` |

`localhost` e endereços em números são resolvidos sempre. Para saber se o nome é um número, a fachada chama o `getaddrinfo` do macOS com `AI_NUMERICHOST`, que não faz consulta, e só então aplica as regras. Um nome que não existe volta como `EAI_NODATA`, o código que o Android usa.

Quem abre o app escolhe o modo de rede ([`rede.rs`](../../crates/host/src/rede.rs)):

| Modo | Quem tem | O que alcança |
|---|---|---|
| `mac` | O app na janela do usuário | O que o Mac alcança |
| `nenhuma` (o padrão) | Janelas de teste, execução sem janela e programas soltos na VM | Este computador |
| `teste` | O teste que o pede | Este computador, por uma rede que cai e volta quando o teste manda |

Um teste não abre a janela do usuário, e por isso não sai do computador nem por esquecimento.

### A permissão INTERNET

O Runtime lê o manifesto antes de o código do app rodar. Sem a permissão, o processo fica sem sockets de internet até o fim, como o `zygote` (o processo do Android que cria os apps) faz ([`ProcessoDoApp.kt`](../../services/src/main/kotlin/apkruntime/servicos/ProcessoDoApp.kt)).

As bibliotecas nativas do APK não têm outro caminho. A camada que traduz as chamadas delas não oferece sockets, e uma biblioteca que os peça não carrega, com o nome do símbolo que falta ([bibliotecas nativas](bibliotecas-nativas.md)). Nenhuma das 31 bibliotecas do Orca Mobile os pede: a rede dele é a do OkHttp, em Java.

### Só saída, e o caso do UDP

O app não escuta, nem neste computador. A libc de fachada recusa, e o sandbox também.

O cliente de UDP do Java quebra essa regra na aparência. Antes de enviar, ele liga o socket a qualquer endereço e qualquer porta. O sandbox não distingue isso de uma escuta. A fachada responde que a ligação deu certo e não liga nada. O kernel escolhe a porta no primeiro envio, e até lá nada chega ao socket. O efeito colateral: o app que pergunta a porta antes de enviar lê 0.

## Um estado só para a libc e para o `connectivity`

Os dois precisam dizer a mesma coisa. Eles perguntam ao mesmo lugar, na **Camada de hospedeiro** (a única parte do Runtime que fala com o sistema da máquina).

```mermaid
flowchart TD
    mac["Monitor de caminho do macOS"] --> estado["Estado da rede em rede.rs"]
    kernel["Avisos de endereço do kernel (AF_ROUTE)"] --> estado
    estado --> libc["Libc de fachada: deixa ou recusa"]
    estado --> servico["Serviço connectivity: avisa o app"]
    estado --> corte["Encerra as conexões perdidas"]
```

O estado vem de `nw_path_monitor`, do Network.framework, a mesma resposta que um app do macOS recebe. Ele responde em cerca de 1 ms, funciona sob o perfil e só acorda o processo quando a rede muda. Para saber quando um endereço chega ou sai, o Runtime lê também um socket `AF_ROUTE` do kernel ([`rede/macos.rs`](../../crates/host/src/rede/macos.rs)).

O `connectivity` é um **Serviço falso**: um objeto do próprio processo que responde no lugar do serviço do sistema ([`ServicoDeConectividade.kt`](../../services/src/main/kotlin/apkruntime/servicos/ServicoDeConectividade.kt)). Ele traduz o que o Mac diz:

- **Transporte.** Wi-Fi, celular ou cabo, pela interface que o Mac prefere. Um túnel de VPN vira cabo.
- **VPN sob demanda.** Uma rede que só aparece ao conectar conta como rede. Recusar a conexão impediria a VPN de ligar.
- **Tarifada.** Quando o Mac trata a rede como cara.
- **Validada.** Quando o macOS diz que há rota. O Android faz uma conexão de teste, e o Runtime não faz conexão que o app não pediu.

Quem se registra com um `NetworkCallback` recebe os avisos na ordem do Android: rede disponível, mudança de capacidades, mudança de endereços, rede perdida. Há um número de versão por situação, para ninguém receber um aviso mais antigo que o que já viu. A transmissão antiga `CONNECTIVITY_ACTION` não é enviada. Métodos não atendidos falham pelo nome.

A rede continua a mesma enquanto a interface não muda e sobra algum endereço e algum roteador de antes. Caso contrário é outra, com outro número.

## A rede leva as conexões embora

Quando a rede cai, o Android encerra os sockets dela. O macOS os deixa meio abertos. Um WebSocket (uma conexão que fica aberta para mensagens nos dois sentidos) parado só descobriria no próximo envio, ou nunca. Só avisar o app não basta, porque o OkHttp e o React Native não fecham um WebSocket por causa de um aviso: eles contam com o erro que o Android dá.

A cada mudança, o Runtime encerra as conexões cujo endereço deste lado não está em nenhuma interface, ou era da rede que deu lugar a outra pela mesma interface. Sem rede nenhuma, encerra todas. A que passa por outra interface continua ([`rede/conexoes.rs`](../../crates/host/src/rede/conexoes.rs)).

Há três detalhes do macOS nesse trecho:

- **Um programa comum não consegue pôr um erro num socket.** O Runtime o fecha nos dois sentidos, o que acorda quem está esperando. Depois, a fachada troca o fim que o kernel relata por `ECONNABORTED`.
- **O socket não é reconhecido pelo descritor**, o número que o programa usa para ele, porque o próximo arquivo aberto pode receber o mesmo. O Runtime usa o número de geração que o kernel dá ao socket.
- **Os dois sentidos são fechados um de cada vez.** Se o outro lado já fechou o dele, o `SHUT_RDWR` do macOS falha na leitura e deixa a escrita aberta.

No teste com o servidor do Orca isolado, o terminal voltou a responder 1,8 s depois de a rede de teste cair e voltar ([medições](../medicoes/degrau-6.md)).

## Uma conexão fechada matava o app

Quem escreve numa conexão sem leitor recebe o erro `EPIPE` e, junto, o sinal `SIGPIPE`, cuja ação padrão encerra o processo. O ART (a máquina que executa o código do app) bloqueia o sinal nas threads dele. No Linux isso basta, porque o sinal vai à thread que escreveu. O macOS o manda ao processo, e qualquer outra thread, como a da janela, o recebe.

O app morria quando a rede ou o servidor encerrava uma conexão em uso. Agora o ART ignora `SIGPIPE` no macOS, e quem escreve recebe só o `EPIPE` ([patch 0087](../../patches/art/0087-escrita-em-conexao-fechada-no-macos.patch)).

## O texto do erro

A exceção de um canal do Java NIO saía com o nome reserva `NioSocketError`, no lugar de `Connection refused`. O ART só lia o texto do `strerror_r` do Linux e do Android, e o do macOS devolve um número e escreve num buffer ([patch 0085](../../patches/art/0085-texto-do-erro-de-sistema-no-macos.patch)).

## Texto claro

**Texto claro** é tráfego sem TLS, como `http://` e `ws://`. Quem decide se o app pode usá-lo é o framework, pela `networkSecurityConfig` e pelo manifesto. O Orca Mobile declara `usesCleartextTraffic` e usa `ws://`. Um app que não declara recebe a recusa do Android: o teste espera `UnknownServiceException` do OkHttp ([`teste_rede.py`](../../scripts/teste_rede.py)).

## As autoridades são as do macOS

O app confia em quem o Mac confia. O conjunto de autoridades que vem com o AOSP (o código aberto do Android) não entra no projeto ([ADR 0043](../adr/0043-autoridades-certificadoras-do-macos.md)).

A leitura precisa acontecer **antes do sandbox**, porque lá dentro o serviço de confiança do macOS é inalcançável. Quem abre o app lê a confiança pela interface pública do Security.framework e a escreve na **Instalação** (a cópia do APK e dos dados daquele app), numa pasta que o app só lê. Ela vai no formato do Android, e por isso o Conscrypt (o provedor de TLS do Android) e a `networkSecurityConfig` a usam sem saber da troca ([`certificados.rs`](../../crates/host/src/certificados.rs)).

| No Mac | No app |
|---|---|
| Raiz da Apple, ou autoridade instalada pelo administrador ou por perfil da empresa | Autoridade do sistema, que todo app aceita |
| Autoridade que só o usuário aceitou | Autoridade do usuário, que vale para o app que a pede |
| Certificado recusado | Recusado em qualquer ponto da cadeia, pela chave |
| Certificado de um servidor, aceito com "Confiar Sempre" | Não entra |
| Aceito só para um endereço, um app ou um uso | Não entra |

A quarta linha é a mais importante, e a primeira versão errava nela. Uma revisão do código achou que um certificado de servidor virava autoridade. No Mac, o certificado autoassinado de um servidor de desenvolvimento vale só para ele. No Android, tudo o que está nessas pastas assina qualquer nome: quem tivesse a chave daquele servidor passaria por qualquer site. Hoje só entra o certificado que se declara autoridade em `basicConstraints` e pode assinar certificados em `keyUsage`. As raízes da Apple entram sempre ([revisão](../../evidencias/degrau-6/relatorio-da-rede.md#revisão-da-rede-2026-12-23)).

Um servidor autoassinado que o Safari aceita, o app recusa. O caminho é instalar no Mac a autoridade que o assinou.

A confiança é lida a cada abertura, porque o macOS não avisa por interface pública que as raízes mudaram. O custo é de 0,12 a 0,14 s.

## A rede local

O macOS pergunta, por app, se ele pode falar com outros aparelhos da rede local. Pela nota técnica da Apple, falar com a internet ou com o próprio computador não pergunta. O Instalador dá a cada **Lançador** (o app fino do macOS que representa o app Android) um UUID de executável próprio e a frase que o macOS mostra. O executável é uma cópia do mesmo programa, e sem isso todos os apps levariam o mesmo UUID, que o macOS usa para lembrar a resposta ([ADR 0044](../adr/0044-rede-local-e-o-uuid-de-cada-lancador.md)).

O comportamento descrito vem da documentação da Apple e não foi provocado em teste.

## A página do WebView não tem rede

O motor de páginas, o Chromium embutido, não passa pela libc de fachada. A regra de rede do app não o alcança. Por isso a página só recebe o que o app serve por interceptação, e um resolvedor de nomes que não resolve nada barra o resto ([WebView sobre CEF](webview-sobre-cef.md)).

## Como testar sem internet

Nenhum teste automático sai do computador. Um [servidor local](../../scripts/servidor_de_teste.py) gera autoridades e certificados na hora, inclusive os errados, e o Runtime os recebe no lugar da confiança do Mac, sem tocar no Keychain. O app de teste [`hello-rede`](../../apps/hello-rede/AndroidManifest.xml) confere que cada falha chega com a exceção do Android. A forma geral está em [testar um Runtime](testar-um-runtime.md).

## Armadilhas

| Sintoma | Causa | Solução |
|---|---|---|
| Pedido saía pela rede com o app "sem rede" | Só o `connectivity` dizia que não havia rede | Regra na libc de fachada ([ADR 0039](../adr/0039-processo-sem-rede-na-libc-de-fachada.md)) |
| App morria quando o servidor fechava a conexão | `SIGPIPE` vai ao processo no macOS | [Patch 0087](../../patches/art/0087-escrita-em-conexao-fechada-no-macos.patch) |
| Conexão ficava aberta depois de a rede cair | O macOS não encerra o socket | O Runtime encerra e relata `ECONNABORTED` ([`conexoes.rs`](../../crates/host/src/rede/conexoes.rs)) |
| Leitura em socket aceito falha com `EAGAIN` | O socket aceito herda `O_NONBLOCK` | [Patch 0009](../../patches/libcore/0009-socket-aceito-sem-o-nonblock-no-macos.patch) |
| Certificado de um servidor valia para qualquer nome | Entrava como autoridade | Só entra quem pode assinar ([`certificados.rs`](../../crates/host/src/certificados.rs)) |
| VPN com túnel e Wi-Fi aparecia como Wi-Fi | A leitura não seguia a interface preferida | Vale a primeira interface ([`rede/macos.rs`](../../crates/host/src/rede/macos.rs)) |
| Ouvinte novo podia receber aviso antigo | Corrida no registro do `NetworkCallback` | Versão por situação ([`ServicoDeConectividade.kt`](../../services/src/main/kotlin/apkruntime/servicos/ServicoDeConectividade.kt)) |

## Números medidos

Medidos no MacBook do projeto (10 núcleos, arm64), em 2026-12-23, com outros trabalhos na máquina.

| O que | Valor | Onde foi medido |
|---|---|---|
| CPU parada por 60 s com um WebSocket com TLS aberto | 4 ms | [Degrau 6](../medicoes/degrau-6.md) |
| Abertura de um programa curto com a confiança do Mac, mediana de 9 | 0,69 s | [Degrau 6](../medicoes/degrau-6.md) |
| A mesma, sem ler a confiança | 0,56 s | [Degrau 6](../medicoes/degrau-6.md) |
| Primeira escrita de 161 autoridades | 48 ms | [evidência](../../evidencias/degrau-6/medicoes-da-rede.txt) |
| Conferir que nada mudou | 5 a 19 ms | [evidência](../../evidencias/degrau-6/medicoes-da-rede.txt) |
| Terminal de volta depois de a rede cair ou mudar | 1,8 s | [Degrau 6](../medicoes/degrau-6.md) |

## Sem resposta ainda

- Internet de verdade, DNS público sob o sandbox e queda real da rede não têm teste automático. O [roteiro manual](../roadmap/degrau-6-conferencia-manual-da-rede.md) existe. O dono do projeto pareou o App âncora pela rede local, sem esses passos ([Degrau 6](../roadmap/degrau-6-primeira-entrega.md#metas)).
- O sono do Mac e uma VPN ligada não foram conferidos.
- Com a assinatura local, sem certificado da Apple, não se sabe se o macOS lembra a resposta ao aviso de rede local.
- Proxy do macOS, servidores de DNS e rotas não chegam ao app.
- Outro programa do mesmo usuário pode trocar a lista de autoridades com o app aberto. O sandbox protege contra o app, e não contra os outros programas.
- Com o processo em prioridade de fundo, o macOS respondeu com erro à leitura da confiança, e o app não abriu ([relatório](../../evidencias/degrau-6/relatorio-do-pareamento.md#visto-de-passagem)).

## Onde ler mais

- [Degrau 6](../roadmap/degrau-6-primeira-entrega.md): metas da primeira entrega.
- [ADR 0042](../adr/0042-rede-do-app-pela-libc-de-fachada-e-pelo-estado-do-mac.md): a rede do app.
- [ADR 0043](../adr/0043-autoridades-certificadoras-do-macos.md): as autoridades.
- [ADR 0044](../adr/0044-rede-local-e-o-uuid-de-cada-lancador.md): a rede local.
- [`rede.rs`](../../crates/host/src/rede.rs) e [`exportacoes_da_rede.rs`](../../crates/host/src/exportacoes_da_rede.rs): o código.
- [`teste_rede.py`](../../scripts/teste_rede.py): os casos cobertos.
