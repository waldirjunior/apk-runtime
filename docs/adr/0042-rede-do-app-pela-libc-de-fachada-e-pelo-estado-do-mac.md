---
status: accepted
---

# A rede do app abre na libc de fachada, com o mesmo estado que o `connectivity` responde

O app aberto pelo usuário tem a rede do Mac, só de saída. A libc de fachada ([ADR 0012](0012-caminhos-do-android-no-processo-inteiro.md)), por onde passa todo o código do Android no processo, e o serviço `connectivity` consultam o mesmo estado, na camada de hospedeiro (`crates/host/src/rede.rs`): quando o Mac fica sem rede, o app é avisado, as conexões abertas acabam e nada mais sai. Toma o lugar do [ADR 0039](0039-processo-sem-rede-na-libc-de-fachada.md), que deixava o processo sem rede até aqui. Aceito pelo dono do projeto em 2026-12-24; proposto em 2026-12-23, nas metas D6.1 e D6.2 do [Degrau 6](../roadmap/degrau-6-primeira-entrega.md).

## Como funciona

**A rede é uma opção do lançamento**, uma linha da configuração da fachada:

| Rede | Quem tem | O que alcança |
|---|---|---|
| `mac` | O app na janela do usuário | O que o Mac alcança |
| `nenhuma`, o padrão | Todo o resto: as janelas de teste, sem janela e os programas da VM | Este computador |
| `teste` (`--rede-de-teste`) | O teste que a pede | Este computador, por uma rede que cai, volta e muda de endereço quando o teste manda; com ela caída, nem este computador |

Um teste não abre a janela do usuário, e por isso não sai do computador nem por esquecimento.

**O que a libc de fachada deixa:**

| Operação | Com rede | Sem rede | O app vê |
|---|---|---|---|
| Conectar ou enviar para este computador | sim | sim | |
| Conectar ou enviar para fora | sim | `ENETUNREACH` | A rede é inalcançável |
| Ler ou escrever numa conexão que a rede levou embora | `ECONNABORTED` | `ECONNABORTED` | `SocketException: Software caused connection abort` |
| Procurar um nome | sim; o que não existe, `EAI_NODATA` | `EAI_NODATA` | `UnknownHostException` |
| Criar um socket de internet sem a permissão INTERNET | `EPERM` | `EPERM` | `SocketException`, e `SecurityException` ao procurar um nome |
| Escutar, ou escolher a porta | `EACCES` | `EACCES` | `BindException` ou `SocketException` |

- **A permissão INTERNET** é lida do manifesto antes de o código do app rodar, e o processo fica sem sockets até o fim, como o zygote do Android faz.
- **Só saída.** Nenhum app da Escada precisou escutar, nem neste computador: a libc de fachada recusa, e o sandbox ([ADR 0029](0029-sandbox-por-perfil-proprio-na-inicializacao.md)) também, sem mudança no perfil. Um programa da VM que não é de um app, como os do Degrau 0, liga e escuta em `127.0.0.1`, e em mais nenhum endereço.
- **O cliente de UDP** do Java liga a qualquer endereço e qualquer porta antes de enviar. O sandbox não sabe distinguir isso de uma escuta. A libc de fachada responde que sim e não liga: o kernel dá a porta no primeiro envio, e até lá nada chega ao socket. O app que pergunta a porta antes de enviar lê 0.
- **As bibliotecas do APK** continuam sem sockets: os shims não os oferecem, e a que os pedir não carrega, com o nome do símbolo. Nenhuma das 31 do Orca Mobile pede; a rede dele é a do OkHttp, em Java.

**O estado do Mac** vem do monitor de caminho do Network.framework, a mesma resposta que um app do macOS recebe. Ele responde em cerca de 1 ms, funciona sob o perfil atual e só acorda o processo quando a rede muda. Os endereços vêm do kernel, que avisa por um socket `AF_ROUTE`, já permitido pelo perfil, quando um chega ou sai. O `connectivity` traduz:

- **Por onde passa:** Wi-Fi, celular ou cabo, pela interface que o Mac prefere. O que ele não diz o que é, como o túnel de uma VPN, vira cabo. Uma VPN ligada fica na frente do Wi-Fi que ela usa, e ligar ou desligar é trocar de rede. Isso é o que a interface do macOS documenta e o que um caminho por túnel respondeu; com uma VPN ligada, ainda não foi conferido.
- **Há rede** também quando ela só aparece ao conectar, como a VPN sob demanda (`satisfiable`): quem recusasse a conexão impediria a VPN de ligar.
- **Tarifada** quando o Mac a trata como cara.
- **Qual rede é:** a mesma enquanto a interface não muda e sobra algum endereço e algum roteador de antes. Outro Wi-Fi pela mesma `en0`, ou outro endereço depois de o Mac dormir, é outra rede, com outro número. Um endereço IPv6 temporário que se renova é a mesma, com `onLinkPropertiesChanged`.

Quem se registra recebe os avisos na ordem do Android, e nunca um mais antigo que o que já viu.

**As conexões que a rede leva embora** (`crates/host/src/rede/conexoes.rs`). O Android encerra os sockets da rede que caiu e os do endereço que deixou de existir. O macOS os deixa meio abertos, e um WebSocket parado só saberia disso no próximo envio. A cada mudança, o Runtime encerra as conexões cujo endereço deste lado:

- não está mais em nenhuma interface;
- era da rede que deu lugar a outra pela mesma interface;
- ou qualquer uma que saia do computador, se não há mais rede.

A que passa por outra interface continua. Um programa comum não pode dar um erro a um socket no macOS: ele é fechado nos dois sentidos, o que acorda quem espera, e a libc de fachada põe `ECONNABORTED` no lugar do fim que o kernel passa a dizer. O socket é reconhecido pelo número de geração do kernel, e não pelo descritor, que é reusado.

**A `networkSecurityConfig` e o texto claro** são do framework, que lê o manifesto e responde ao OkHttp e ao `HttpsURLConnection`. O Runtime não acrescenta nem tira nada: o app que declara `usesCleartextTraffic`, como o Orca Mobile, usa `ws://`; o que não declara recebe a recusa do Android.

## Considered Options

- **Uma regra de rede por modo no sandbox:** recusada. O filtro `localhost` do perfil não aceita `::ffff:127.0.0.1`, a forma em que o Java do Android conecta, e os testes perderiam o loopback.
- **Deixar a queda da rede só com o kernel:** recusada. Uma rota que sobra, como a de uma máquina virtual, seria alcançada com o `connectivity` dizendo que não há rede.
- **Só avisar o app, sem encerrar as conexões:** recusada. O OkHttp e o React Native não fecham um WebSocket por causa de um aviso: contam com o erro que o Android dá.
- **Recusar cada envio enquanto não há rede:** recusada. Custaria uma consulta por envio, e a leitura continuaria esperando.
- **Eventos do kernel (`SYSPROTO_EVENT`) para os endereços:** recusados. Pediriam uma regra nova no sandbox. O `AF_ROUTE` traz mais avisos, mas neste Mac acorda o processo menos de três vezes por minuto ([medições](../medicoes/degrau-6.md)).
- **`SCNetworkReachability` ou o `configd`:** recusados. O primeiro é obsoleto, e os dois pediriam refazer a conta que o monitor já faz.

## Consequences

- **Sem rota de saída, a rede local também não é alcançada:** só este computador. É o que um Android sem rede faz.
- **A rede é dada como validada** quando o macOS diz que há rota. O Android faz uma conexão de teste; o Runtime não faz conexão que o app não pediu.
- **Duas redes iguais não se distinguem:** outro Wi-Fi com o mesmo endereço e o mesmo roteador só é outra rede se o Mac passar por um instante sem nenhuma, o que acontece ao trocar.
- **Uma VPN que só leva parte do tráfego** não é a rede preferida e não aparece para o app. As conexões que passavam por ela acabam quando o endereço dela some.
- **O que o Mac tem e o app não vê:** proxy configurado no macOS, servidores de DNS e rotas em `LinkProperties`, nome da rede Wi-Fi. A transmissão antiga `CONNECTIVITY_ACTION` não é enviada; só os `NetworkCallback` recebem aviso.
- **O motor das páginas** ([ADR 0022](0022-motor-das-paginas-no-processo-do-app.md)) não passa pela libc de fachada. Hoje nada da página vai à rede; quem abrir isso precisa consultar o mesmo estado.
