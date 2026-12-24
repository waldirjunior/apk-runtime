---
status: superseded by ADR-0042
---

# O processo não tem rede, e quem garante é a libc de fachada

Até o Degrau 6, o Runtime não tem rede: nome de fora não é consultado, e endereço de fora é inalcançável. A regra fica na libc de fachada ([ADR 0012](0012-caminhos-do-android-no-processo-inteiro.md)), por onde passa todo o código do Android no processo, e não só na resposta do serviço `connectivity`. Proposto em 2026-12-23, na meta D5.7 do [Degrau 5](../roadmap/degrau-5-orca-tela-inicial.md).

## Por que

O serviço `connectivity` já dizia ao app que não há rede, mas isso é só informação. O Orca Mobile não a consulta antes de procurar versão nova em `api.github.com`, e o pedido saía pela rede do Mac. Um aparelho sem rede não deixa sair nada, qualquer que seja o caminho do app.

## Como funciona

- **Nome:** `localhost` e endereço em números são resolvidos. Outro nome volta com `EAI_NODATA`, que o Java mostra como `UnknownHostException`.
- **Destino:** `connect`, `sendto` e `sendmsg` para fora do computador falham com `ENETUNREACH`.
- **Este computador:** loopback e socket local continuam valendo.
- **As bibliotecas do APK** não têm outro caminho: os shims não oferecem `socket` nem `getaddrinfo`, e a biblioteca que os pedir não carrega.

`scripts/teste_libc_de_fachada.py` impede que uma imagem do build chame essas funções direto do sistema.

## Considered Options

- **Só o serviço `connectivity`:** recusada; é o defeito acima.
- **O sandbox do macOS:** recusada para isto. Ele devolve `EPERM`, que o Android traduz como falta da permissão INTERNET: o app recebe `SecurityException` e encerra.

## Consequences

- A D6.1 abre a rede em `crates/host/src/exportacoes_da_rede.rs`, junto com o `connectivity`, para que os dois digam a mesma coisa.
- A permissão INTERNET ainda não é conferida. Quem abrir a rede precisa conferi-la nesse ponto.
