---
status: accepted
---

# O endereço da web abre no navegador do Mac por um processo fora do sandbox do app

Um app que abre um endereço http ou https abre o navegador padrão do Mac. Quem fala com o macOS é um processo pequeno do Runtime, `acompanhante`, criado pelo Lançador antes de o sandbox do app valer. O perfil do [ADR 0029](0029-sandbox-por-perfil-proprio-na-inicializacao.md) não muda. Aceito pelo dono do projeto em 2026-12-24; proposto em 2026-12-23, na [primeira entrega](../roadmap/degrau-6-primeira-entrega.md).

## Por que não pelo processo do app

- **[F]** A permissão que o macOS pede para abrir um endereço é `lsopen`. Nos perfis de `/System/Library/Sandbox/Profiles` ela aparece sempre sem filtro: não há como a dar só para http e https.
- **[I]** Com ela, o app abriria também arquivos e programas. Ele escreve na própria pasta de dados: poderia gravar um programa ali e pedir ao macOS que o abrisse, fora do sandbox.

## Como funciona

O processo recebe endereços por um pipe, um por linha, e nada responde. O código nativo do app escreve nesse pipe sem passar por regra nenhuma do Runtime, então tudo é conferido do lado de fora, com o que o macOS diz.

- **O endereço** é http ou https, sem usuário nem senha, e de um servidor público. Ficam de fora este Mac (inclusive pelo endereço público dele), `localhost`, `.local`, nome sem ponto e as redes privadas, em qualquer forma que um navegador aceite: `127.1`, `0x7f000001`, IPv6 que leva a um IPv4. O que se confere e o que se abre é o endereço como o macOS o leu.
- **O app** é o que está em primeiro plano.
- **O usuário** agiu no app há menos de 2 segundos: um clique que caiu numa janela dele, ou uma tecla apertada com ele já na frente. O clique no Dock e o Comando+Tab que trouxeram o app não contam, e sair da frente apaga o que ele tinha feito antes.
- **Uma ação abre um endereço só.** Um pedido recusado atrasa o próximo em 100 ms, e nenhum pedido cria outro processo.
- **Quem abre é o navegador padrão,** dito pelo nome ao macOS: um app do Mac que diga cuidar daquele site não o recebe.
- **O processo termina com o app,** avisado pelo macOS, mesmo que um filho do app continue com o pipe aberto. Só age enquanto o app for o pai dele: o número do app não passa para outro processo sem que isso mude.
- **A mesma regra no app,** com o que a janela dele recebeu, vem antes, e é dela que sai a resposta que o app vê.
- **O que o app vê.** `resolveIntent` devolve uma Activity de outro pacote, `apkruntime.navegador`. `startActivity` devolve sucesso. Sem o app na frente ou sem ação do usuário, nada abre e o app não recebe erro, como quando o Android barra uma Activity em segundo plano. Para um endereço que não passa, para outro esquema, como `orca://` e `file:`, e para uma intenção que pede outro app, ele recebe `ActivityNotFoundException`.
- **Nos testes** nada abre. Com a janela de teste ou sem janela, o processo não é criado, e o último endereço fica guardado para o teste ler. A regra (`crates/host/src/navegador/regra.rs`) não fala com o macOS e é testada com instantes inventados.

## O que isto dá a um app hostil

- **Abrir uma página que o usuário não pediu,** pegando carona num clique ou numa tecla dentro dele. É o que o Android também deixa um app em primeiro plano fazer.
- **Isso é mais do que o app já podia com a própria rede:** o navegador leva os cookies do usuário. Uma página aberta assim é um pedido GET com a sessão dele naquele site, que a regra não distingue de um link legítimo.
- **A regra confere o endereço pedido, e não aonde ele leva.** Um servidor público pode redirecionar para `127.0.0.1`, e um nome público pode apontar para um número privado. Dali em diante, o que protege é o navegador.
- **Uma tecla conta pelo app que está na frente,** e não pela janela que a recebeu, o que o macOS só diria com a permissão de acessibilidade. O que o usuário digita no Spotlight, por cima do app, conta como dele.
- **O app pode pôr uma janela dele debaixo do ponteiro,** e o clique cai nela de verdade.

## Considered Options

- **Processo fora do sandbox, só para endereços da web (escolhida).**
- **`lsopen` no perfil do app:** recusada, pelo que está acima.
- **O `open` do macOS chamado pelo app:** recusada. O perfil só deixa executar o que é do Runtime e do Lançador, e o processo filho herdaria o sandbox, sem `lsopen`.
- **Perguntar ao macOS só há quanto tempo foi o último clique:** recusada. Vale para qualquer clique da sessão, inclusive o do Dock.
- **Perguntar ao usuário a cada endereço:** recusada por ora. Fecharia a carona no clique, com um diálogo a cada link.

## Consequences

- Cada app aberto tem um processo a mais, parado à espera, com 6,7 MB (medido em 2026-12-23). Ele acorda a cada clique do usuário em qualquer app, para saber se caiu numa janela do seu, e só guarda o instante dos que caíram. A escuta de cliques não pede permissão no macOS.
- O app aberto pelo `executar` do pacote, sem o Lançador, não abre o navegador.
