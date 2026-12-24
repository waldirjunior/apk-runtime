# Sandbox no macOS: App Sandbox ou perfil próprio

**Data:** 2026-12-22 · **Meta:** D2.9 · **Portão P3:** decidido pelo dono do projeto no mesmo dia, perfil próprio ([ADR 0029](../adr/0029-sandbox-por-perfil-proprio-na-inicializacao.md))

Experimento neste Mac, só no macOS 26 (26.7.5, arm64), com assinatura ad hoc e hardened runtime. Tudo o que está nas tabelas foi executado; o que não foi está na última seção. A sonda e o script ficam em [`tests/degrau-2-biblioteca-nativa/sandbox/`](../../tests/degrau-2-biblioteca-nativa/sandbox/), o perfil, em [`crates/host/src/sandbox/perfil.sb`](../../crates/host/src/sandbox/perfil.sb), e a saída completa em [`evidencias/degrau-2/sandbox-hello-kotlin-e-hello-jni.txt`](../../evidencias/degrau-2/sandbox-hello-kotlin-e-hello-jni.txt). Uma primeira versão do perfil passou por revisão independente, que achou quatro aberturas; as provas delas entraram na sonda, e o perfil daqui é o corrigido.

- **App Sandbox:** o direito `com.apple.security.app-sandbox` na assinatura do Lançador; o macOS aplica o perfil dele antes do `main`, e os processos filhos herdam.
- **Perfil próprio:** o processo aplica a si mesmo, na inicialização, um perfil nosso que nega o que não está escrito nele (`sandbox_init_with_parameters`). Os filhos também herdam.

## Resultado

| Pergunta | App Sandbox | Perfil próprio, aplicado na inicialização |
|---|---|---|
| O ART e a memória executável funcionam, com hardened runtime? | **Sim.** O `hello-kotlin` inteiro passa: janela, cliques, texto, redimensionamento, fontes do sistema. O `hello-jni` também, com as 12 capacidades nativas dele, pelo loader do Runtime. `MAP_JIT` funciona com o direito `allow-jit`. | **Sim**, igual. |
| O processo lê o Runtime instalado uma vez e a própria Instalação, e mais nada do usuário? | **Só com exceções.** Sem elas, não lê nem o Runtime nem a Instalação. Com `temporary-exception.files.absolute-path`, lê os dois e nega os outros arquivos do usuário testados. A exceção vale para a pasta inteira: o app pode trocar o próprio `base.apk` e o registro. Libera também o agente de chaves SSH do usuário, a execução de `/bin/bash`, a procura de qualquer serviço XPC e a lista de `/Applications`. | **Sim, nos arquivos.** Lê o Runtime, o Lançador e a Instalação; escreve só em `dados/`, `dados-de-aparelho/` e na pasta temporária. Nega tudo o que está na coluna ao lado. |
| Rede de saída sim, porta de escuta não? | **Sim.** Conecta e resolve nomes; `bind` é negado. | **Sim**, igual. A saída inclui serviços deste Mac em `localhost`. |
| Keychain do app acessível, o de outra Instalação não? | **Com a identidade certa.** Quem separa os itens é a identidade de código do processo, e não o sandbox: ver abaixo. | **Fora do sandbox.** Usar o chaveiro de login sob o perfil pediria liberar o arquivo inteiro dele. O Lançador lê a chave do app antes de aplicar o perfil: ver abaixo. |
| Os processos auxiliares do CEF convivem com ela? | **Com assinatura ad hoc, só com a exceção `sbpl`**, uma regra de sandbox escrita à mão dentro da assinatura: a porta de encontro do CEF leva o pid no nome, e a exceção comum só aceita nome fixo. | **Sim**, com duas linhas no perfil: a porta de encontro e o compilador de shaders do Metal. |
| O que exige do Lançador e da assinatura? | As pastas do Runtime e da Instalação escritas nos direitos de cada Lançador; `Info.plist` com identificador; um container por app em `~/Library/Containers`, criado pelo macOS, que a remoção completa precisa apagar. | `allow-jit`, mais `disable-library-validation` enquanto o Runtime e o Lançador não tiverem o mesmo Team ID, como no App Sandbox. O Runtime aplica o perfil antes de carregar código do app. |

Nas duas formas, os auxiliares do CEF herdam a sandbox do app e rodam **sem a do Chromium**, que não se aplica por cima de outra (`sandbox_init` num processo já restrito é recusado). O renderizador, que interpreta a página, alcança o mesmo que o app.

## Até onde cada forma deixa ir

"Isolado" não é "fechado". Sob o perfil próprio, um app comprometido ainda alcança:

- a rede inteira, com os serviços deste Mac em `localhost`. O pareamento precisa disso, porque o Orca desktop está lá;
- a área de transferência do usuário. O pareamento cola o código dela;
- a existência de um arquivo cujo caminho exato ele já conheça, inclusive de outra Instalação, sem ler, escrever nem listar;
- os serviços do macOS citados pelo nome no perfil: servidor de janelas, fontes, teclado, preferências gerais, estado da rede, compilador do Metal.

## Keychain

| O que a assinatura do Lançador cobre | O app lê o que gravou | O mesmo app, atualizado, lê | Outro app lê |
|---|---|---|---|
| Também o que muda na atualização (nome, versão, ícone) | sim | **não** | não |
| Só o executável e um `Info.plist` que nunca muda para aquele app | sim | sim | não |

Sem Developer ID, a identidade é o resumo da assinatura. Se ela cobre o que muda, atualizar o app muda a identidade, e o macOS passaria a pedir autorização para ler a credencial antiga: o pareamento não sobreviveria à Atualização manual sem um diálogo. Com o nome, o ícone e os caminhos em recursos postos depois da assinatura, ela não muda, e o macOS continua mostrando o nome e o identificador certos.

| Regras no perfil | Gravar, ler e apagar no chaveiro de login |
|---|---|
| Nenhuma | negado |
| O serviço do Keychain | negado |
| Mais a leitura de `~/Library/Keychains` | negado |
| Mais a escrita de `~/Library/Keychains` | funciona |

O que a última linha expõe é inaceitável: o app poderia apagar ou corromper o arquivo com todas as senhas do usuário, e ler o nome de cada item. As saídas comparadas:

| Saída | Resultado |
|---|---|
| **Assinar só o que não muda, e ler a chave antes do perfil (escolhida, [ADR 0027](../adr/0027-lancador-fino-por-app-com-o-processo-no-runtime.md))** | Uma chave mestra por Instalação no chaveiro de login. O Lançador a lê fora do sandbox, e o que o app guarda fica cifrado com ela em `dados/`. O perfil não tem nenhuma regra de Keychain. |
| Identidade local estável, com um certificado feito na máquina | Não testada: importar a chave e confiar no certificado podem abrir diálogo do macOS. Sem necessidade com a saída acima. |
| Um arquivo de chaveiro por Instalação, com a senha guardada fora | Funciona, mas pede o serviço do Keychain sob o perfil, e a senha dele teria de ser lida antes do perfil do mesmo jeito. Não acrescenta nada à primeira. |

## A escolha

Perfil próprio, por três motivos:

1. **Nega o que o App Sandbox libera** e que não controlamos: agente SSH, serviços XPC, programas do sistema, troca do próprio APK.
2. **Cada regra é uma linha que se lê e se testa**, com o caso permitido e o negado que a D6.8 pede.
3. **O CEF cabe com regras comuns do perfil**, em vez de um perfil escrito à mão dentro da assinatura.

A assinatura não é motivo: o Lançador leva o nome, o ícone, os caminhos e o identificador do app, e mudar de pasta exige refazê-lo com qualquer das duas formas.

O custo:

- **A Apple marca a função como obsoleta e diz que perfis assim não têm suporte**, e a variante com parâmetros nem documentada é. O Chromium depende dela em todo Mac, e isso reduz o risco sem o eliminar. O recuo é o App Sandbox, com as exceções da tabela.
- **O perfil é nosso para manter.** Uma versão nova do macOS pode pedir um serviço a mais, e o app falha até a regra entrar.
- **Quem aplica é o próprio processo.** Vale porque só roda código do Runtime antes dele.

## O que o experimento decide para as outras metas

- **Loader (D2.2).** Com hardened runtime, mapear o texto de uma `.so` direto do arquivo com permissão de execução é recusado, porque o arquivo não tem assinatura, e memória anônima trocada para executável mata o processo, a não ser com `allow-unsigned-executable-memory`. O caminho com menos direitos é copiar para memória `MAP_JIT`, que pede só `allow-jit`.
- **WebView (Degrau 4).** Os auxiliares do CEF rodam com `no_sandbox`. A pasta temporária do CEF precisa ficar na do app (`MAC_CHROMIUM_TMPDIR`), com caminho curto, por causa do soquete local dele (104 bytes). As senhas e os certificados que o CEF procura no Keychain ficam negados.
- **Cofre de chaves (D5.5).** Não chama o Keychain: usa a chave mestra que o Lançador entrega.
- **Assinatura (D6.10).** A máquina do usuário não tem a chave Developer ID: o notarizado é o Runtime. O Lançador feito ali é ad hoc, e o macOS o aceita sem a marca de quarentena, que o gerador tira. Um Lançador notarizado só existe se for montado antes, por app, por quem o distribui.

## A leitura da janela por outros programas

Medido em 2026-12-23. Com o app no perfil, o VoiceOver e a automação não leem a janela dele. Quem lê é atendido pelo próprio processo do app, que pergunta ao serviço `com.apple.tccd.system` se o leitor tem a permissão do usuário. O perfil nega a pergunta, e o app recusa todos. Com esse nome aberto, e nenhum outro, a janela, o título e os três botões aparecem.

O nome continua fechado no produto. As Views do Android ainda não são expostas à acessibilidade, e em troca de tão pouco o app ganharia um serviço que atende também a gravação de tela, o monitoramento e o envio de entrada. Ele poderia fazer aparecer pedidos dessas permissões. O perfil não separa a consulta do pedido, que são a mesma mensagem. Câmera, microfone, contatos, fotos, pastas e automação são de outro serviço, o `com.apple.tccd`. As respostas vieram de consultas que não perguntam ao usuário. Nenhum pedido foi disparado.

Só a opção `--acessibilidade`, das opções de teste, abre o nome. O Lançador do produto não a aceita. A regra volta à discussão, com o dono do projeto, junto da meta de expor as Views à acessibilidade.

## O que não foi verificado

- As bibliotecas nativas do Orca Mobile sob o sandbox: só as do `hello-jni` rodaram.
- Assinatura com Developer ID e notarização: não há conta ainda (portão P5). Com ela, o App Sandbox teria a via dos grupos de aplicativos para a porta do CEF, e o chaveiro de proteção de dados separaria os itens por grupo; com ad hoc, ele devolve `-34018`, e o direito `keychain-access-groups` faz o macOS matar o processo.
- Outra versão do macOS.
- Abrir o Lançador pelo Finder ou pelo Dock: os testes chamam o executável, para não tomar o foco. Fica para a conferência.
- O pedido de permissão que o macOS mostra quando um programa sem Acesso Total ao Disco apaga o container de outro. O terminal deste Mac tem esse acesso.
- O WebView por muito tempo, com página real, vídeo ou envio de arquivo, sob a nossa sandbox. O experimento carrega uma página, desenha pela GPU e anima.
