# Instalar, atualizar e abrir como app do Mac

Este guia responde como um arquivo APK vira um app com nome e ícone no macOS, como ele é atualizado sem perder os dados, como abre e fecha e o que falta para distribuir.

Estado: em `main`, o comando `apk-runtime` e uma janela instalam, atualizam, voltam e removem um APK; o Instalador cria um app do macOS para cada um e mantém o Runtime numa pasta própria; `scripts/gerar-dmg` faz o arquivo para baixar e o script que o instala, que ainda não foram publicados; nada é assinado com certificado da Apple nem notarizado.

## O problema

Um **APK** é o arquivo de um app Android. No aparelho, o sistema confere quem o assinou, guarda o app e os dados em separado, mostra o ícone e controla a vida do processo. No Runtime não há sistema Android. Há um Mac, e o usuário espera dele um app comum: com ícone no Dock, que abre com um clique e fecha com Cmd+Q.

O projeto divide isso em três peças:

- O **Runtime**: o motor instalado uma vez na máquina, com o ART (a máquina que executa o código do app), o framework do Android e o motor de páginas.
- A **Instalação**: a cópia de um APK e dos dados dele, uma pasta por app.
- O **Lançador**: um app `.app` pequeno do macOS, um por APK, que o usuário vê como o app em si.

Quem cria e remove Instalações é o **Instalador** ([`crates/instalador`](../../crates/instalador/src/lib.rs)), pelo comando `apk-runtime` ou pela [janela](#a-janela-do-instalador).

```mermaid
flowchart LR
    l["Lançador (.app do app)"] -->|"abertura.plist"| atual["Link 'atual'"]
    atual --> v["Pasta de uma versão do Runtime"]
    l -->|"abertura.plist"| i["Instalação: APK, bibliotecas e dados"]
    l --> k["Chave mestra no Keychain"]
```

## O que há numa Instalação

A pasta leva o nome do pacote (o identificador do app, como `dev.orca.app`). Dentro dela ([arquitetura](../arquitetura.md#instalação)):

| Item | O que é |
|---|---|
| `base.apk` e `anterior.apk` | O APK em uso e o da versão anterior |
| `lib/` | As bibliotecas nativas extraídas do APK |
| `dados/` e `dados-de-aparelho/` | O que o app vê como as pastas de dados dele |
| `cofre/` | Nomes, regras e sal das chaves do app, sem segredo |
| `instalacao.json` | Pacote, uid, nome, versão, quem assinou e onde está o Lançador |
| `origem.json` | De onde sai a versão nova, se a pessoa ligou o app a um endereço |
| `em-uso` | Arquivo que o processo do app trava enquanto roda |
| `fechando` | Arquivo que ele trava também, quando começa a fechar |

A Instalação é montada numa pasta temporária ao lado e aparece inteira, por uma renomeação. A remoção faz o caminho contrário: tira o nome antes de apagar. Um comando por vez mexe na raiz das Instalações, por uma trava na própria pasta. Essa trava também garante um **uid** (o número de usuário que o Android dá a cada app) diferente por app.

O app manda nas pastas de dados dele, e pode deixar ali o que nem o dono do Mac consegue apagar sem antes mudar as permissões. A remoção tira essas proteções ([`pastas.rs`](../../crates/host/src/pastas.rs)). Se mesmo assim algo fica, os outros apps não esperam por isso: quem removeu fica sabendo onde está, e o próximo comando tenta de novo.

## A assinatura do APK é conferida em Rust

Todo APK é assinado por quem o fez. O Android não exige uma autoridade: ele exige que a versão nova tenha a mesma chave da instalada. O Runtime precisa da mesma regra, senão qualquer arquivo com o mesmo nome de pacote herdaria os dados e as senhas do app.

O Instalador confere a assinatura contra o conteúdo, em Rust, sem API do sistema ([`assinatura.rs`](../../crates/instalador/src/assinatura.rs), [ADR 0028](../adr/0028-assinatura-do-apk-e-troca-atomica-na-atualizacao.md)). O Android tem quatro **esquemas de assinatura** que importam aqui. Vale o mais novo presente que serve ao nível de API do Runtime: 3.1, 3 e depois 2.

- O esquema 1, o dos arquivos JAR, é recusado quando vem sozinho. Ele não protege o arquivo inteiro.
- Um APK do qual a assinatura do esquema 3 foi retirada é recusado, por uma marca que o esquema 2 guarda.
- Os algoritmos atendidos são os que o `apksigner` (a ferramenta de assinatura do Android) grava: RSA PKCS#1 com SHA-256 ou SHA-512, e ECDSA P-256 com SHA-256.
- Quem assinou é o SHA-256 do certificado, guardado em `instalacao.json`.

A cópia que vai para a Instalação sai dos mesmos bytes que foram conferidos, e não de uma segunda leitura do arquivo.

O APK é de um estranho antes e depois da conferência. Um arquivo pequeno pode dizer que tem bilhões de itens, ou apontar milhares de vezes para o mesmo trecho. Por isso cada leitor tem um teto de memória e de trabalho, tirado do tamanho do arquivo ([`recursos.rs`](../../crates/instalador/src/recursos.rs), [`zip.rs`](../../crates/instalador/src/zip.rs), [`bibliotecas.rs`](../../crates/instalador/src/bibliotecas.rs)). O texto que ele traz, como o nome do app, aparece limpo e curto, e entre aspas no meio das frases do Instalador ([`de_fora.rs`](../../crates/instalacao/src/de_fora.rs)).

## O APK que não abriria é recusado

O Android recusa na instalação um app que não funcionaria no aparelho. O Instalador faz o mesmo, pelo manifesto e sem iniciar a VM ([`apk.rs`](../../crates/instalador/src/apk.rs)):

- **Parte de um app dividido.** Muitos apps são publicados em pedaços: um APK principal e outros com as bibliotecas, as imagens e os idiomas. Um pedaço sozinho não é o app. Os arquivos que juntam os pedaços (`.apks`, `.xapk`, `.apkm`) também são recusados.
- **Bibliotecas nativas só de outra arquitetura.**
- **Android mais novo que o 16**, pela versão mínima que o app pede. A versão para a qual ele foi testado não impede.
- **Uma biblioteca do aparelho que o app diz ser obrigatória.** O Runtime não tem nenhuma. As que o próprio Android 16 deixa de lado, como a antiga dos mapas do Google, não contam.

A mensagem diz o que procurar no lugar. `voltar` não faz essa conferência: o APK que ele repõe já estava instalado.

## Atualizar: uma renomeação faz valer

A **Atualização manual** troca o APK por um mais novo que o usuário fornece. As regras são as do Android: mesmo pacote, mesma chave, versão igual ou maior. Com o app aberto, ela é recusada.

O problema é o meio. Trocar o APK, as bibliotecas e o registro são várias operações, e o processo pode parar entre elas.

```mermaid
flowchart TD
    a["Grava tudo em '.troca-incompleta', até o disco"] --> b["Renomeia para 'troca'"]
    b --> c["Leva cada item para o lugar"]
    c --> d["Apaga 'troca'"]
```

A renomeação do segundo passo é o instante em que a versão nova passa a valer. Parar antes dele deixa a antiga inteira. Parar depois não tem problema: o próximo comando, ou a próxima abertura do app, conclui ([`troca.rs`](../../crates/instalador/src/troca.rs), [`uso.rs`](../../crates/instalacao/src/uso.rs)). `dados/` não é aberto, movido nem copiado. `lib/` entra em toda troca, mesmo vazia, para as bibliotecas de um APK antigo não sobrarem.

Trocar a pasta inteira da Instalação foi recusado, porque moveria os dados do app ([alternativas](../adr/0028-assinatura-do-apk-e-troca-atomica-na-atualizacao.md#considered-options)).

`voltar` põe o `anterior.apk` em uso, depois de conferi-lo de novo, e guarda o que saiu. Voltar outra vez desfaz. É a única forma de pôr uma versão mais antiga. Instalar de novo a mesma versão não mexe no `anterior.apk`.

O Lançador é refeito depois que o APK já trocou. Se ele falha, o comando diz as duas coisas: o que valeu e o que ficou por refazer.

O Instalador roda fora do sandbox (a regra do macOS que limita o que o app alcança), e o app escreve em parte da Instalação. Por isso o Instalador recusa link simbólico dentro dela: um link deixado pelo app poderia levar a gravação para outro lugar.

## A versão nova pode vir do GitHub, a pedido

Quem publica um app no GitHub solta versões que a pessoa teria de achar, baixar e passar ao comando. `apk-runtime origem ligar` recebe o endereço de uma versão e guarda de onde saem as próximas ([`origem.rs`](../../crates/instalador/src/origem.rs), [ADR 0049](../adr/0049-instalador-para-baixar-com-janela-e-origem-de-versoes.md)).

**Quem manda é a assinatura, e nunca o endereço.** O APK baixado passa pelo mesmo exame e pela mesma atualização de um arquivo escolhido: mesmo pacote, mesma chave, versão igual ou maior. Por isso a primeira instalação, que fixa a chave, é sempre de um arquivo.

Quem tomar o repositório não tem a chave, mas tem os APKs que o autor já publicou, e pode dar a um deles o número que quiser. Por isso o número da tag não vale sozinho: o APK baixado tem de dizer que é daquela versão, e ela tem de ser mais nova que a instalada. O que não passa é recusado com o motivo e não é oferecido de novo, a não ser que o arquivo mude. Assim um número inventado não esconde a próxima versão. Uma procura seguinte diz que essa versão existe e por que não serve, e não que não há nenhuma: é assim que a pessoa fica sabendo que o autor trocou de chave. Um app que se numera de um jeito no APK e de outro nas tags não serve para isto, e a mensagem diz.

O que o endereço diz, e por que a procura não é pela "última versão" do repositório:

- **O repositório pode ter vários produtos.** Do endereço sai o começo da tag, como `android-v`, e a procura é só pelas tags com ele. O endereço do repositório sozinho é recusado, porque não diz qual é o app.
- **A ordem é a do número**, e não a do texto: `0.0.100` vem depois de `0.0.75`.
- **Versão marcada como prévia vale.** Há apps que só publicam assim.
- **O nome do arquivo é lembrado sem o número.** Com mais de um APK, vale o de mesmo nome, depois o único deste processador. Se ainda há dúvida, o comando pede o nome.

Nada acontece sem pedido: `procurar` não baixa, e só `atualizar` baixa. [Pela janela](#a-janela-do-instalador) é igual, mas ela também procura sozinha enquanto está aberta, no máximo uma vez por dia por app. A versão de que a pessoa voltou não ganha esse sinal: só a procura pedida a oferece, e uma maior volta a ser anunciada. O pedido não leva conta, cookie, idioma nem a versão do sistema, que o macOS poria por conta própria.

Tudo o que vem da rede é de um estranho. A resposta tem tamanho máximo, e o redirecionamento só vale para endereços do GitHub. O download vai para um arquivo que já nasce sem nome no disco, e some mesmo se o processo for morto. O tamanho e o SHA-256 que o GitHub publica são conferidos, para dizer "o download veio errado" em vez de "assinatura inválida".

A rede é a do sistema, num arquivo por sistema no `host` ([`transferencia.rs`](../../crates/host/src/transferencia.rs)). Hoje só existe no macOS. O resto da lógica é igual em todos.

## O Lançador: por que um programa pequeno por app

O macOS mostra no Dock e no Finder o pacote do executável do processo que abriu a janela. O Keychain (o cofre de senhas do macOS) separa os itens pela identidade de código desse programa. Daí a escolha ([ADR 0027](../adr/0027-lancador-fino-por-app-com-o-processo-no-runtime.md)):

| Caminho | Resultado |
|---|---|
| `.app` com um script que chama o Runtime | Recusado. O processo seria o do Runtime, com o nome e o ícone dele no Dock, e um só dono no Keychain para todos os apps |
| O Runtime inteiro dentro de cada `.app` | Recusado. Eram 197 MB por app na época, e atualizar o Runtime pediria refazer todos |
| Executável pequeno que carrega o Runtime dentro do próprio processo | Escolhido |

O programa do Lançador tem poucas linhas de C e liga só o CoreFoundation ([`lancador.c`](../../glue/processo/lancador.c)). Ele lê nos recursos do pacote onde estão o Runtime e a Instalação, carrega a `libhost` (a Camada de hospedeiro, a parte que fala com o macOS) e chama uma função. A assinatura dessa função é estável, para um Lançador antigo abrir um Runtime novo. O processo que o usuário abriu vira o processo do app.

A abertura, já dentro da `libhost`, trava a Instalação, conclui uma troca interrompida, lê os certificados e a chave mestra, monta o ambiente do Android, aplica o sandbox e só então carrega o resto ([`lancamento.rs`](../../crates/host/src/lancamento.rs)). A ordem importa: o que o app não pode alcançar é lido antes do sandbox. O sandbox e o cofre estão em [isolamento e segredos](isolamento-e-segredos.md), e os certificados, em [rede e certificados](rede-e-certificados.md).

`apk-runtime executar` passa pelo mesmo caminho. Não há como abrir um app instalado sem o sandbox.

### A identidade não pode mudar

Sem certificado da Apple, a assinatura é **ad hoc**: local, sem nome de desenvolvedor. A identidade de um programa assim é o resumo do que foi assinado. Se o resumo mudar, o Keychain deixa de entregar a chave que o app gravou.

Por isso o Instalador assina só o executável e um `Info.plist` com o que nunca muda para aquele app, e **depois** coloca o resto nos recursos ([`lancador.rs`](../../crates/instalador/src/lancador.rs)):

| Assinado | Fora da assinatura |
|---|---|
| Executável e `Info.plist`, com o identificador `apkruntime.app.<pacote>` | Nome, ícone, caminho do Runtime e da Instalação |

Atualizar o app muda nome e ícone, e não muda a identidade. O preço: `codesign --verify` acusa os recursos a mais, e uma edição neles não é detectada.

O executável é uma cópia do mesmo programa para todos os apps, e a cópia levava o mesmo UUID interno. O macOS o usa para lembrar a permissão de rede local. O Instalador grava um UUID derivado do identificador antes de assinar ([ADR 0044](../adr/0044-rede-local-e-o-uuid-de-cada-lancador.md)).

O gerador também tira do Lançador a marca de **quarentena**, que o macOS põe em arquivo baixado e que faria o sistema recusar um app sem notarização (a conferência que a Apple faz antes da distribuição).

### Ícone e nome

O ícone é desenhado pelo próprio framework do Android, dentro do Runtime, sem carregar código do app ([`IconeDoApp.kt`](../../services/src/main/kotlin/apkruntime/servicos/IconeDoApp.kt)). Assim vale para imagem, vetor e ícone adaptável, que é o ícone em duas camadas com máscara. Escrever decodificadores próprios repetiria, com menos fidelidade, o que o framework já faz.

O desenho é de quem fez o APK, e pode não terminar. Ele é feito antes de qualquer mudança, numa pasta temporária e sem prender os outros comandos, com 30 s de prazo e 1 GB de memória ([`icones.rs`](../../crates/instalador/src/icones.rs)). A pessoa pode desistir no meio. Sem o ícone, o Lançador fica com o que tinha.

O conteúdo do Lançador é trocado em duas renomeações. Quem para entre elas deixa um app vazio, que o macOS não mostra, e o próximo comando termina a troca ([`lancador.rs`](../../crates/instalador/src/lancador.rs)).

O nome é o rótulo do APK. Se um app do Mac já o usa, o Lançador se chama "Nome (Android)", para o usuário distinguir, por exemplo, o app de desktop do app de celular do mesmo produto. A comparação olha as pastas de apps do usuário e do sistema, pelo nome do arquivo e pelo exibido, sem contar maiúsculas, acentos nem caracteres invisíveis. Um Lançador que o usuário renomeou ou moveu fica como ele deixou.

## O Runtime tem um lugar próprio, com uma pasta por versão

No começo, o Lançador abria o Runtime da pasta de build. Um build novo, ou a pasta do projeto apagada, derrubava os apps instalados. Hoje `apk-runtime runtime instalar` copia o Runtime para o `Application Support` do usuário, numa pasta por versão ([ADR 0047](../adr/0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md), [`runtimes.rs`](../../crates/instalador/src/runtimes.rs)).

- A cópia sai sem a marca de quarentena, que ela herdaria de um pacote baixado da internet. Com a marca, o macOS pode recusar cada biblioteca do Runtime.
- O nome da versão é o commit do pacote e um resumo do conteúdo. O resumo separa dois builds do mesmo commit e mostra se a pasta foi mexida depois de instalada.
- Um link chamado `atual` diz qual versão vale. Os Lançadores apontam para o link. Renomear um link novo por cima do velho troca todos de uma vez.
- Antes de a versão entrar em vigor, o comando faz o macOS conferir o código dela, sem executar nada. O macOS confere cada arquivo na primeira vez que ele é carregado, e sem isso quem esperava era o usuário: a primeira abertura do Orca Mobile cai de 17,5 s para 1,1 s ([medidas](../medicoes/degrau-6.md#2026-12-24-a-primeira-abertura-depois-de-instalar-um-runtime)).
- O app aberto resolve o link para o caminho real e segura uma trava na pasta da versão. Só se apaga uma versão que ninguém segura e que não é a atual nem a anterior.
- `runtime voltar` põe em vigor a versão guardada.
- A janela segura do mesmo jeito a versão de que foi carregada, até fechar. Para refazer essa versão no lugar, ela a solta só na hora da troca.

Trocar o conteúdo de uma pasta única foi recusado: o app aberto acha classes e bibliotecas pelo caminho, e passaria a misturar duas versões.

Um Runtime novo pode trazer outro programa de Lançador. Refazer o Lançador mudaria a identidade. Por isso um app que já tem chaves no cofre mantém o executável e a assinatura que tem, mesmo quando o resto do Lançador é refeito.

## Um processo por app, e fechar pelo ciclo de vida

Cada app aberto trava o arquivo `em-uso` da Instalação, e a trava vale enquanto o processo viver. Com o app aberto, ele não abre outra vez, não é atualizado nem removido ([`teste_instalador.py`](../../scripts/teste_instalador.py)).

No Android, o app é avisado antes de terminar e grava o que precisa. O **ciclo de vida** da `Activity` (uma tela do app) passa por `onPause`, `onStop` e `onDestroy`. No Runtime, fechar a janela, Cmd+Q, encerrar a sessão do macOS, `SIGTERM` e Ctrl+C no terminal viram o mesmo pedido ([`fechamento.rs`](../../crates/host/src/hospedeiro/fechamento.rs)). Se o app não termina em 3 s, o Runtime encerra o processo e diz por quê: a thread de interface não leu o pedido, ou o ciclo de vida não acabou. O teste confere que o que o app grava no `onStop` está no disco ([`teste_fechamento.py`](../../scripts/teste_fechamento.py)).

A janela some no pedido. Se o app tem uma página aberta, o processo continua sem janela até o motor dela gravar tudo, em até 3,3 s desde o pedido ([ADR 0046](../adr/0046-motor-das-paginas-desliga-depois-de-a-janela-sumir.md)).

**Abrir de novo nesse intervalo funciona.** O processo antigo segura a Instalação até sair e trava o arquivo `fechando`. Quem quer a Instalação vê que o app está fechando, e não aberto, e espera por ele. Vale também para atualizar e remover ([`uso.rs`](../../crates/instalacao/src/uso.rs)). Pelo Finder ou pelo Dock, o macOS entrega o pedido ao processo antigo em vez de criar outro. Ele o repassa ao `acompanhante`, que abre o app outra vez ([`acompanhante.rs`](../../crates/host/src/acompanhante.rs)).

## Se o Runtime some

**Ao abrir**, o Lançador diz que o Runtime não está lá, ou o que falta nele. Aberto pelo Finder ou pelo Dock, ele mostra um aviso, porque ali não há saída de erro que o usuário veja.

**Com o app aberto**, ele não pode continuar: a próxima classe ou biblioteca não é achada. A primeira tentativa foi o app avisar na própria janela. Ele quebrava poucos milissegundos depois de a pasta sumir, antes de o aviso aparecer. Hoje um processo pequeno do Runtime, o `acompanhante`, vigia a pasta da versão, pede ao app que feche com `SIGTERM` e diz ao usuário o motivo e que os dados continuam guardados ([`acompanhante.rs`](../../crates/host/src/acompanhante.rs), [`teste_runtime.py`](../../scripts/teste_runtime.py)). O app ainda pode quebrar antes de atender e perder o que não gravou.

## A janela do Instalador

A mesma coisa que o comando faz, para quem não usa o terminal ([ADR 0049](../adr/0049-instalador-para-baixar-com-janela-e-origem-de-versoes.md)). A janela tem três partes:

- **O que ela mostra e o que cada botão faz** é dado, e não conhece sistema nenhum ([`painel.rs`](../../crates/instalador/src/painel.rs)). Ler um APK, instalar e desenhar o ícone rodam em outra thread. Cancelar e fechar a janela valem na hora, enquanto o trabalho ainda não começou a mudar o app.
- **O desenho** é de cada sistema, na Camada de hospedeiro ([`host/src/painel.rs`](../../crates/host/src/painel.rs)). No macOS são os controles do AppKit. No Linux e no Windows, abrir a janela falha com o nome do que falta.
- **O programa** do `APK Runtime.app` tem poucas linhas de C ([`janela.c`](../../glue/processo/janela.c)). Como o Lançador, ele carrega a biblioteca do Runtime em vigor, a `libjanela`. Atualizar o Runtime atualiza a janela. Sem um Runtime que sirva, ou se a assinatura da biblioteca não confere, usa o que vai [dentro do app](#o-arquivo-para-baixar). A conferência leva de 3 a 16 ms. Sem ela, o macOS mataria o processo ao ler a primeira página mudada, sem dizer nada.

As versões novas também passam por ela ([`versoes.rs`](../../crates/instalador/src/painel/versoes.rs)). O que ela acha sozinha vira um botão na linha do app, ou uma faixa acima da lista se for o próprio APK Runtime. Nada é baixado sem o clique, e o app só muda depois de a pessoa ver o APK que chegou e confirmar. Uma versão nova nunca abre uma janela por conta própria: há app que solta doze em vinte dias.

O teste usa a janela sem ela aparecer ([`teste_painel.py`](../../scripts/teste_painel.py) e [`teste_painel_versoes.py`](../../scripts/teste_painel_versoes.py)). Os cliques são eventos criados dentro do processo dela, o que está escrito nela sai do que ela conta à acessibilidade, e a foto é ela se desenhando na memória.

## Instalar por uma linha no Terminal

> **Ainda não há versão publicada, e a linha abaixo não funciona hoje.** Ela passa a funcionar com a [primeira versão](publicar-uma-versao.md).

Quem nunca teve o projeto precisa de um caminho até a janela aberta que não passe por compilar. Num Mac com Apple Silicon e macOS 14.4 ou mais novo, é colar isto no Terminal:

```sh
curl --proto '=https' -fsSL https://github.com/waldirjunior/apk-runtime/releases/latest/download/instalar.sh | bash
```

**Por que não um DMG baixado pelo navegador.** O que um navegador baixa ganha do macOS a marca de quarentena. Com ela, um app que a Apple não notarizou não abre com um clique. O APK Runtime não é notarizado, porque o projeto não paga a conta de desenvolvedor da Apple. O que o `curl` baixa não ganha a marca ([medido](../pesquisa/instalador-para-baixar.md#sem-conta-da-apple)).

**O que o script faz** ([`instalar.sh`](../../compilacao/dmg/instalar.sh)):

1. Vê se o Mac serve, se há espaço e se o APK Runtime não está aberto.
2. Baixa o DMG da versão dele, e só dela, e confere o SHA-256, que traz escrito dentro.
3. Confere a assinatura do app, copia-o e só então o põe no lugar do de antes, se havia um.
4. Apaga o que baixou e abre a janela. Com `| bash -s -- --sem-abrir`, não abre.

O app vai para `/Applications` ou, se a pessoa não pode escrever lá, para a pasta Aplicativos dela. Se lá já há um APK Runtime que ela não pode trocar, ele diz que os dois ficam. Os apps já instalados e os dados deles não são tocados.

**Se algo falha, ou com Ctrl+C no meio, nada muda e nada sobra no disco.** Há duas exceções, e nas duas é só rodar a linha de novo:

- O Mac desligou, ou o script foi morto à força. O que ele baixou fica no disco, e o APK Runtime de antes pode ter saído do lugar. A execução seguinte apaga um e devolve o outro.
- O Mac não deixou pôr o app novo nem devolver o de antes. O script diz o caminho exato em que o de antes ficou, e não o apaga.

Roda uma instalação de cada vez neste Mac: a segunda diz que há outra e para.

**O que ele nunca faz:** pedir senha, usar `sudo`, mudar uma configuração do Mac ou tirar a marca de quarentena. Se algo no Mac puser a marca no que ele baixou, ou se uma regra de empresa proibir o app, ele diz e para.

### Em quem você confia

**Na primeira instalação, em tudo o que pode mudar o que a linha traz:**

- Qualquer conta, token ou automação que possa escrever no repositório do projeto. Quem tomasse um deles poderia trocar o script e o DMG juntos, ou publicar outra versão.
- O GitHub, que guarda e entrega os arquivos.
- O Mac em que a versão é montada.
- O HTTPS, que vale o que valem os certificados do seu Mac. Numa empresa que inspeciona a rede, ela está no meio. O `--proto '=https'` da linha recusa um desvio para um endereço sem HTTPS.

O SHA-256 dentro do script não protege disso: ele pega um download estragado ou um DMG de outra versão. A assinatura do app também não diz quem o fez, porque não há um certificado por trás dela.

**Depois de instalado, na chave do projeto.** As atualizações pela janela só entram [com a assinatura dela](#o-runtime-se-atualiza-e-só-aceita-o-que-o-projeto-assinou), que não fica no GitHub. Rodar a linha de novo é outra primeira instalação, e volta a depender de tudo o que está na lista acima.

**Para ler o script antes de rodar:**

```sh
curl --proto '=https' -fsSL https://github.com/waldirjunior/apk-runtime/releases/latest/download/instalar.sh -o instalar.sh
less instalar.sh
bash instalar.sh
```

### Remover tudo

1. Na janela do APK Runtime, em cada app, **Mais ações** e **Remover**. Saem o app, os dados dele, o ícone e a chave dele no Keychain.
2. Feche a janela e jogue no Lixo o `APK Runtime.app`, de `/Applications` ou da pasta Aplicativos da sua pasta pessoal.
3. No Finder, em **Ir** e **Ir para a Pasta**, abra `~/Library/Application Support` e jogue no Lixo a pasta `APK Runtime`. É o Runtime.
4. O arquivo `~/Library/Preferences/apkruntime.instalador.plist` guarda o tamanho da janela. Pode sair também.

O primeiro passo vem antes porque é o único que tira os itens do Keychain. O script não deixou nada em outro lugar.

## O arquivo para baixar

Quem baixa um app para o Mac espera um DMG: abrir, arrastar para Aplicativos e usar. [`scripts/gerar-dmg`](../../scripts/gerar-dmg) faz esse arquivo, e é ele que a [linha do Terminal](#instalar-por-uma-linha-no-terminal) baixa. O `APK Runtime.app` leva um Runtime inteiro dentro.

O problema é a primeira abertura. A janela é uma biblioteca do Runtime instalado, e ainda não há nenhum. Por isso o programa procura a biblioteca primeiro no Runtime em vigor e depois no de dentro do app. Aberta por este, a janela o instala, com o andamento à vista, e segue.

```mermaid
flowchart TD
    a["Abrir o APK Runtime.app"] --> b{"O Runtime em vigor abre a janela?"}
    b -->|sim| c["Janela do em vigor"]
    b -->|não| d["Janela do que vai no app"]
    c --> e{"Falta um pedaço, ou é mais velho que o do app?"}
    d --> f["Instala o do app"]
    e -->|sim| f
    e -->|não| g["Lista de apps"]
    f --> g
```

**Qual é mais novo** quem diz é o arquivo `versao` do pacote, com três números. O nome da pasta, que é o commit e um resumo, não tem ordem. Quem usou `voltar` não recebe de novo a versão de que saiu só por abrir o app.

**O Lançador é congelado.** O resumo do programa dele está em [`lancador.sha256`](../../compilacao/pacote/lancador.sha256), e um build que dê outro não vira DMG. É o que mantém [a identidade](#a-identidade-não-pode-mudar) de um app quando ele é refeito por outra versão do Runtime.

**A janela do DMG** é escrita por nós, e não pelo Finder: pedir a ele abriria uma janela e um pedido de permissão. O lugar dos ícones e o fundo ficam num `.DS_Store`, de formato conhecido mas sem documentação da Apple ([`pasta_do_dmg.py`](../../scripts/pasta_do_dmg.py)).

Reinstalar a mesma versão, se a pasta dela foi mexida, também não deixa os apps sem Runtime: a cópia nova fica pronta ao lado, e as duas trocam de nome numa operação só ([`pastas.rs`](../../crates/host/src/pastas.rs)).

## O Runtime se atualiza, e só aceita o que o projeto assinou

Quem baixou o APK Runtime uma vez não deveria ter de baixar o DMG de novo. `apk-runtime runtime atualizar` busca a versão nova no repositório do projeto, pela mesma rede e pelas mesmas regras [da origem de um app](#a-versão-nova-pode-vir-do-github-a-pedido). Pela [janela](#a-janela-do-instalador), é um clique.

O risco é maior que o de um app: um Runtime trocado alcança todos eles. Por isso o GitHub só diz onde está o arquivo. O que decide são duas coisas que ele não controla ([`runtime.rs`](../../crates/instalador/src/origem/runtime.rs)):

- **A assinatura.** Cada versão traz uma lista dos arquivos, com o SHA-256 de cada um, assinada com uma chave do projeto. O Runtime traz as chaves públicas, e valem as que vieram com a versão mais nova que já entrou no computador: nem `voltar` nem um arquivo estragado trazem de volta uma chave retirada. Nada da lista é lido antes de a assinatura conferir, e nada do que foi baixado é aberto antes de o resumo dele conferir com a lista.
- **O número.** Ele tem de passar do maior que já entrou no computador. A própria maior só é baixada de novo se não está inteira nele. Uma versão velha continua bem assinada para sempre, e sem essa regra alguém poderia devolver uma com um defeito conhecido.

**O que decide isso está escrito, e não deduzido das pastas.** Um arquivo pequeno ao lado dos Runtimes, `estado`, guarda o maior número que já entrou, as chaves que vieram com ele e, se a pessoa voltou de versão, de qual ela voltou e qual tinha escolhido, se um conserto a trocou ([`estado.rs`](../../crates/instalador/src/runtimes/estado.rs)). Ele passa a valer na mesma troca que põe uma versão em vigor. Se não dá para o gravar, a mensagem diz que a versão entrou e o que fazer, e até lá nenhuma outra troca acontece. Sem ele, ou com ele estragado, vale o que se lê dos Runtimes que estão inteiros, e ele é refeito.

**Uma versão só conta se está como foi instalada.** O nome da pasta dela sai do conteúdo, e refazer a conta diz se algum arquivo mudou, sumiu ou ficou vazio. A marca de executável de cada arquivo também é conferida, com a de quando a versão entrou. A mesma versão pode então ser baixada de novo, e a estragada nunca fica guardada para `voltar`. Isso lê o Runtime inteiro, de 0,3 a 0,7 s num pacote de 488 MB, e por isso só acontece quando a pessoa procura, atualiza ou pede no menu para **Conferir e consertar o APK Runtime**. Abrir a janela ou um app só vê se falta um dos arquivos essenciais.

**O conserto repõe primeiro a versão em uso.** Vale também para quem voltou de uma mais nova: só no conserto, a mesma versão é aceita abaixo do maior número, porque é a que a pessoa já usa. O Runtime que veio dentro do app serve na hora se é a mesma versão, com o mesmo conteúdo, ou uma mais nova. Com o mesmo número e outro conteúdo, um dos dois está estragado, e não há como saber qual: a certa vem do GitHub, ou nada muda e a mensagem diz para ligar a internet ou baixar o APK Runtime de novo.

Se a mesma não está no GitHub, entra a que a pessoa tinha escolhido, se outro conserto a trocou, ou uma mais nova. Para quem voltou, pode ser a de que saiu, que ficou guardada, e a janela diz isso. A do app, mais velha, só entra se o GitHub não respondeu a nada, ou se nada de lá serve, e a janela diz por quê. Uma conexão que cai depois da primeira resposta, outro erro que passa, o limite de pedidos ou o disco cheio não trocam nada, e a mensagem diz o que fazer. Há uma exceção: se a lista da versão em uso dá erro e há uma mais nova que serve, a mais nova entra em quem não voltou de versão. Com um app aberto, ela pede para fechar os apps antes de baixar.

**A versão que a pessoa escolheu ao voltar não se perde num conserto.** Se outra entra no lugar dela, isso fica anotado, e a mensagem diz como voltar. Abrir o app do DMG dela a instala, se ela é mais nova que a em uso. Se é mais velha, ou se ela está no GitHub, o menu do programa tem **Voltar à** com o número dela, e nada muda sem o clique: um DMG velho aberto por acaso não desce a versão de ninguém. O mesmo botão aparece acima da lista, se não há uma versão nova. Se há, é ela que aparece ali, porque pode trazer um conserto de segurança. Só essa versão volta assim, e só até a pessoa escolher outra ou instalar uma versão, mesmo a que já usa.

**A conferência só vê o que mudou depois de instalar.** Um Runtime copiado de um app que já chegou estragado é dado como inteiro. A instalação pela linha do Terminal confere a assinatura do app inteiro antes e depois de copiar. Quem arrasta o app do DMG confere com `codesign --verify --deep --strict "/Applications/APK Runtime.app"`: sem nada escrito na tela, ele está inteiro.

**Quem voltou de uma versão a tem no disco.** A procura a pedido compara com a que está em uso, e a oferece; aceita, ela volta sem baixar nada. A procura que a janela faz sozinha não a anuncia: a pessoa saiu dela de propósito.

O Runtime vem em quatro partes, pelo que muda junto. O Chromium sozinho é mais da metade e quase nunca muda. Só se baixa a parte com algum arquivo diferente dos que já estão no disco; as outras são copiadas de lá, e conferidas do mesmo jeito. Uma versão que muda só o nosso código custa 13,3 MB, e não 224.

Trocar uma chave é publicar uma versão que traz a nova. Quem pulou essa versão não reconhece a última, assinada pela nova. Por isso a procura desce, da mais nova para baixo, até uma que uma das chaves daqui assinou, e só anuncia essa. Dela, a pessoa chega à última no segundo pedido. São no máximo 20 versões conferidas, contadas só as publicadas que não são prévia. A API do GitHub, que sem conta aceita poucos pedidos por hora, responde até cem versões num pedido só. De cada uma, a procura lê só a lista assinada, de uns 20 KB, também quando é a janela que procura sozinha; os arquivos do Runtime esperam o clique. Um erro na lista de uma versão passa à seguinte, e é ele que se diz se nenhuma serve, junto com a versão recusada, se há uma, e com o caminho de baixar de novo se tentar outra vez não resolver. Sem erro e sem nenhuma que sirva, a janela diz qual saiu e que o caminho é baixar o APK Runtime de novo.

`voltar` não usa a rede: só vai para a versão guardada, que é a que estava em uso antes da última troca ou, se ela estava estragada, a que já estava guardada. Isso é feito depois de conferir arquivo por arquivo que ela está inteira. A chave do projeto é [uma só, sem cópia](../adr/0045-uma-chave-sem-copia-assina-as-versoes.md). Se ela se perder, quem já instalou não atualiza mais pela janela e baixa o APK Runtime de novo, uma vez. Se vazar, ela sai em duas versões. Ela só é criada na hora da primeira versão: até lá não há chave nenhuma no Runtime, e a procura fica desligada.

## Remover

`remover` apaga os itens do app no Keychain, o Lançador e a Instalação, nessa ordem. Antes de tudo, vê se o macOS deixa tirar o Lançador do lugar: a caixa Bloqueado do Finder impede, e aí nada muda e a mensagem diz o que desmarcar. O Keychain também pode recusar, e por isso vem antes: o app que não saiu continua com o Lançador. Se parar no meio, a Instalação ainda existe para remover de novo. O Runtime fica.

## O que falta para distribuir

O projeto não vai abrir uma conta de desenvolvedor da Apple, pelo custo. Por isso nada é assinado com certificado dela nem notarizado ([Degrau 6](../roadmap/degrau-6-primeira-entrega.md#metas)).

Haverá download público para Mac mesmo assim, de graça, decidido em 2026-12-29: uma linha que a pessoa copia da página do GitHub e cola no Terminal. O que o `curl` baixa não leva a marca de quarentena, e é ela que faz o macOS recusar um app não notarizado. O script está pronto ([o que ele faz](#instalar-por-uma-linha-no-terminal)), e nada foi publicado.

O que a conta mudaria, para quem quiser distribuir com a sua:

1. **Developer ID**, o certificado que a Apple dá a desenvolvedores, e a **notarização** do Runtime. O Lançador criado na máquina do usuário continuaria ad hoc, porque a chave não está lá. Um Lançador notarizado teria de ser montado antes, por app, por quem o distribui.
2. **Fechar o carregamento da `libhost`.** Hoje outro programa que roda como o usuário, fora do sandbox, pode trocar os arquivos do Runtime ou apontar um Lançador para outra pasta, e chegar às senhas do app. Com Developer ID, o Lançador conferiria quem assinou a `libhost` antes de carregá-la ([ADR 0030](../adr/0030-cofre-de-chaves-com-chave-mestra-no-keychain.md#o-que-protege-e-o-que-não)).

Do que qualquer distribuição precisa cuidar:

1. **Estabilidade do Lançador.** Recompilar o programa com outras ferramentas muda a identidade ad hoc. Uma distribuição precisa levar sempre o mesmo binário, ou uma migração das chaves.
2. **A licença do motor de páginas**, que exige que o usuário possa trocar a biblioteca ([licenças](licencas.md)).

## Armadilhas

| Sintoma | Causa | Solução |
|---|---|---|
| O `apk-runtime` passaria a carregar o AppKit para listar os apps | O `host` exporta funções em C, e o ligador as leva, com o que pedem ao sistema, para quem o usa | A rede fica fora da feature `app` do `host`, e o comando é compilado sozinho ([`teste_origem.py`](../../scripts/teste_origem.py)) |
| Build novo derrubava os apps instalados | O Lançador abria o Runtime da pasta de build | Pasta por versão e link ([ADR 0047](../adr/0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md)) |
| O Keychain do usuário não seria achado | O `HOME` já estava trocado pelo do Android na hora da busca | Ler a chave antes de trocar o ambiente ([relatório](../../evidencias/degrau-6/relatorio-produto.md#o-que-deu-errado), [`teste_lancador.py`](../../scripts/teste_lancador.py)) |
| `instalar` preso no desenho do ícone | A VM não terminava quando o `SIGQUIT` chegava ignorado, como em programa iniciado com `&` num script | [Patch 0055](../../patches/art/0055-sinal-ignorado-no-fim-da-vm.patch) |
| O aviso de Runtime apagado não aparecia | O app quebrava antes de desenhá-lo | Aviso por outro processo ([`acompanhante.rs`](../../crates/host/src/acompanhante.rs)) |
| O VoiceOver leria só "Abrir" em cada linha, sem o nome do app | Quem fala por um botão do AppKit é a célula dele, e o rótulo tinha sido posto na vista | Pôr o rótulo na célula ([`pecas.rs`](../../crates/host/src/painel/macos/pecas.rs)) |
| O Encerrar do Dock não chegava ao `terminate:` da aplicação | O AppKit atende o evento de sair do macOS por outro caminho | Tratar o evento ([`macos.rs`](../../crates/host/src/hospedeiro/macos.rs)) |
| ⌘⌫ funcionava no menu e não no botão | O AppKit só reconhece a tecla como `0x08` num item de menu e como `0x7F` num botão | Um código para cada ([`folha.rs`](../../crates/host/src/painel/macos/folha.rs)) |
| O fundo do DMG some no macOS 26.2, segundo quem mantém outras ferramentas | Elas gravam duas referências à imagem, e o Finder tenta primeiro a `pBBk`, que não vale fora do Mac que a fez ([relato](https://github.com/kortix-ai/suna/pull/9194)) | Gravar só o alias ([`pasta_do_dmg.py`](../../scripts/pasta_do_dmg.py)) |
| O `.DS_Store` levaria o nome do disco e a pasta de quem fez o DMG | O alias feito pelo macOS guarda onde o volume e a imagem estão | Tirar essas partes. O teste procura por elas ([`teste_dmg.py`](../../scripts/teste_dmg.py)) |
| Reinstalar o Runtime deixava todos os apps sem ele durante a cópia | A pasta mexida, por exemplo pelo Finder, era apagada antes de a nova existir | Trocar as duas de uma vez ([`runtimes.rs`](../../crates/instalador/src/runtimes.rs)) |

## Números medidos

| O que | Valor | Onde foi medido |
|---|---|---|
| Instalar um Runtime de 482 MB | 1,7 s (no APFS a cópia é um clone) | [ADR 0047](../adr/0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md#o-que-foi-medido), MacBook do projeto, 2026-12-23 |
| Atualizar o Runtime quando só o nosso código muda | 13,3 MB de 224 | [Medida](../../evidencias/instalador/partes.txt), 2026-12-29 |
| O DMG, e o app instalado | 174 MB e 511 MB | [Medida](../../evidencias/instalador/pacote.txt), 2026-12-29 |
| Ler a chave mestra no Keychain | 1 a 3 ms | [ADR 0030](../adr/0030-cofre-de-chaves-com-chave-mestra-no-keychain.md), chaveiro de teste |
| Criar a chave, uma vez por Instalação | cerca de 170 ms | [ADR 0030](../adr/0030-cofre-de-chaves-com-chave-mestra-no-keychain.md), chaveiro de teste |
| Ler a confiança do Mac a cada abertura | 0,12 a 0,14 s | [Degrau 6](../medicoes/degrau-6.md), MacBook de 10 núcleos, arm64 |
| Prazo para o app fechar | 3 s | [`fechamento.rs`](../../crates/host/src/hospedeiro/fechamento.rs) |
| Prazo para o processo sair, com o motor das páginas | 3,3 s | [`fechamento.rs`](../../crates/host/src/hospedeiro/fechamento.rs) |

Tempos de abertura de um app estão em [desempenho](desempenho.md).

## Sem resposta ainda

- Ninguém rodou a linha do Terminal num Mac limpo. O teste a segue até um app aberto, com um servidor local e pastas de teste ([`teste_montar_versao.py`](../../scripts/teste_montar_versao.py)), e passa por cada recusa ([`teste_instalar_sh.py`](../../scripts/teste_instalar_sh.py)). O que ele não vê é o macOS abrir a janela, uma regra de empresa de verdade, e se o macOS pede licença para o Terminal trocar um app que já está em `/Applications`.
- Abrir o Lançador pelo Finder, pelo Dock ou por `open` não tem teste automático, porque tomaria o foco do usuário. Reabrir por eles um app que está fechando é testado até o acompanhante, que no teste só diz o que abriria.
- Encerrar a sessão ou desligar o Mac com um app aberto não foi feito de verdade. O teste entrega ao app o mesmo evento que o macOS manda.
- A escolha de arquivo do macOS e o menu Mais ações aberto não têm teste automático, porque apareceriam na tela: o teste responde à escolha e aciona os itens do menu.
- Os avisos na tela (Runtime apagado, Keychain que recusa) só são lidos no log pelos testes.
- O que o macOS faz com o DMG baixado da internet, sem notarização, não foi provado. Falta uma pessoa abri-lo numa conta nova ([o que conferir](../roadmap/degrau-i-instalador.md#o-pacote-para-baixar)).
- Um app que se numera acima das tags dele no GitHub não é atualizado pelo endereço: a mensagem diz isso, e a versão nova vem de um arquivo.
- A troca de chave de assinatura com prova de rotação, que o esquema 3 permite, é recusada até um app precisar.
- Levar a pasta da Instalação para outro Mac não leva as credenciais, que ficam no Keychain.
- Os testes passaram no macOS 26. Outra versão principal não foi testada.
- Uma atualização interrompida só é concluída por quem passa pelo Instalador ou pela abertura do app. O script de teste que roda o Runtime direto não a conclui.

## Onde ler mais

- [ADR 0027](../adr/0027-lancador-fino-por-app-com-o-processo-no-runtime.md): o Lançador.
- [ADR 0028](../adr/0028-assinatura-do-apk-e-troca-atomica-na-atualizacao.md): assinatura e troca.
- [ADR 0047](../adr/0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md): o lugar do Runtime.
- [Degrau 6](../roadmap/degrau-6-primeira-entrega.md): as metas.
- [`crates/instalador`](../../crates/instalador/src/lib.rs) e [`lancamento.rs`](../../crates/host/src/lancamento.rs): o código.
- [`teste_lancador.py`](../../scripts/teste_lancador.py) e [`teste_runtime.py`](../../scripts/teste_runtime.py): o que é conferido.
