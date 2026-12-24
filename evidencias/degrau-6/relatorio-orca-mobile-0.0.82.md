# O Orca Mobile 0.0.82 no Runtime

Feito em 2026-12-24, na passada com a versão mais recente que a meta D6.12 pede. A 0.0.78 continua sendo a referência do projeto.

**Resultado: a 0.0.82 roda no Runtime sem mudança para ela.** Duas chamadas do Android que ela faz a mais respondiam como não atendidas, e foram implementadas como o Android as faz.

## O que foi conferido

| Conferência | Resultado |
|---|---|
| O APK do release `android-v0.0.82`, de 2026-12-22, pelo SHA-256 publicado ao lado dele | Igual; registrado em `fontes.json` |
| Símbolos importados e pontos de chamada das 31 bibliotecas arm64 (`listar-simbolos-do-orca`) | Idênticos aos da 0.0.78: nada novo a pedir ao loader e aos shims |
| As 31 bibliotecas carregadas, com o `JNI_OnLoad` de cada uma (`teste_bibliotecas_do_orca.py`) | Passa nas duas versões |
| O roteiro do Degrau 5, sem pareamento, sem janela e na janela de teste | Passa nas duas versões |
| O pareamento e o terminal (`pareamento.py`) | Passa |
| Pareado na 0.0.78, atualizado para a 0.0.82 com `apk-runtime atualizar` | Abre pareado, na mesma sessão de terminal, e o roteiro do terminal passa de novo |
| Serviços pedidos e não registrados | Os mesmos nas duas versões |

O pareamento é sempre contra o servidor de teste isolado, e nenhum teste fala com a internet.

## O que mudou, faltou ou quebrou

| O quê | De quem é | O que foi feito |
|---|---|---|
| O app passou a guardar relatórios de queda (`orca-crash-capture`). Ele chama `ActivityManager.setProcessStateSummary` e `getHistoricalProcessExitReasons`, que o Runtime não atendia | Runtime | Implementadas para qualquer app. O Runtime não guarda como os processos terminaram, e a lista de saídas é vazia, como num aparelho em que o app nunca fechou. O resumo é aceito até 128 bytes, e recusado acima disso, como no Android |
| Nova barra de abas: Feed, Bots, Sessions (era Agents), Activity e More. Usage e Automations passaram para a gaveta de More | App | O roteiro tem as abas de cada versão |
| Em Bots, sem computador pareado, o texto passou de "No bots yet", que a 0.0.78 desenhava com altura zero, para "Bots on your phone", visível | App | O roteiro espera o texto de cada versão |
| Settings tem uma página nova, Hosts, no topo. Na janela de 640 pontos, About fica abaixo do fundo da lista | App | O roteiro abre Hosts e rola até o item |
| A tela inicial tem outra barra de abas | App | Imagens de referência próprias, em `tests/degrau-5-orca-tela-inicial/referencias/0.0.82/` |
| React Native 0.88.2 (era 0.88.1) e Expo 58.1.3 (era 58.0.22) | App | Nada a mudar |

As imagens de referência da 0.0.82 são do próprio Runtime, vistas uma a uma. Elas pegam uma mudança no desenho, e não provam que um telefone desenha igual.

## O que ficou de fora

- **Entrar com a conta do Orca.** A 0.0.82 tem as telas, e só as mostra com o recurso ligado, o que não acontece sem rede. Precisa da internet, e nenhum teste a usa.
- **Tasks e Artifacts**, na gaveta de More: só abrem com um computador pareado que as ofereça.
- **O relatório de uma queda de verdade.** O teste prova as respostas do Runtime, e não o envio, que o app só faz com a permissão do usuário.

## Um defeito do teste, achado no caminho

O roteiro do Degrau 5 esperava 500 ms sem nenhum quadro antes de seguir. Com um campo de texto em foco, o cursor do Android pisca a cada 500 ms, e cada piscada é um quadro. Numa rodada, com a máquina ocupada, a espera nunca acabou. Ela passou a ser de 400 ms.
