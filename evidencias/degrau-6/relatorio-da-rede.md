# Frente Rede, Degrau 6 (D6.1 e D6.2): relatório

A pilha única está em `main`, em 1d01f88, com a verificação completa verde (16h54 a 17h07, 323 testes de scripts). A saída está em `evidencias/degrau-6/pilha-unica-verificacao-local.log`. Nenhum commit mudou de hash ao entrar.

## Metas e commits

- **D6.1, pronta com o `hello-rede`.** HTTPS e WebSocket, com e sem TLS, pelo `HttpsURLConnection` e pelo OkHttp 4.9.2, a versão do Orca Mobile, contra um servidor local com certificados feitos na hora e sob o sandbox. Cada erro chega com a exceção do Android. Commit 3b4a1ed.
- **D6.2, pronta com o `hello-rede`.** O `connectivity` responde pelo monitor de rede do macOS e avisa cada mudança. Nos testes, a rede cai e volta por ordem deles. Mesmo commit.
- **UUID por Lançador e a frase da rede local**: 762f535. **Medições**: 069c085.
- **Pilha única**: Orca Mobile, WebView e React Native até 2ec45e4, mais o relatório da WebView, o cofre de chaves (Produto) e a rede. Correções da junção: 17c9fc2, 16d87ee e 2ed44da.

## Decisões

- ADR 0042: a rede do app passa pela libc de fachada. Há três modos: nenhuma (o padrão), a de teste (só loopback) e a do Mac (só na janela do usuário). A permissão INTERNET é conferida e o app não escuta em porta nenhuma. Substitui o ADR 0039.
- ADR 0043: as autoridades são as do macOS, lidas antes do sandbox. A de administrador vale e a recusada pelo usuário continua recusada. O `networkSecurityConfig` do app é respeitado.
- ADR 0044: cada Lançador tem o próprio LC_UUID, porque o macOS identifica o programa por ele na permissão de rede local.
- Os três ADRs estão como `proposed`.
- O chaveiro dos testes nasce sem tranca automática, e os comandos `security` dos testes em Python falham se ele estiver trancado. No teste em Rust do instalador, só a tranca automática saiu.

## Medições

| Medida | Resultado |
|---|---|
| CPU parado por 60 s, com um WebSocket com TLS aberto | 4 ms |
| Abertura com a confiança do Mac | 685 ms, mediana de 9 |
| Abertura sem ler a confiança do Mac | 564 ms, mediana de 9 |
| Resposta do macOS sobre a confiança | 106 a 140 ms |

Foram feitas antes da pilha única, com outras frentes usando a máquina, e não repetidas nela. A evidência cita o commit 0277018, que os rebases reescreveram.

## Não verificado

- Internet de verdade, DNS público sob o sandbox, queda real da rede e o pedido de rede local do macOS. Os testes só alcançam o loopback. O roteiro manual está em `docs/roadmap/degrau-6-conferencia-manual-da-rede.md`.
- `teste_webview.WebView.test_janela_nativa_apis` falhou 1 vez em 34 antes da integração e passou nela (`canGoForward` depois de voltar). A causa não foi achada; pedi à frente WebView.

## O que o pareamento precisa saber

- O Orca Mobile aberto pelo usuário tem rede agora e consulta `api.github.com`.
- `ws://` sem TLS funciona se a configuração do app deixar.
- Parear com este mesmo Mac não deve abrir o pedido de rede local, porque o endereço próprio sai pelo loopback. É análise da TN3179, não medição.
- Sem rota padrão, nem a rede local é alcançada.
- O app não escuta: um pareamento em que ele seja o servidor não funciona.
- Proxy do Mac, DNS do `LinkProperties` e o aviso `CONNECTIVITY_ACTION` não são entregues ao app.
- A identidade do Lançador mudou uma vez, antes de existir chave de cofre real.

## Revisão da rede (2026-12-23)

Revisão independente, só por leitura do código, de 999bb95 e anteriores. Cada ponto que se sustentou tem um teste, e cada teste foi visto falhar com a regra desfeita.

| Ponto | Sustenta-se? | O que mudou |
|---|---|---|
| 1. Certificado de servidor vira autoridade | Sim | Só entra quem diz ser autoridade e pode assinar. O autoassinado aceito no Mac fica de fora, porque o Android não tem como limitá-lo a um nome (ADR 0043) |
| 2. Conexão morta não é derrubada | Sim | O endereço e o roteador fazem parte da rede, `onLinkPropertiesChanged` é enviado, e a conexão de um endereço que sumiu acaba com `ECONNABORTED` (ADR 0042) |
| 3. VPN invisível | Em parte | Um caminho só por túnel já aparecia. O que lista o túnel e o Wi-Fi juntos era lido como Wi-Fi; agora vale a interface preferida. Falta conferir com uma VPN ligada: a deste Mac estava desligada |
| 4. O macOS traz as autoridades do perfil da empresa? | **Sim** | Nada a mudar |
| 5. Socket conectado envia sem rede | Sim | Resolvido com o 2: sem rede, as conexões acabam |
| 6. VPN sob demanda | Sim | Conta como rede |
| 7. Corrida ao registrar um `NetworkCallback` | Sim | Quem já viu uma situação não recebe outra mais antiga |
| 8. A lista de autoridades trocada com o app aberto | Sim, e não se fecha | Quem escreve na Instalação também troca o APK. Registrado como limite no ADR 0043 |

Testes que faltavam: a queda corta o tráfego, `close` de outra thread acorda a leitura com `SocketException: Socket closed`, 200 reconexões sem descritor sobrando, e o destino de fora testado em qualquer Mac, com ou sem rede.

**Um defeito que a revisão não tinha:** o app morria com `SIGPIPE` ao escrever numa conexão já encerrada. O ART bloqueia o sinal nas threads dele, e o macOS o entrega a qualquer outra. Valia também para um servidor que fechasse a conexão na hora errada. Consertado em `patches/art/0087`.

**O que não foi provado:** a troca de rede e o sono de verdade. O teste troca o endereço da rede de teste, e o terminal volta em 1,8 s. Que o kernel avisa de um endereço que muda, dentro do sandbox, está provado só até o canal: o teste recebe por ele a resposta a uma pergunta, porque mudar um endereço pede administrador. Os passos com o Mac de verdade estão na conferência manual do pareamento.
