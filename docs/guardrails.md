# Guardrails

Regras que nenhum trabalho pode quebrar, seja de pessoa ou de agente. Cada regra diz como é verificada. **Automática** quer dizer barrada pela verificação local ou pelo gancho de commit, montados na [preparação](roadmap/preparacao.md). **Revisão** quer dizer conferida por quem aprova a mudança.

Um goal que só consegue terminar quebrando uma regra daqui para e reporta. Mudar este arquivo exige aprovação do dono do projeto.

## G1. Licenças

| Regra | Verificação |
|---|---|
| Só entra código sob Apache-2.0, BSD, MIT, ISC, zlib, Unicode-3.0 ou domínio público, mais as licenças aceitas por projeto na lista abaixo (pilha gráfica). GPL, AGPL, LGPL e código sem licença declarada ficam fora, com duas exceções: a GPLv2 com Classpath Exception do `libcore/ojluni` ([ADR 0002](adr/0002-zero-gpl-no-runtime.md)) e do `art/openjdkjvm`, e as partes LGPL e MPL dentro do pacote oficial do CEF (abaixo). | **Automática:** varredura de licenças das dependências; falha em licença fora da lista. A verificação completa confere também a licença de cada arquivo que o build compilou (`scripts/licencas_do_build.py`). |
| Todo código importado fica em `third_party/` com origem, commit e licença registrados em `THIRD_PARTY.md`. | **Automática:** falha se houver pasta em `third_party/` sem entrada. |
| Nunca copiar nem adaptar código de ATL, WineDroid, Waydroid, Anzu, Mac.apk, `bionic_translation`, libhybris, `libhoudini` ou `libndk_translation`. Servem só como leitura. | **Revisão**, com declaração de origem em toda mudança que importa código. |
| Dados embarcados (fontes, certificados raiz, dados do ICU, fuso horário) só entram com licença registrada em `THIRD_PARTY.md`. | **Automática**, mesma verificação. |
| Binários pré-compilados usados no desenvolvimento (framework Android, CEF) têm origem, SHA-256 e termos de uso registrados, com a indicação de se podem ser redistribuídos. | **Automática:** falha se houver binário em `fontes/` sem registro, ou com GPL, LGPL ou MPL na licença, menos o pacote do CEF, conferido pelo nome e pelo SHA-256. |

Decisões do portão P1, tomadas pelo dono do projeto em 2026-12-18:

- **libcore:** o `libcore/ojluni` (GPLv2 com Classpath Exception) entra como exceção à regra de zero GPL, inclusive com patches nossos, nos termos do [ADR 0002](adr/0002-zero-gpl-no-runtime.md). Os patches ficam em `patches/libcore/`; só ali, e só em diff sobre arquivo do `ojluni`, o cabeçalho da GPLv2 com Classpath Exception é aceito pela verificação. O texto dessa licença acompanha os patches em `patches/libcore/LICENSE`, e é aceito só nesse caminho e com o SHA-256 registrado em `scripts/guardrails.py` (2026-12-24). O produto oferece o fonte dessa biblioteca.
- **Unicode-3.0:** aceita, para os dados do ICU e para dependências que a declaram.
- **Fontes e certificados:** só a Roboto é embarcada. As fontes de reserva e os certificados raiz são os do sistema hospedeiro. O conjunto de certificados do AOSP e as fontes Noto não entram.
- **Framework pré-compilado:** o `android-all` do Robolectric serve para desenvolver; nada do pacote é redistribuído até decisão explícita ([ADR 0006](adr/0006-origem-do-framework.md)). A decisão veio em 2026-12-29: o que o Runtime leva dele pode ir no primeiro download, com o resultado da [conferência](pesquisa/licencas-do-pacote-resumo.md).

Decisão do dono do projeto em 2026-12-19, no Degrau B, para a pilha gráfica (`libhwui` com Skia em CPU). Cada licença vale só para o projeto citado; outra dependência sob a mesma licença pede nova decisão:

- **FreeType:** sob a FreeType License (FTL), nunca sob a alternativa GPLv2. O produto cita o FreeType Project na documentação, como a FTL exige.
- **libpng:** sob a licença do libpng.
- **libjpeg-turbo:** sob a licença do IJG, com as partes BSD e zlib do projeto.
- **Roboto:** os arquivos da fonte que não estiverem sob Apache-2.0 entram sob a SIL Open Font License (OFL), se for preciso.
- **Fora de vez:** o DNG SDK da Adobe (`dng_sdk`) e o `piex`, que só servem para fotos RAW.

Decisão do dono do projeto em 2026-12-22, no Degrau 4: **CEF**. O pacote oficial do CEF, sem alteração e como biblioteca separada, pode ser redistribuído com as licenças que o `CREDITS.html` dele lista, inclusive LGPL e MPL. A exceção vale só para esse pacote; nada sob essas licenças entra no nosso código nem em outra dependência. O produto mostra os avisos do CEF e do Chromium, oferece o fonte de cada versão distribuída, com cópia nossa, permite trocar a biblioteca e não proíbe modificá-la.

Decisões do dono do projeto em 2026-12-24, depois da varredura de tudo o que o build compila:

- **Motor Java:** a exceção da GPLv2 com Classpath Exception vale para o `libcore/ojluni` e para o `art/openjdkjvm`, e só para eles. O texto é o de `patches/libcore/LICENSE`, e o produto oferece o fonte dos dois.
- **W3C:** a licença de software da W3C (2002) é aceita só para o `org.w3c.dom` do `libcore` e para o `external/apache-xml`. O texto fica em `third_party/w3c/LICENSE` e acompanha o produto.

Decisões do dono do projeto em 2026-12-29, depois da [conferência do que vai no download](pesquisa/licencas-do-pacote-resumo.md). Cada licença vale só para o que está citado:

- **Kotlin:** a licença da Boost (BSL-1.0) é aceita só para o `kotlin-stdlib` que vai no `servicos.jar`, por causa do `kotlin.math`. O texto acompanha o produto.
- **Dicionário de japonês do ICU:** os termos do IPADIC (`NAIST-2003`) são aceitos só para os dados do ICU. O aviso acompanha o produto.
- **CEF:** tirar os idiomas e o Vulkan por software do pacote oficial, e assinar de novo, cabe em "sem alteração". A biblioteca do Chromium continua a oficial.

## G2. Um repositório oficial, e o resto nesta máquina

| Regra | Verificação |
|---|---|
| O repositório oficial é o do GitHub ([ADR 0048](adr/0048-projeto-aberto-sob-a-mpl.md)). O clone de quem mantém o projeto só tem esse remoto. | **Automática:** falha se outro remoto estiver configurado no clone que tem `apkruntime.conta` na configuração local do git. |
| Downloads vêm só de fontes oficiais (AOSP, repositórios públicos dos projetos usados, distribuição oficial do CEF, release oficial do Orca Mobile), fixados por tag, commit ou SHA-256. | **Automática:** o script de download confere o que baixou. |
| Tudo que é baixado ou gerado fica em pastas do projeto fora do versionamento, apagáveis de uma vez. Fora da pasta do projeto, só as ferramentas listadas na preparação. | **Revisão**; a verificação local lista o que existe. |
| Nenhuma instalação com privilégio de administrador sem o dono do projeto autorizar aquela instalação. | **Revisão**. |
| Nenhum gasto é contratado sem estimativa apresentada e ok do dono do projeto. | **Revisão**. |

## G3. Não deixar o MacBook lento

Vale para o desenvolvimento. O desempenho do Runtime em si está em G8.

| Regra | Verificação |
|---|---|
| Builds e testes usam no máximo 6 dos 10 núcleos na média da execução e rodam com prioridade baixa. Picos curtos de até 7 núcleos são tolerados. | **Automática:** os scripts de build fixam o limite; a verificação local falha se um script não passar por eles. |
| Um trabalho pesado por vez. Dois agentes não compilam ao mesmo tempo. | **Revisão**. |
| Nada fica rodando depois que um build ou teste termina: nenhum daemon, servidor ou processo do Runtime. | **Automática:** a verificação local confere processos residuais ao terminar. |
| O projeto inteiro, somando fontes baixados, ferramentas próprias e saída de build, fica abaixo de 40 GB. | **Automática:** relatório de disco; falha acima do teto. |
| Nenhuma árvore completa do AOSP, emulador ou máquina virtual é baixado ou executado. | **Revisão**. |

## G4. APKs e dados de terceiros

| Regra | Verificação |
|---|---|
| Nenhum APK de terceiro é versionado. | **Automática:** falha se houver `.apk` versionado. |
| Os apps de teste dos Degraus 1 a 4 são compilados a partir do fonte em `apps/`. | **Automática**. |
| O APK do Orca Mobile é baixado do release oficial, guardado fora do versionamento e conferido por SHA-256 fixado. | **Automática**. |
| O Runtime não distribui nem embute APK. O Instalador recebe um caminho local. **Exceção:** para um app já instalado, e só depois de um pedido da pessoa, ele baixa a versão nova do endereço que ela ligou ao app. O APK baixado só é usado se tiver a assinatura do instalado. | Teste do Instalador: APK de outra chave, de outro pacote, mais antigo e com o resumo errado são recusados, e nada é baixado sem pedido. |

## G5. Segredos e privacidade

| Regra | Verificação |
|---|---|
| Nenhum segredo no repositório: chaves de assinatura, tokens, senhas. A chave de assinatura, quando existir, fica no Keychain. | **Automática:** varredura de segredos no gancho de commit. |
| Código de pareamento, credenciais do app e conteúdo de terminal nunca aparecem em log, captura de tela de teste, evidência ou arquivo de referência. | **Revisão**; os testes usam valores sintéticos. |
| O Runtime não envia telemetria nem abre porta de escuta. A procura de versão nova é a única conexão que o Runtime faz por conta própria. Só acontece com a janela do Instalador aberta, só para os endereços ligados e para o do próprio Runtime, e não leva nada que identifique a pessoa ou o computador. | Teste do Degrau 6 que observa as conexões do processo. |

## G6. Segurança do Runtime

| Regra | Verificação |
|---|---|
| O loader só carrega bibliotecas da própria Instalação e da fachada de sistema. | Teste unitário do loader. |
| O remapeamento de caminhos não deixa o app sair da Instalação (`..`, links simbólicos, caminhos absolutos do hospedeiro). | Teste unitário da fachada, com casos de travessia. |
| Instalar e atualizar conferem a assinatura do APK. Atualizar exige mesmo pacote, mesma assinatura e versão igual ou maior. | Teste unitário do Instalador. |
| Símbolo importado que o shim não implementa faz o carregamento falhar com o nome do símbolo. Nunca existe função vazia que devolve zero em silêncio. | Teste unitário do loader. |
| Código `unsafe` em Rust fica restrito aos crates de loader, shims e camada de hospedeiro. Os demais proíbem `unsafe`. | **Automática:** lint. |

## G7. Escopo

| Regra | Verificação |
|---|---|
| Nenhuma saída por máquina virtual, emulador ou imagem do Android. Quando um Degrau trava, vale o Critério de parada. | **Revisão**. |
| Fora da Primeira entrega: áudio, notificações push, câmera, leitura de QR, registro do esquema `orca://`, Play Services, APK não confiável, Windows e Linux como entrega. | **Revisão**. |
| Nenhuma chamada a API do sistema operacional fora da camada de hospedeiro. É o que mantém aberta a evolução para Windows e Linux. | **Automática:** lint de dependências entre módulos. |
| Um goal altera só o que o Degrau dele descreve. O que aparecer fora disso vira anotação no arquivo do Degrau, não código. | **Revisão**. |
| Patches no código do AOSP são mínimos, um assunto por arquivo em `patches/`, com o motivo no cabeçalho. | **Revisão**. |

## G8. Desempenho do Runtime

| Regra | Verificação |
|---|---|
| O [orçamento de desempenho](plano.md) vale a partir do Degrau 3. | Medição registrada em `docs/medicoes/`. |
| A partir do Degrau 3, uma mudança não pode piorar memória ou abertura a frio em mais de 10% em relação à última medição registrada sem justificativa aprovada. | **Automática:** a verificação local mede e compara. |
| Com o app fechado, nenhum processo do Runtime continua vivo. | Teste de integração de cada Degrau. |

## G9. Trabalho de agentes

| Regra | Verificação |
|---|---|
| O agente que faz o trabalho de um Degrau não o declara concluído. A conclusão exige a evidência da verificação local e a conferência, rodada pelo coordenador com a saída mostrada ao dono do projeto (decisão dele de 2026-12-19). | Registro de conclusão no arquivo do Degrau. |
| Nenhum teste é desligado, afrouxado ou apagado para a verificação passar. Mudança em referência de captura de tela ou em limite exige justificativa na mudança. | **Revisão**. |
| Sem TODO, placeholder ou implementação simplificada no código entregue. Em arquivo de patch sobre código de terceiros, a regra vale para as linhas que o patch acrescenta; as de contexto e as removidas são código original. | **Automática:** busca por marcadores; **revisão**. |
| Commit só com a verificação rápida verde. `main` só recebe por pull request, com a verificação completa verde num Mac. O que sai do clone de quem mantém o projeto não tem dado pessoal, outro autor nem linha `Co-Authored-By`, e vai pela conta certa. | **Automática:** ganchos de commit e de envio (`scripts/conferir_envio.py`), `scripts/integrar` e a proteção do `main` no GitHub; **revisão** antes de mesclar. |
| Ao atingir o Critério de parada, o agente para, registra o estado no arquivo do Degrau e reporta. Não tenta outro caminho por conta própria. | **Revisão**. |
| Agentes não alteram `guardrails.md`, `qualidade.md`, ADRs aceitos nem a definição de concluído de um Degrau. Propõem a mudança e esperam. | **Revisão**. |
