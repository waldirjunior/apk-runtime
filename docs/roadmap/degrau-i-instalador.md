# Degrau I: Instalador para baixar

**Estado:** Em andamento (iniciado em 2026-12-28) · **Prazo:** a fechar · **Critério de parada:** o dobro do prazo · **Ordem:** depois do portão P6 para publicar; a janela pode andar antes

As escolhas e os motivos estão no [ADR 0049](../adr/0049-instalador-para-baixar-com-janela-e-origem-de-versoes.md), e o que foi conferido, no [estudo](../pesquisa/instalador-para-baixar.md).

## Objetivo

Uma pessoa que nunca abriu um terminal baixa o APK Runtime do GitHub num Mac, instala um APK, usa o app e o mantém atualizado.

**O download passa pelo Terminal.** O dono do projeto decidiu em 2026-12-29 não abrir a conta de desenvolvedor da Apple, pelo custo, e oferecer o download público para Mac sem ela, de graça: a pessoa copia uma linha da página do GitHub e a cola no Terminal. O que o `curl` baixa não leva a marca de quarentena, que é o que faz o macOS recusar um app não notarizado ([nota do ADR 0049](../adr/0049-instalador-para-baixar-com-janela-e-origem-de-versoes.md#nota-de-2026-12-29-sobre-a-conta-da-apple-e-o-download)). O script está pronto ([abaixo](#a-linha-do-terminal)), e nada foi publicado.

## Depende de

- **Para a janela, a origem de versões e a atualização do Runtime (DI.2 a DI.8):** o aceite do ADR 0049, dado pelo dono do projeto em 2026-12-28.
- **Para publicar (DI.9 a DI.12):** o [Degrau 6](degrau-6-primeira-entrega.md) concluído, com o portão P6, e o inventário de licenças da DI.11. A conta da Apple (decisão 4 do ADR) não será aberta, e por isso a DI.10 fica de fora, como a D6.10.

## App do Degrau

O `hello-kotlin`, compilado aqui, em todos os testes. O Orca Mobile oficial na conferência.

## Metas

| Meta | Resultado | Verificação |
|---|---|---|
| DI.1 | Sabe-se o que a pessoa vê ao abrir um app nosso baixado, sem conta da Apple, no macOS 26 e no 27 | Os [passos abaixo](#a-prova-da-quarentena), com alguém no Mac: o texto de cada aviso, e o que a sonda gravou. A decisão 4 já foi tomada; a prova ainda diz o que vê quem baixa pelo navegador |
| DI.2 | O Instalador recusa o APK que não abriria: parte de app dividido, conjunto, outra arquitetura, biblioteca obrigatória ausente e Android mais novo | Teste por caso, visto falhar antes nos quatro que hoje instalam. Cada mensagem diz o que a pessoa pode fazer |
| DI.3 | O exame de um APK, sem instalar: pacote, nome, ícone, versão, chave, impedimentos, avisos e o que ele é em relação ao instalado (novo, atualização, a mesma, mais antigo, de outra chave) | Teste por situação. Depois do exame não sobra arquivo. O arquivo trocado entre o exame e a instalação não é instalado |
| DI.4 | A lógica da janela, sem janela: a lista, as telas, os textos e o que cada botão pode em cada estado, com o trabalho demorado fora da thread da janela | Testes de unidade que rodam nos três sistemas. App aberto, falha no meio e pedido repetido entre os casos |
| DI.5 | A janela no macOS: escolher ou arrastar um APK, conferir, instalar, listar, abrir, atualizar por arquivo, voltar e remover com confirmação | Teste de integração com a janela fora da vista, em pastas e chaveiro temporários: cada ação pela janela, e o resultado no disco. Captura das duas telas |
| DI.6 | A janela usável só com o teclado e pelo VoiceOver, no claro e no escuro | O nome e o papel de cada elemento, lidos pela acessibilidade no teste. Conferência manual |
| DI.7 | A origem de versões: ligar um endereço do GitHub, avisar, baixar a pedido e atualizar | Contra um servidor local: prévia, tags de outros produtos, `0.0.100` contra `0.0.75`, resumo errado, outra chave, outro pacote, mais antiga, rede que cai no meio e limite de pedidos. Sem clique, nada é baixado. Com a janela fechada, nenhuma conexão |
| DI.8 | O Runtime se atualiza pela janela, com a lista de arquivos assinada pelo projeto e um número de versão | Lista adulterada, chave errada, arquivo trocado, disco cheio e parada no meio: o Runtime em vigor não muda. Com um app aberto, ele segue na versão dele |
| DI.9 | O pacote do macOS: o `APK Runtime.app` num DMG, com o Runtime dentro, sem quarentena depois de instalado | Um Runtime instalado a partir de um pacote marcado não tem a marca em nenhum arquivo. Instala num Mac limpo, ou numa conta nova, sem ferramentas de desenvolvedor. O SHA-256 do Lançador é o registrado |
| DI.10 | **Fica de fora:** a conta não será aberta. Assinado com Developer ID e notarizado. O Lançador confere quem assinou a `libhost` | `spctl` aceita o pacote baixado. Uma `libhost` de outra assinatura é recusada. Um app instalado antes mantém as senhas |
| DI.11 | Os avisos e os fontes: a licença de cada peça do framework, o arquivo de avisos do produto, o fonte da biblioteca Java e o do CEF | Um programa confere que todo arquivo do pacote tem licença e aviso, e que os fontes vão na mesma página. Revisão do dono do projeto |
| DI.12 | A primeira versão publicada, com um roteiro de instalação no README | Uma pessoa de fora instala e abre um app só com o README, e o que a travou é anotado |

DI.1 e DI.2 não dependem da janela e vêm primeiro. DI.3, DI.4 e DI.5 vão em ordem. DI.6, DI.7, DI.8 e DI.9 andam em paralelo depois da DI.5. DI.11 antes da DI.12.

### Andamento

- **DI.2 e a quarentena da DI.9, prontas em 2026-12-28**, porque corrigiam defeitos que já havia ([o antes e o depois](../../evidencias/instalador/resultados.txt)).
- **DI.3 e DI.4, prontas em 2026-12-28.**
- **DI.5, pronta em 2026-12-29**, com a janela e o programa do `APK Runtime.app`. O pacote dele é da DI.9.
- **DI.6, com os testes prontos em 2026-12-29.** Falta a conferência manual: uma pessoa usar a janela com o VoiceOver ligado.
- **DI.7, pronta em 2026-12-29**, com a lógica, a rede do macOS, os comandos e [a janela](#as-versões-novas-na-janela).
- **A revisão independente do Instalador, de 2026-12-29**, achou onze defeitos no que as metas acima entregaram. Os onze estão corrigidos, cada um com um teste que falha sem o conserto. O que mudou está no [guia](../guias/instalar-e-abrir.md).
- **DI.8, com a lógica, os comandos, a assinatura e a janela prontos em 2026-12-29.** Está decidido que é [uma chave só, sem cópia](../adr/0045-uma-chave-sem-copia-assina-as-versoes.md). Falta criá-la, com o dono do projeto, na hora da primeira versão. Até lá ela fica desligada.
- **DI.9, com o DMG, a linha do Terminal e os testes prontos em 2026-12-29.** Falta [o que só uma pessoa vê](#a-linha-do-terminal), num Mac que nunca teve o projeto.
- **DI.12, com o comando que monta uma versão pronto em 2026-12-29.** `scripts/montar-versao` deixa numa pasta tudo o que a página dela leva, conferido, e não envia nada. Faltam a chave, a autorização do dono do projeto e os passos do [guia](../guias/publicar-uma-versao.md).
- **DI.11, com a conferência pronta e as perguntas de licença respondidas em 2026-12-29.** O fonte está junto e conferido, e nada foi enviado. Falta a revisão do dono do projeto.

**Como ficou a lógica da janela (DI.4).** Está em [`painel.rs`](../../crates/instalador/src/painel.rs). A janela de cada sistema desenha uma `Tela`, que é só dado, e devolve o que a pessoa fez. Uma ação só vale se for um botão ligado na tela daquele momento: é o que barra o clique repetido e a confirmação de uma folha que já deu lugar a outra. Abrir um Lançador é a única parte que cada sistema entrega. Os testes usam um motor de mentira, sem arquivo nem programa do sistema. Eles rodam no macOS e, na integração contínua, no Linux. Para o Windows, só compilam: ninguém os rodou lá.

**Como ficou a janela no macOS (DI.5).** O desenho está em [`painel/macos.rs`](../../crates/host/src/painel/macos.rs), e o crate [`janela`](../../crates/janela/src/lib.rs) o liga ao Instalador. O que a janela recebe e devolve é do `host`, e o `instalador` depende dele. Fechar a janela no meio de um trabalho o cancela, se ele ainda não começou a mudar o app, ou espera ele acabar.

| | Claro | Escuro |
|---|---|---|
| A lista, sem apps | ![Lista vazia, no claro](../../evidencias/instalador/janela/lista-vazia-clara.png) | ![Lista vazia, no escuro](../../evidencias/instalador/janela/lista-vazia-escura.png) |
| A lista | ![Lista com o Hello Kotlin, no claro](../../evidencias/instalador/janela/lista-clara.png) | ![Lista com o Hello Kotlin, no escuro](../../evidencias/instalador/janela/lista-escura.png) |
| Conferir antes de instalar | ![Folha do APK, no claro](../../evidencias/instalador/janela/conferir-clara.png) | ![Folha do APK, no escuro](../../evidencias/instalador/janela/conferir-escura.png) |
| Nome que não cabe na lista | ![Lista com um nome comprido, no claro](../../evidencias/instalador/janela/nome-comprido-clara.png) | ![Lista com um nome comprido, no escuro](../../evidencias/instalador/janela/nome-comprido-escura.png) |
| O que impede | ![Folha de um APK mais antigo, no claro](../../evidencias/instalador/janela/impedimento-clara.png) | ![Folha de um APK mais antigo, no escuro](../../evidencias/instalador/janela/impedimento-escura.png) |
| Remover | ![Folha da remoção, no claro](../../evidencias/instalador/janela/remover-clara.png) | ![Folha da remoção, no escuro](../../evidencias/instalador/janela/remover-escura.png) |

As fotos saem da janela de [`teste_painel.py`](../../scripts/teste_painel.py), que não aparece; as do nome comprido e do impedimento, de um roteiro à parte com ela. Por isso elas mostram a janela como o macOS a desenha atrás de outra: o botão principal, cinza nelas, deve ficar na cor de destaque quando a janela está na frente. O vidro que o macOS 26 põe em volta do Escolher APK também falta nelas: ele só existe na tela. O teste passa por todas as ações da meta e confere o disco. Duas coisas ele não faz, porque apareceriam na tela: abrir a escolha de arquivo do macOS, que ele responde no lugar da pessoa, e abrir o menu Mais ações, de que ele aciona os itens. O clique em Remover também é diferente: o AppKit não aceita num botão que apaga o clique que ainda ativaria o programa, e o do teste nunca está ativo. O teste confere que o botão está naquele ponto e o aperta como o VoiceOver.

**O teclado e o VoiceOver (DI.6).** O teste instala, abre e remove só com teclas e lê, na ordem, o papel e o nome de cada elemento das telas. As teclas:

| Tecla | O que faz |
|---|---|
| ⌘O | Escolher um APK. Com a lista vazia, Return também |
| ↑ e ↓, Return ou ⌘↓ | Escolher um app na lista e abri-lo |
| ⌘⌫ | Remover o app escolhido. Na folha, confirmar |
| Return e Esc, na folha | Seguir e desistir. Return não confirma a remoção |
| ⌘I, na folha | Mostrar ou ocultar os detalhes |
| Esc, sem folha | Cancelar o download ou a procura, ou fechar o aviso |

Atualizar, Voltar e o que trata das versões novas estão no menu App, que é do app escolhido. O VoiceOver diz o que começou e como terminou, sem a pessoa procurar. O teste achou dois defeitos da DI.5: depois da primeira instalação, a lista não recebia o teclado, e a Esc não fechava o aviso. Ele cria as teclas dentro do processo da janela e nunca as manda ao macOS.

**O exame de um APK (DI.3)** leva 0,14 s no Orca Mobile 0.0.78, com a assinatura conferida, e o ícone, que abre a VM, 0,7 s. No `hello-kotlin`, 3 ms e 1,4 s. É uma leitura só de cada, neste MacBook, em 2026-12-28. Por isso a folha do APK aparece antes, e o ícone entra depois.

**Como ficou a origem de versões (DI.7).** A lógica está em [`origem.rs`](../../crates/instalador/src/origem.rs) e a rede em [`transferencia.rs`](../../crates/host/src/transferencia.rs), com a do macOS pela `NSURLSession`. No comando são `origem ligar`, `procurar`, `atualizar` e `desligar`. O que se decidiu no caminho:

- O endereço do repositório, sem uma versão, é recusado: não diz de qual produto é.
- O `host` só devolve o redirecionamento. Quem decide se ele vale é a lógica comum.
- O arquivo sem resumo no GitHub, que é o caso dos antigos, é conferido só pelo tamanho e pela assinatura.
- A procura que falha também conta como a do dia. O limite de pedidos do GitHub vale para todos os apps até passar.
- O app que se numera acima das próprias tags não é atualizado por aqui, e o comando diz isso.
- Ligar o `instalador` ao `host` inteiro punha o AppKit na abertura do `apk-runtime`. O `host` ganhou a feature `app`, e o comando fica sem ela: de 1,31 para 1,62 MB, e `listar` leva de 2 a 3 ms a mais ([medida](../../evidencias/instalador/origem.txt)).



**Como ficaram as licenças (DI.11).** A conferência está em [`licencas-do-pacote.md`](../pesquisa/licencas-do-pacote.md), e as perguntas ao dono do projeto, numa página, em [`licencas-do-pacote-resumo.md`](../pesquisa/licencas-do-pacote-resumo.md). O pacote leva o `AVISOS.txt`, e a verificação completa falha com o nome do arquivo sem licença ou sem aviso. O `scripts/licencas_do_pacote.py --para-publicar` falha se alguma peça voltar a esperar decisão. `scripts/juntar_fontes.py` junta os fontes. A janela mostra o `AVISOS.txt` em Licenças e avisos, no menu do programa. Falta a revisão do dono do projeto.

### As versões novas na janela

A lógica está em [`painel/versoes.rs`](../../crates/instalador/src/painel/versoes.rs), e o teste em [`teste_painel_versoes.py`](../../scripts/teste_painel_versoes.py), com um servidor deste computador no lugar do GitHub.

**De um app.** No menu dele, **Ligar a um endereço do GitHub** pede o endereço de uma versão, confere-o e mostra o que entendeu antes de guardar. A partir daí, a janela procura uma vez por dia. O que ela acha sozinha aparece só como um botão na linha do app, **Baixar a versão 2.0**. O clique baixa, com andamento e Cancelar, e mostra o APK na mesma folha de um arquivo escolhido. O app só muda depois de **Atualizar**.

**Do APK Runtime.** A versão nova aparece numa faixa acima da lista. **Atualizar** baixa, confere e põe em vigor. Os apps abertos e a janela seguem com a versão de antes até fechar. Enquanto o Runtime não tem uma chave, o item **Procurar versão nova do APK Runtime**, no menu do programa, fica desligado e diz por quê. Ao lado dele, **Conferir e consertar o APK Runtime** refaz um Runtime com algum arquivo mudado, com ou sem chave.

| | Claro | Escuro |
|---|---|---|
| Colar o endereço | ![Folha com o campo do endereço, no claro](../../evidencias/instalador/janela/endereco-clara.png) | ![Folha com o campo do endereço, no escuro](../../evidencias/instalador/janela/endereco-escura.png) |
| O que ela entendeu | ![Folha que confirma a ligação, no claro](../../evidencias/instalador/janela/ligar-clara.png) | ![Folha que confirma a ligação, no escuro](../../evidencias/instalador/janela/ligar-escura.png) |
| O sinal na lista | ![Lista com o botão de baixar, no claro](../../evidencias/instalador/janela/versao-nova-clara.png) | ![Lista com o botão de baixar, no escuro](../../evidencias/instalador/janela/versao-nova-escura.png) |
| Baixando | ![Lista com o andamento do download, no claro](../../evidencias/instalador/janela/baixando-clara.png) | ![Lista com o andamento do download, no escuro](../../evidencias/instalador/janela/baixando-escura.png) |
| Conferir antes de atualizar | ![Folha do APK baixado, no claro](../../evidencias/instalador/janela/conferir-baixado-clara.png) | ![Folha do APK baixado, no escuro](../../evidencias/instalador/janela/conferir-baixado-escura.png) |
| A versão nova do APK Runtime | ![Faixa da versão nova acima da lista, no claro](../../evidencias/instalador/janela/runtime-novo-clara.png) | ![Faixa da versão nova acima da lista, no escuro](../../evidencias/instalador/janela/runtime-novo-escura.png) |

O que se decidiu no caminho:

- A procura que a janela faz sozinha não diz nada quando falha. Quem a pede pelo menu vê o motivo.
- Ligar já procura a primeira vez, porque a pessoa acabou de dizer que quer saber.
- A janela faz um trabalho por vez, e o download é um deles. Enquanto ele dura, os outros botões ficam desligados. Os apps continuam abrindo pelo Finder e pelo Dock.
- Fechar a janela no meio de um download o cancela, e nada fica no disco.
- O VoiceOver ouve o começo e o fim do download, e não cada passo. A barra diz quanto falta a quem for até ela.

Colar com ⌘V no campo não é testado de ponta a ponta. O teste confere que o campo está com o teclado e aceita o que se cola, numa área de transferência só dele. O macOS só entrega o atalho ao programa ativo, e o do teste nunca é.

### A linha do Terminal

O script é o [`instalar.sh`](../../compilacao/dmg/instalar.sh), que `scripts/gerar-dmg` gera ao lado do DMG com o número e o SHA-256 dele. O que ele faz, em quem a pessoa confia e como remover tudo estão no [guia](../guias/instalar-e-abrir.md#instalar-por-uma-linha-no-terminal). O que se decidiu no caminho:

- **Ele roda o `apk-runtime` da cópia nova antes de trocar qualquer coisa.** O comando, sem argumentos, só diz como se usa. Se uma regra do Mac proíbe o programa, a pessoa sabe antes de haver algo instalado.
- **A cópia fica pronta ao lado, e a troca são duas mudanças de nome.** Um Ctrl+C espera por elas e pela montagem do DMG, que de outro modo ficaria montado sem ninguém saber. Se a volta do app antigo também falha, ele fica onde está, e o script diz onde.
- **Uma execução de cada vez, com a trava na própria pasta Aplicativos.** É o `flock` do macOS, pelo Perl que o `shasum` já usa. Ela não deixa arquivo, e o macOS a solta se o script for morto. O `shlock` guarda o número do processo, que depois de reiniciar pode ser o de outro. Quem pega a trava arruma o que uma execução morta deixou, e só mexe numa pasta que não tenha nada além do que o script cria. Enquanto o DMG é montado, a trava fica com um subshell, e não com o `hdiutil`, que poderia deixar um ajudante com ela enquanto o disco existisse.
- **O `~/.curlrc` da pessoa vale,** porque é onde fica o proxy de muita empresa. O SHA-256 confere o DMG de qualquer modo.
- **Quem já o tem só na pasta Aplicativos da sua conta fica com ele lá**, mesmo podendo escrever em `/Applications`. Assim não fica com dois.
- **No bash 3.2, o do macOS, uma variável colada numa letra com acento leva o primeiro byte dela para o nome.** O texto saía quebrado. O teste procura por isso no script inteiro.

O teste das recusas é o [`teste_instalar_sh.py`](../../scripts/teste_instalar_sh.py): download cortado, SHA-256 errado, processador e macOS que não servem, disco sem espaço, pasta sem permissão, app de outro no lugar, app aberto, quarentena, programa proibido, troca que o Mac não deixa, uma ou duas vezes, Ctrl+C e Ctrl+\\ em cada etapa, duas execuções ao mesmo tempo e o que uma execução morta deixou. O que a conferência de uma versão recusa está no [`teste_conferir_versao.py`](../../scripts/teste_conferir_versao.py). O do caminho inteiro é o [`teste_montar_versao.py`](../../scripts/teste_montar_versao.py): uma versão montada com uma chave de teste, instalada pelo script dela, com o `hello-kotlin` instalado e aberto, e o script de novo por cima com os dados mantidos.

O que só uma pessoa vê, num Mac que nunca teve o projeto e com uma versão publicada:

- A linha com o GitHub de verdade, por HTTPS e com o redirecionamento dele.
- O macOS abrir a janela pelo `open`. No teste, ele é um de mentira, e a janela é a que não aparece.
- Se o macOS pede licença para o Terminal trocar um app que já está em `/Applications`.
- O Mac de uma empresa que proíbe o app.

### O pacote para baixar

`scripts/gerar-dmg` faz de `saida/pacote` o `saida/dmg/APK-Runtime-<versão>.dmg`: [174 MB para baixar e 511 MB instalados](../../evidencias/instalador/pacote.txt). O Runtime instalado é um clone do que vai dentro do app, e no APFS não ocupa outra vez.

**A primeira abertura.** Sem um Runtime em vigor que abra a janela, o programa usa a biblioteca do que vai dentro do app, e a janela instala esse Runtime com o andamento à vista.

| Caso | O que a janela faz |
|---|---|
| Nenhum Runtime, ou ele foi apagado | Instala o do app e segue |
| Falta um pedaço do que está em vigor | O mesmo. A janela não o segura, porque preso ele não poderia ser trocado |
| O em vigor é mais velho que o do app | Atualiza, e o de antes fica guardado para `voltar`. Se falhar, diz por quê e segue com ele |
| O em vigor é mais novo, ou igual | Usa o que está |
| A pessoa voltou de uma versão para outra | Não põe de novo a de que ela voltou, só por abrir o app |
| Aberto direto do DMG, ou da cópia de onde o macOS abre o que ninguém arrastou | Funciona, e pede para arrastar para Aplicativos |
| Disco cheio | Diz quanto o APK Runtime ocupa, e **Tentar de novo** |
| Parada no meio | Nada pela metade entra em vigor. A abertura seguinte apaga o resto e recomeça |

| | Claro | Escuro |
|---|---|---|
| O preparo | ![O preparo, no claro](../../evidencias/instalador/janela/preparo-clara.png) | ![O preparo, no escuro](../../evidencias/instalador/janela/preparo-escura.png) |
| Disco cheio | ![Disco cheio, no claro](../../evidencias/instalador/janela/disco-cheio-clara.png) | ![Disco cheio, no escuro](../../evidencias/instalador/janela/disco-cheio-escura.png) |

**O número da versão** são três números, `X.Y.Z`, em [`compilacao/pacote/versao`](../../compilacao/pacote/versao), mudado à mão ao preparar uma versão. É o que o macOS aceita num app, é comparado número a número pelo mesmo código da origem de versões, e quem relata um defeito consegue dizê-lo. O commit e o resumo continuam no nome da pasta: dizem qual é o build, e não qual é mais novo. Dois builds com o mesmo número contam como a mesma versão.

**O Lançador congelado.** O SHA-256 está em [`lancador.sha256`](../../compilacao/pacote/lancador.sha256). Os testes e o `scripts/gerar-dmg` falham se o build der outro, também por causa de um compilador novo. Mudar o número é decisão do dono do projeto.

**A assinatura** é ad hoc em tudo. Os nove programas têm hardened runtime, cada um só com as permissões de que precisa, e o framework do CEF passa em `codesign --verify --strict`. Quem distribuir com a sua conta da Apple põe a identidade dela no lugar do `-` dos comandos de assinar. Com ela, sai a permissão que dispensa a validação de bibliotecas.

O teste ([`teste_dmg.py`](../../scripts/teste_dmg.py)) monta o DMG fora da vista, copia o app, faz a primeira abertura, instala o `hello-kotlin` e o abre. O que só uma pessoa vê, numa conta nova do macOS, que o teste não cria porque pediria senha de administrador:

- O aviso do Gatekeeper e o **Abrir Mesmo Assim**, e se depois dele o macOS deixa o programa carregar a biblioteca de dentro do app, ainda com a quarentena. No teste, ela e os programas que rodam ficam sem a marca: rodá-los com ela abriria o aviso na tela.
- O app aberto pelo Finder a partir da cópia escondida que o macOS faz. O teste cobre o caso de um disco em que não se grava, que é o que ela é.
- O DMG aberto no Finder: o fundo, os ícones no lugar e os nomes legíveis no claro e no escuro. O teste confere os dados que o Finder lê, e não o Finder.

### O Runtime que se atualiza

A lógica está em [`origem/runtime.rs`](../../crates/instalador/src/origem/runtime.rs) e em [`runtimes/lista.rs`](../../crates/instalador/src/runtimes/lista.rs). No comando são `runtime procurar` e `runtime atualizar`. Na [janela](#as-versões-novas-na-janela), uma faixa acima da lista e um item no menu do programa.

**Só se baixa o que mudou.** Uma versão no GitHub são, além do DMG, a lista assinada e quatro partes do Runtime. A lista tem o nome, o tamanho e o SHA-256 de cada arquivo. Uma parte só é baixada se algum arquivo dela não está igual no Runtime em vigor nem no guardado para `voltar`. As outras são copiadas do disco, e no APFS a cópia não ocupa nada.

| Parte | Comprimida | O que é | Quando muda |
|---|---|---|---|
| `chromium` | 133,5 MB | O CEF, sem o que é nosso na pasta dele | Quando trocamos de versão dele |
| `android` | 67,3 MB | O framework, os recursos, o ICU, as fontes e os fusos | Quando mudamos o framework ou os dados |
| `art` | 10,0 MB | Bibliotecas e jars só do AOSP, compilados aqui | Com um patch neles, ou outro compilador |
| `apk-runtime` | 13,3 MB | O nosso código, e a `libart` e a `libandroid_runtime`, que o levam dentro | Sempre |

**Medido:** uma versão que muda só o nosso código, no host, nos shims, no loader, na cola e nos serviços, baixa **13,3 MB** dos 224 ([como](../../evidencias/instalador/partes.txt)). Se a pessoa mexeu num arquivo de uma parte, ela é baixada. A lista é enviada por último, porque é ela que anuncia a versão.

A medida achou um desperdício: os jars do boot classpath guardavam a hora do build, e a parte `art` mudaria toda vez que fossem refeitos. Agora dois builds dão o mesmo jar. As bibliotecas do AOSP só saem iguais se compiladas na mesma pasta: publicar de outra árvore faz a parte `art` ser baixada.

**A ordem das conferências:**

1. A assinatura da lista, com as chaves que vieram com a versão mais nova que já entrou no computador. Antes dela, nada da lista é lido.
2. O sistema e o número. O número tem de passar do maior que já entrou no computador, ou ser ele, se nenhum Runtime o tem inteiro.
3. O SHA-256 de cada parte baixada. Antes dele, nada dela é descomprimido.
4. O tamanho e o SHA-256 de cada arquivo escrito, também do que foi copiado do disco.
5. O mesmo caminho de `runtime instalar`: a pasta nova fica pronta ao lado, o macOS confere o código dela, e só então o link muda.

Em qualquer falha, o Runtime em vigor não muda. O app aberto segue no dele até fechar. A versão marcada no GitHub como prévia não é oferecida.

**O comando que assina** é o [`publicar`](../../crates/publicar/src/main.rs), que não vai no pacote e não envia nada. Ele lê a chave privada do chaveiro e só mostra a pública. Recusa um número que não passa do da última lista assinada, a árvore com mudança sem commit, o pacote de outro commit ou sem um arquivo essencial e a chave que não está no próprio pacote: quem instalasse essa versão não aceitaria a seguinte. Também recusa o pacote que não é, arquivo por arquivo e com as mesmas marcas de executável, o que `scripts/empacotar` gerou, pelo registro que ele deixa em `saida/pacote.sha256`. Isso não segura um programa que rode com a conta de quem publica e mexa também no registro.

O teste ([`teste_versoes.py`](../../scripts/teste_versoes.py)) vai da chave gerada na hora, num chaveiro temporário, ao `hello-kotlin` aberto com a versão nova.

## A prova da quarentena

Dez minutos, por alguém na frente do Mac. Mostra avisos na tela. Não muda configuração nenhuma: o botão autoriza só a Sonda. Repetir num macOS 27.

```sh
evidencias/instalador/quarentena.sh sonda ~/Downloads/sonda-da-quarentena
```

| # | O que fazer | O que anotar |
|---|---|---|
| 1 | No Finder, abrir o `Sonda.zip` e dar dois cliques na Sonda | O texto do aviso e os botões. Clicar no que não é Lixo |
| 2 | Ajustes do Sistema, Privacidade e Segurança, Segurança | Se há **Abrir Mesmo Assim**. Clicar, com a senha |
| 3 | Confirmar o segundo aviso | O texto. A Sonda não tem janela: abre e termina |
| 4 | `cat "$TMPDIR/sonda-da-quarentena.txt"` | Se a biblioteca de dentro carregou, e a cópia dela em outra pasta também. A segunda linha é o caso do Runtime instalado com a marca |
| 5 | Apagar a pasta | |

## Windows e Linux

As metas DI.2, DI.3, DI.4, DI.7 e a lista assinada da DI.8 valem iguais, com os mesmos testes. O resto entra nos roteiros de cada um:

| O que o instalador pede | Windows | Linux |
|---|---|---|
| O Runtime rodar um app em janela | W1 a W3 | L0.1 a L0.4, e as metas seguintes, por escrever |
| Um app por atalho, e o Runtime por versão | W3.5 | Por escrever |
| Sandbox e cofre | W3.6 a W3.8 | Por escrever |
| A arquitetura do APK pela máquina | W4.3 | A mesma regra |
| A janela do Instalador | Meta nova, depois da W3.1 | Meta nova, com a escolha da biblioteca |
| Pacote, assinatura e atualização | W6.6 e W6.7 | Por escrever |

## Fora do escopo

- Procurar apps, ter uma lista deles ou instalar direto de um endereço.
- Atualizar sem a pessoa pedir.
- Instalar app dividido, `.apks` e `.xapk`. Vira meta quando um app pedir.
- Uma loja, a da Apple e a da Microsoft incluídas.
- Vários usuários do mesmo computador, ou instalação para todos.

## Testes unitários

Os da coluna "Verificação", e:

- O endereço colado: com e sem `https`, de uma versão, do repositório, de outro site, com caracteres estranhos.
- A escolha do arquivo quando a versão tem mais de um APK.
- O que a janela diz quando outro comando está mexendo nas Instalações.

## Validação

- **Automática:** a janela inteira sobre pastas e chaveiro temporários, fora da vista, com o `hello-kotlin` e um servidor local no lugar do GitHub.
- **Manual:** o roteiro da DI.12, num Mac que nunca teve o projeto.

## Guardrails do Degrau

- Nada é baixado sem clique, e nada é procurado com a janela fechada.
- A chave privada das versões e a da Apple ficam no chaveiro de quem publica (G5).
- Nenhum teste toca `~/Applications`, o `Application Support` nem o chaveiro do usuário.
- Nenhum código específico para o pacote `dev.orca.app`.
- Nenhuma versão é publicada sem o dono do projeto pedir aquela versão.

## Definição de concluído

Além da comum, em [`qualidade.md`](../qualidade.md):

- [ ] DI.1 a DI.12 concluídas, ou a DI.10 de fora por decisão registrada (a de 2026-12-29).
- [x] O ADR 0049 aceito, e o G4 e o G5 mudados com o texto que o dono do projeto aceitou (2026-12-28).
- [ ] O guia [instalar e abrir](../guias/instalar-e-abrir.md) e o README, nas duas línguas, contam o caminho pela janela.

## Riscos e saída

| Risco | Saída |
|---|---|
| Sem conta, o macOS não oferece o botão para um app ad hoc | O download público não depende dele: vai pelo Terminal, sem a marca de quarentena. A DI.1 diz se o DMG baixado pelo navegador também serve |
| O inventário acha no framework uma licença fora do G1 | A peça sai do jar, ou a primeira versão espera o framework compilado do fonte |
| O programa do Lançador precisa mudar depois da primeira versão | A migração das chaves entra antes da mudança, com teste |
| O GitHub muda ou limita a API | A janela diz que não conseguiu procurar, e o arquivo escolhido à mão continua a valer |
| Uma versão nova do app não roda no Runtime | `voltar`, na mesma tela. A janela lembra disso depois de atualizar |

## Registro de conclusão

| Campo | Valor |
|---|---|
| Data | |
| Commit | |
| Saída da verificação local | |
| Medições | |
| Conferência | |
