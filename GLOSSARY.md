# APK Runtime

Produto que executa um app Android como app nativo de desktop, sem sistema Android completo, sem emulador e sem máquina virtual.

## Language

### Produto

**Runtime**:
O motor instalado uma vez na máquina que executa um APK como processo nativo do sistema hospedeiro.
_Avoid_: emulador, VM, container, tradutor, Caminho 1

**Lançador**:
O app nativo fino, um por APK, que aparece para o usuário como o app em si e inicia o Runtime com aquele APK.
_Avoid_: wrapper, bundle, app empacotado

**Dono do app**:
Quem controla um APK e quer distribuí-lo no desktop; é o primeiro cliente do produto.
_Avoid_: usuário final, cliente, publisher

**Isolado**:
Condição de um app que roda em processo próprio sob o sandbox do sistema operacional, com dados próprios e sem estado compartilhado com outros apps. Não é garantia de contenção contra um APK malicioso.
_Avoid_: virtualizado, seguro, containerizado

**APK não confiável**:
APK cujo autor o usuário não conhece nem controla. Fora do escopo da primeira versão.
_Avoid_: qualquer APK, APK de terceiros

**Instalação**:
A cópia de um APK e dos dados do app na máquina, uma por app, criada a partir de um APK que o usuário fornece e separada das demais.
_Avoid_: deploy, imagem, perfil

**Atualização manual**:
A troca do APK de uma Instalação por uma versão mais nova do mesmo app, com os dados preservados. O usuário fornece o arquivo ou manda baixá-lo da Origem de versões.
_Avoid_: auto-update, reinstalação, upgrade

**Origem de versões**:
O endereço no GitHub que o usuário liga a uma Instalação e onde o Instalador procura versões novas daquele app. Não diz de quem o app é: isso é da assinatura, a mesma do APK instalado.
_Avoid_: loja, repositório, canal, feed

### Execução do projeto

**Verificação local**:
O comando único que roda formatação, lint, testes, guardrails automáticos e testes de integração neste MacBook. É a conferência que vale: a integração contínua do projeto roda em Linux e não compila nem roda o Runtime.
_Avoid_: CI, pipeline, build

**App âncora**:
O Orca Mobile, app cujo funcionamento define a Primeira entrega.
_Avoid_: caso de teste, app alvo

**Primeira entrega**:
O App âncora no macOS abrindo, pareando com o Orca desktop, abrindo uma sessão de terminal, aceitando digitação e redimensionamento de janela. Áudio bidirecional e notificações push ficam fora.
_Avoid_: MVP, v1

**Escada**:
A sequência ordenada de apps de dificuldade crescente que o Runtime precisa executar até chegar ao App âncora.
_Avoid_: roadmap, fases

**Degrau**:
Um app da Escada, com prazo de 2 a 4 semanas e critério de parada próprio.
_Avoid_: marco, milestone, sprint

**Critério de parada**:
A condição que interrompe um Degrau para replanejamento: ultrapassar o dobro do prazo dele. Não aciona troca automática para máquina virtual.
_Avoid_: deadline, corte, fallback

**Sonda**:
Experimento sem código próprio que executa um APK em uma ferramenta existente para registrar onde ele quebra.
_Avoid_: PoC, spike, baseline

### Runtime por dentro

**Serviço falso**:
Objeto do próprio processo do app que responde por um serviço do sistema Android (gerente de atividades, de pacotes, de janelas e outros), no lugar do `system_server`. Atende só o que o caminho do app pede e falha com o nome do serviço e do método em todo o resto. Não devolve sucesso para o que não faz: o pouco que aceita sem efeito, como um pedido de prioridade para uma thread, é decidido um a um e registrado.
_Avoid_: mock, stub, serviço simulado

**Fachada de sistema**:
A tradução, no processo inteiro, entre os caminhos e os ids do Android que o app vê (`/data/data/<pacote>`, `/system`, o uid da Instalação) e as pastas e o usuário do sistema hospedeiro, sem que o app veja caminho ou uid do hospedeiro.
_Avoid_: sandbox, chroot, virtualização de arquivos

### Janela e entrada

**Camada de hospedeiro**:
A única parte do Runtime que fala com o sistema operacional da máquina. Tudo o que o app vê do computador (a janela, a tela, o teclado, as fontes) passa por ela, e trocar de sistema é trocar o que está dentro dela.
_Avoid_: backend, HAL, plataforma, port

**Instalador**:
A parte do Runtime que examina um APK e cria, lista, abre, atualiza e remove Instalações. O usuário a usa pela janela do APK Runtime ou pelo comando `apk-runtime`.
_Avoid_: gerenciador de pacotes, CLI, setup, loja

**Janela nativa**:
A janela que o sistema operacional mostra ao usuário, com barra de título. Um app aberto tem uma só.
_Avoid_: janela do macOS, frame, NSWindow

**Janela do app**:
Uma janela que o app Android pede ao gerente de janelas: a de uma Activity, um diálogo, um menu, a alça do cursor. Todas aparecem dentro da mesma Janela nativa.
_Avoid_: view, popup, subjanela

**Camada**:
O lugar de uma Janela do app dentro da Janela nativa, onde o último Quadro dela aparece, na ordem em que umas cobrem as outras.
_Avoid_: layer, overlay, plano

**Quadro**:
Uma imagem inteira de uma Janela do app, desenhada pelo framework e entregue à Camada dela.
_Avoid_: frame, buffer, render

**Tela do app**:
A área da Janela nativa em que o app desenha, com o tamanho e a densidade que ele vê como se fossem os do aparelho.
_Avoid_: display, viewport, resolução

**Entrada sintética**:
Clique, tecla ou mudança de janela que o próprio processo do app faz nos testes, sem permissão do sistema e sem mexer no foco do usuário.
_Avoid_: automação, robô, injeção
