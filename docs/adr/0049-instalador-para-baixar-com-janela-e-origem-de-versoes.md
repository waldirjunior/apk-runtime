---
status: accepted
---

# Um app para baixar, com uma janela por sistema sobre o mesmo Instalador, e a versão nova buscada só a pedido

A pessoa baixa o **APK Runtime** do GitHub, abre, escolhe um APK, confere o que ele é e o instala como um app comum do computador. A mesma janela lista os apps, abre, atualiza, volta e remove. A lógica fica em `crates/instalador`, igual nos três sistemas, e cada sistema desenha a sua janela com o que já tem. Um app instalado pode ser ligado a um endereço de versões no GitHub: a janela avisa que saiu uma versão nova e a baixa quando a pessoa clica. Aceito pelo dono do projeto em 2026-12-28; proposto no mesmo dia, a pedido dele.

As metas estão no [Degrau do Instalador](../roadmap/degrau-i-instalador.md), e os fatos, com o que foi medido, no [estudo](../pesquisa/instalador-para-baixar.md).

**Este ADR muda o G4 e o G5** de [`guardrails.md`](../guardrails.md) e cria um Degrau novo, fora do escopo do Degrau 6.

## 1. A janela

- **A lógica é uma só.** `crates/instalador` ganha uma função que examina o APK sem instalar: pacote, nome, ícone, versão, quem assinou, o que impede e o que avisar. A janela mostra esse exame, e a instalação usa os mesmos bytes examinados. Os textos, a ordem dos botões e o que cada um pode fazer também ficam ali, e são testados sem janela.
- **A janela é nativa, uma por sistema,** em `crates/host`, no molde do [ADR 0050](0050-host-em-parte-comum-e-uma-por-sistema.md): `painel.rs` com o contrato, e `painel/macos.rs`, `windows.rs` e `linux.rs`. Ela só desenha o que a lógica manda e devolve o que a pessoa fez.
- **No macOS é AppKit**, pelo `objc2`, que o `host` já usa. Nenhuma dependência nova.
- **No Linux a escolha fica para o porte.** O GTK do sistema é LGPL, e usá-lo, mesmo sem redistribuir, pede uma decisão no G1. Sem ela, resta uma interface em Rust.
- **Remover pede confirmação** e diz o que se perde: os dados e as credenciais do app. Atualizar e voltar dizem de que versão para qual.
- **Quem assinou** aparece como a impressão da chave, e não como um nome. O certificado do Orca Mobile diz "Android, Google Inc.", ao que tudo indica porque a Play Store gere a chave dele, e qualquer um pode escrever o nome que quiser no seu. O que o certificado diz fica nos detalhes, com o aviso de que ninguém o confere.

| | Nativa por sistema (escolhida) | Uma comum em Rust (`egui`) | Uma página no CEF que já vai no pacote |
|---|---|---|---|
| Licenças do G1 | Dentro no macOS e no Windows. O GTK pede decisão | Traz a BSL-1.0 e duas de fontes embutidas, fora da lista: pede decisão, ou trocar as fontes | Já decididas |
| Dependências | 0 novas no macOS; `windows-sys` no Windows | De 139 a 228 pacotes, conforme o sistema. O Instalador inteiro tem 50 | 0 novas |
| Tamanho | Código nosso, na casa do `acompanhante`, que tem 0,5 MB [suposição] | [6,7 MB](../pesquisa/instalador-para-baixar.md#a-interface) com um botão só. Contra 511 MB, não decide | Nada a mais, e o Chromium aberto para mostrar uma lista |
| O que já existe no `host` | Janela, menu, aviso, área de transferência e abrir endereço | Nada se aproveita, e a biblioteca chama o sistema fora do `host`, o que o G7 proíbe | O motor, mas preso ao app Android |
| Quando fica pronta em cada sistema | Uma vez por sistema | Uma vez só | No Windows depende do Degrau W5 |
| Parece do sistema, e o leitor de tela a lê | Sim | Em parte | Em parte |

O que se repete em três sistemas é só o desenho de duas telas. O que daria erro, que é a regra de instalar e atualizar, não se repete.

## 2. A atualização dos apps

Duas origens, com a mesma conferência no fim:

1. **Um arquivo que a pessoa escolhe**, ou arrasta. É o que o comando já faz.
2. **Um endereço de versões no GitHub**, ligado ao app por quem o usa. A pessoa cola o endereço de uma versão, como `github.com/stablyai/orca/releases/tag/android-v0.0.82`. O Instalador entende o repositório, o começo da tag (`android-v`) e o nome do arquivo, mostra o que entendeu e guarda na Instalação, fora do alcance do app.

**Quem manda é a assinatura, e nunca o endereço.** Valem as regras do [ADR 0028](0028-assinatura-do-apk-e-troca-atomica-na-atualizacao.md): mesmo pacote, mesma chave do app instalado, versão igual ou maior. Um repositório tomado por outra pessoa consegue, no máximo, oferecer um APK que é recusado. O resumo SHA-256 que o GitHub publica é conferido também, para dizer "o download veio errado" em vez de "assinatura inválida".

> **Nota de 2026-12-29:** não é bem assim. Quem toma o repositório também pode oferecer uma versão que o autor assinou e publicou, se for mais nova que a instalada, e pode apagar as outras. Não consegue fazer entrar um APK de outra chave, nem um mais antigo.

> **Nota de 2026-12-29:** pelo endereço, a versão precisa ser maior que a instalada, e o APK precisa dizer o mesmo número que a tag. Um app que se numera de outro jeito na tag não atualiza pelo endereço, e a tela explica.

**A primeira instalação é sempre de um arquivo.** É ela que fixa a chave, e por isso a pessoa precisa saber de onde ele veio.

**A janela procura quando está aberta**, no máximo uma vez por dia por app, e quando a pessoa pede. Não há processo em segundo plano. **Baixa só depois do clique.** A versão anterior fica guardada para voltar, como hoje.

O caso do Orca Mobile, conferido em 2026-12-28, pede três cuidados que valem para qualquer app:

- As versões Android estão **todas marcadas como prévia**, e "a última versão" do repositório é a do Orca de computador. A procura é pelo começo da tag (`git/matching-refs`), que traz só as dele numa chamada. A lista de versões do repositório tem 11 páginas de 100.
- A ordem é pelo número, e não pelo texto: `0.0.100` vem depois de `0.0.75`.
- Saíram 12 versões em 20 dias. O aviso é um sinal na lista, e nunca uma janela que se abre.

### A mudança nas regras

Texto para o G4, no lugar da última linha da tabela:

> O Runtime não distribui nem embute APK. O Instalador recebe um caminho local. **Exceção:** para um app já instalado, e só depois de um pedido da pessoa, ele baixa a versão nova do endereço que ela ligou ao app. O APK baixado só é usado se tiver a assinatura do instalado. | Teste do Instalador: APK de outra chave, de outro pacote, mais antigo e com o resumo errado são recusados, e nada é baixado sem pedido.

Texto para o G5, acrescentado à linha da telemetria:

> A procura de versão nova é a única conexão que o Runtime faz por conta própria. Só acontece com a janela do Instalador aberta, só para os endereços ligados e para o do próprio Runtime, e não leva nada que identifique a pessoa ou o computador.

O Degrau 6 continua como está: a atualização automática segue fora dele. Isto é de um Degrau novo.

## 3. A atualização do Runtime

O [ADR 0047](0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md) já tem a parte difícil: uma pasta por versão, a troca de uma vez, os apps abertos seguindo na versão deles e a volta. Faltam quatro coisas:

- **Saber que há uma nova.** A mesma procura, no repositório do projeto. O nome de hoje é o commit e um resumo, e não diz qual é mais novo: o pacote passa a levar também um número de versão.
- **Confiar no que baixou.** Cada versão publicada leva uma lista dos arquivos com o SHA-256, assinada por uma chave do projeto (ECDSA P-256, que o Instalador já sabe conferir). A chave pública vai no Runtime. Assim a confiança não depende da conta do GitHub nem de haver conta da Apple. A chave privada fica no chaveiro de quem publica (G5).
- **Instalar sem o terminal.** A janela chama o que `runtime instalar` faz, e mostra o andamento. Leva de 7 a 18 s.
- **A própria janela.** O `APK Runtime.app` tem um programa pequeno, que abre a janela do Runtime em vigor, como o Lançador faz com um app. Atualizar o Runtime atualiza a janela, e `voltar` a traz de volta. O `.app` baixado não precisa ser trocado.

O preço: o `.app` leva dentro o Runtime da versão em que foi baixado, e ele fica no disco depois da primeira atualização. No APFS, até lá, a cópia instalada é um clone e não ocupa mais nada.

## 4. O que o APK precisa ter

A tabela com as mensagens está [no estudo](../pesquisa/instalador-para-baixar.md#os-apks-que-não-servem). As decisões:

- **App dividido é recusado.** Até 2026-12-28 o `base.apk` de um app dividido instalava com sucesso e nascia sem as bibliotecas dele, e um pedaço sozinho também instalava. Era sucesso falso, contra a regra 2 do `AGENTS.md`, e a correção veio antes da janela.
- **`.apks` e `.xapk`** são recusados pelo nome do formato, com o que a pessoa pode fazer. Instalar o conjunto inteiro é uma meta separada, para quando um app pedir.
- **Outra arquitetura** é recusada, e a mensagem diz o que procurar, conforme a arquitetura do computador.
- **Google Play Services não impede.** O próprio Orca Mobile o cita e funciona sem ele. A janela avisa antes de instalar. Só recusa a biblioteca do aparelho que o manifesto diz ser obrigatória (`uses-library`) e que o Runtime não tem, com as exceções do próprio Android 16.
- **App feito só para um Android mais novo** (`minSdkVersion` acima de 36) é recusado.

## 5. O pacote no macOS

Um DMG com o `APK Runtime.app`, feito para ser arrastado para Aplicativos.

| | Sem conta da Apple | Com conta (Developer ID e notarização) |
|---|---|---|
| Ao abrir pela primeira vez | O macOS recusa. A pessoa vai a Ajustes do Sistema, Privacidade e Segurança, clica em **Abrir Mesmo Assim**, digita a senha e confirma. O botão some depois de cerca de uma hora | Um aviso de que o app veio da internet, e **Abrir** |
| Os apps que ela instala | Abrem sem aviso: são feitos no Mac dela | Igual |
| As versões seguintes, pela janela | Sem aviso | Igual |
| Custo | Zero | US$ 99 por ano |

**A quarentena ia junto na instalação.** O que sai de um arquivo baixado leva a marca, e a cópia do Runtime para o lugar próprio a mantinha: 93 dos 94 arquivos ficaram com ela no teste. Com a marca, o macOS pode recusar cada biblioteca. A instalação do Runtime tira a marca da cópia dela, como já fazia com o Lançador. Isso só acontece depois de a pessoa ter autorizado o app, e só nos arquivos que ele criou.

**O que muda na identidade de quem passar de um para o outro: nada, se o programa do Lançador não mudar.** O Lançador é assinado no Mac da pessoa, sem conta, nos dois casos. A identidade dele não depende de como o Runtime foi assinado: o teste deu a mesma com o molde assinado de três jeitos. E foi a mesma em quatro pacotes de commits diferentes. Consequências:

- **O binário do Lançador fica congelado.** O SHA-256 dele entra no repositório, e a verificação falha se um build der outro.
- **O ADR 0030 espera demais do Developer ID.** Ele diz que a identidade passaria a ser o identificador com o Team ID. Isso só vale para um Lançador montado antes por nós. O feito no Mac da pessoa não tem Team ID, e por isso também não pode religar a validação de bibliotecas, como a D6.10 pede. Ele pode conferir por código quem assinou a `libhost`.
- **Essa conferência muda o binário, e por isso a ordem importa.** Quem já tiver apps com senhas continua com o Lançador antigo ([ADR 0047](0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md)): nada se perde, mas ele fica sem a conferência, e quem o apagar e refizer perde as senhas. Só uma migração das chaves resolve. Se a conta vier antes da primeira versão pública, esse grupo não existe.

**O hardened runtime e o CEF** já convivem: os programas que rodam a VM e o auxiliar do CEF são assinados com ele hoje, e os testes do WebView passam assim. Para notarizar faltam três coisas, conferidas no pacote: cinco programas sem hardened runtime, o framework do CEF com assinatura só do linker, que não passa em `codesign --verify --strict`, e a assinatura de cada biblioteca com a do projeto. A permissão `disable-library-validation` fica no processo do app e no auxiliar: a LGPL pede que a pessoa possa trocar a biblioteca do CEF.

## 6. As licenças do binário

Não é parecer jurídico. O que é fato e o que é leitura está [no estudo](../pesquisa/instalador-para-baixar.md#as-licenças-do-que-se-publica).

| Peça | Caminho | O que ainda depende de resposta |
|---|---|---|
| `framework.jar` e `framework-res.apk` | **Redistribuir com os avisos na primeira versão**, depois de um inventário da licença de cada pacote do jar. Compilar do fonte num Linux continua sendo o destino | Nada: aceito em 2026-12-29, com o resultado da [conferência](../pesquisa/licencas-do-pacote-resumo.md) |
| CEF | **Redistribuir**, como já decidido no G1, com o fonte guardado por nós | Nada: em 2026-12-29, tirar os idiomas e o Vulkan por software e assinar de novo cabe em "sem alteração" |
| Motor Java (GPLv2 com Classpath Exception) | **O fonte na mesma página do binário**, em cada versão: `ojluni`, `openjdkjvm`, os patches e os scripts | Nada: o G1 já pede |

Converter o framework no computador da pessoa parece resolver a licença, e custa caro: 203 MB a mais para baixar e um conversor em Java, que o Runtime não tem.

## 7. O tamanho

Medido no pacote de `b3485a1` ([por parte](../pesquisa/instalador-para-baixar.md#o-tamanho)): **175 MB para baixar**, num DMG com a compressão mais forte do macOS, e **511 MB instalado**. O CEF é mais da metade nos dois. Com a versão anterior do Runtime guardada, são cerca de 1 GB.

## 8. Windows e Linux

Valem iguais: o exame do APK, as regras de instalar, atualizar e voltar, a origem de versões, a lista assinada, os textos e os testes de tudo isso. Mudam a janela, o download e o pacote. Nenhum dos dois roda o Runtime ainda, e **sem isso não há o que publicar neles**.

| | Windows | Linux |
|---|---|---|
| Pacote | Um instalador por usuário, sem administrador | Um `.tar.gz` ou AppImage, a decidir no porte |
| O app da pessoa | Um atalho no menu Iniciar | Um arquivo `.desktop` |
| Ao baixar sem assinatura | O SmartScreen avisa a cada versão. Com o Smart App Control ligado, bloqueia | Nada confere |
| APK aceito | Com bibliotecas `x86_64` | O mesmo |
| Depende de | W3.5 a W3.8, W4.3, W6.6 e W6.7 | L0.1 a L0.4, e das metas de janela, Lançador, cofre e sandbox, que ainda não estão escritas |

## O que o dono do projeto decidiu

Em 2026-12-28.

| | Decisão | Resposta |
|---|---|---|
| 1 | A janela: nativa por sistema ou comum | Nativa |
| 2 | O Runtime baixar a versão nova de um app instalado, a pedido, e o texto do G4 e do G5 | Sim, com o clique |
| 3 | Atualizar o próprio Runtime pela janela, com uma chave de assinatura do projeto | Sim |
| 4 | A conta da Apple, US$ 99 por ano | **Fica para depois.** A recomendação é abrir antes da primeira versão pública: evita a recusa ao abrir e a migração das chaves. A janela não espera por isso |
| 5 | O primeiro download levar o framework do Robolectric, com os avisos | Sim, depois de conferir as licenças |
| 6 | App dividido: recusar agora, e instalar o conjunto depois | Recusar agora |

## Considered Options

- **Uma janela por sistema sobre a mesma lógica (escolhida).**
- **Uma interface comum em Rust, ou uma página no CEF:** recusadas, pelos motivos da tabela da seção 1. O Slint foi olhado e está fora do G1: GPL ou licença própria.
- **A janela como um app Android, rodando no próprio Runtime:** recusada. Se o Runtime não abre, a pessoa fica sem a janela que o conserta, e o app teria de sair do sandbox para instalar outros.
- **Atualização em segundo plano, sem clique:** recusada. Pede um processo vivo com tudo fechado (G8), e uma versão nova do app pode pedir algo que o Runtime não tem: a 0.0.82 do Orca Mobile pediu duas respostas novas.
- **Instalar um app direto de um endereço:** recusada por ora. A chave que valeria para sempre viria de um endereço colado.
- **Uma lista nossa de apps com os endereços:** recusada. Faria do projeto uma loja, e o G7 pede que nenhum código seja de um app específico.
- **Um download pequeno que busca o Runtime ao abrir:** recusada por ora. Tira a quarentena do caminho e evita o Runtime parado dentro do `.app`, mas a primeira abertura passa a depender da rede. É a saída se o tamanho incomodar.
- **Instalar por um comando no terminal, com `curl`:** não recusada, e não é o produto. O que o `curl` baixa não leva a marca, e serve de caminho para quem é técnico enquanto não há conta da Apple.

## Consequences

- O Instalador passa a usar a rede, que hoje não usa. O código do download fica no `host`, e o Instalador recebe os bytes.
- Publicar uma versão vira um trabalho com passos: assinar, listar, juntar o fonte e os avisos. Está nas metas DI.9 e DI.10.
- O glossário muda: o **Instalador** deixa de ser só "o comando", e entra a **Origem de versões**. A mudança vai junto com o aceite.
- O `apk-runtime` continua, com as mesmas regras, para quem prefere o terminal e para os testes.

## Nota de 2026-12-29, depois do aceite

**A procura do próprio APK Runtime lê um arquivo pequeno antes do clique.** A seção 2 diz "Baixa só depois do clique". Desde o pull request 28, a procura do Runtime lê também a lista assinada de cada versão que confere, de uns 20 KB. Ela vai da mais nova para baixo, para na primeira que serve e confere no máximo 20 versões. Vale também para a que a janela faz sozinha, uma vez por dia ([`runtime.rs`](../../crates/instalador/src/origem/runtime.rs)).

Sem ler a lista, a janela anunciaria uma versão que este computador recusaria depois do clique. É assim também que quem pulou uma troca de chave acha a versão que a trouxe ([guia](../guias/instalar-e-abrir.md#o-runtime-se-atualiza-e-só-aceita-o-que-o-projeto-assinou)).

O resto não muda: os arquivos do Runtime e os APKs só são baixados depois do clique.

## Nota de 2026-12-29, sobre a conta da Apple e o download

**A conta de desenvolvedor da Apple não será aberta, pelo custo.** É a resposta do dono do projeto à decisão 4, que a deixava para depois e recomendava abri-la antes da primeira versão pública. Nada será assinado com Developer ID nem notarizado pelo projeto: a DI.10 e a [D6.10](../roadmap/degrau-6-primeira-entrega.md#metas) ficam de fora. O que este ADR explica sobre o que a conta mudaria serve a quem quiser distribuir com a sua.

**Haverá download público para Mac, de graça e sem a conta,** também por decisão do dono do projeto. A pessoa copia uma linha da página do GitHub e a cola no Terminal. O motivo é técnico: o que o `curl` baixa não leva a marca de quarentena ([medido](../pesquisa/instalador-para-baixar.md#sem-conta-da-apple)), e é ela que faz o macOS recusar um app não notarizado. O caminho pelo `curl`, que as opções acima deixavam para quem é técnico, passa a ser o do download público.

O script está pronto e é gerado com cada versão ([`instalar.sh`](../../compilacao/dmg/instalar.sh)). Nada foi publicado.
