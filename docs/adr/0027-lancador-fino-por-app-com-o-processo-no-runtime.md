---
status: accepted
---

# Lançador fino por app, com identidade própria, e o processo do app numa biblioteca do Runtime

O Lançador de uma Instalação é um pacote `.app` do macOS com o nome e o ícone do app. O executável dele é uma cópia pequena do mesmo programa (`glue/processo/lancador.c`), assinada para cada app com o identificador dele. Ele lê nos recursos do pacote onde estão o Runtime e a Instalação, carrega do Runtime a camada de hospedeiro (`libhost`) e entrega o processo a ela: o processo que o usuário abriu é o processo do app. Aceito pelo dono do projeto em 2026-12-23.

## O que os experimentos mostram

- **[F]** O Keychain separa os itens pela identidade de código de quem os gravou, e não pelo sandbox: dois processos do mesmo executável leem os itens um do outro ([sandbox no macOS](../pesquisa/sandbox-no-macos.md)). Um executável comum a todos os apps não os isola.
- **[F]** O Dock, o Finder e o alternador de apps mostram o pacote do executável do processo que abriu a janela. Um processo filho com o executável do Runtime apareceria como outro app.
- **[F]** Sem Developer ID, a identidade é o resumo da assinatura, que cobre o executável, o `Info.plist` e os recursos. Se algum deles muda na atualização do app, o Lançador refeito não lê mais o que o anterior gravou. Se só o que nunca muda é assinado, o item continua legível depois da atualização, e outro app segue barrado.
- **[F]** Com o executável assinado sozinho, sem o `Info.plist`, o macOS não confia no identificador e o mostra vazio (`lsappinfo`). Com o `Info.plist` assinado e os recursos postos depois, ele mostra o identificador, e o nome que está em `InfoPlist.strings`.
- **[F]** Sob o perfil de sandbox ([ADR 0029](0029-sandbox-por-perfil-proprio-na-inicializacao.md)), usar o chaveiro de login pede leitura e escrita do arquivo inteiro dele, com o que o app poderia apagar as senhas do usuário.

## Como funciona

- **O executável** só liga o CoreFoundation. Chama uma função, `host_lancamento_abrir` (`crates/host/include/host/lancamento.h`), cuja assinatura fica estável: um Lançador antigo abre um Runtime novo. Se o Runtime não está lá, se o caminho dele não é absoluto, ou se o app já está aberto, diz o motivo na saída de erro e, quando foi o Finder ou o Dock que o abriu, num aviso.
- **Exceção à libc de fachada.** O [ADR 0012](0012-caminhos-do-android-no-processo-inteiro.md) protege o código que veio do Android, e o Lançador não tem nenhum: roda antes de a `libhost` existir no processo, e é ele que a carrega. Por isso o executável importa da libc do sistema `dlopen` e `dlerror`, e nada mais da lista daquele ADR. `scripts/teste_libc_de_fachada.py` aceita exatamente as duas, só nesse arquivo, e falha se ele ligar uma biblioteca do build ou um objeto que não seja o dele. O `processo-do-app` não precisa da exceção: liga a `libhost`, que carrega o resto.
- **De onde vem o caminho do Runtime.** De `abertura.plist`, nos recursos do Lançador, que o perfil de sandbox deixa o app ler e não gravar: `scripts/teste_lancador.py` confere isso no processo do app aberto.
- **Sem opções.** O Lançador só aceita o modo da janela. Nada na linha de comando dele muda código, pasta ou chaveiro: quem o roda, roda com a identidade a que o Keychain entrega a chave do app. O executável de teste, que aceita, não vai no pacote.
- **O limite.** `abertura.plist` fica fora da assinatura, e a validação de bibliotecas está desligada. Um programa que já roda como o usuário, fora do sandbox, pode apontar o Lançador para uma `libhost` ou uma Instalação dele e receber a chave do app. A identidade separa um app do outro, e não o app de quem já controla a conta. O [ADR 0030](0030-cofre-de-chaves-com-chave-mestra-no-keychain.md) diz o que a D6.10 precisa fechar.
- **A abertura** (`crates/host/src/lancamento.rs`) faz dentro do processo o que o `executar`, um script do bash, faz por fora: prende a trava da Instalação na entrada padrão, conclui uma troca de APK interrompida, esvazia a pasta temporária da Instalação e troca o ambiente do processo pelo do Android. Um teste confere que os dois entregam o mesmo ambiente e os mesmos argumentos. Aplica então o sandbox do app e só depois carrega a `libprocesso-do-app`, que tem o que era o executável `processo-do-app`: as bibliotecas do Android usam a fachada de sistema ao carregar, e assim nenhuma delas roda fora do sandbox.
- **O comando `apk-runtime executar`** abre pelo Lançador da Instalação ou, se ela não tem um, usa a mesma abertura pelo executável do Runtime: não há como abrir um app instalado sem o sandbox. O `executar` do pacote fica para os programas da VM e os testes.
- **O ícone** é desenhado pelo próprio framework do Android, dentro do Runtime (`IconeDoApp`), sem carregar código do app: vale para imagem, vetor e ícone adaptável, na grade de ícones do macOS.
- **A geração** (`crates/instalador/src/lancador.rs`) monta o pacote ao lado e o põe no lugar inteiro. O identificador é `apkruntime.app.<pacote>`, com `_` trocado por `-`. Dois apps com o mesmo nome ficam lado a lado, o segundo com o pacote no nome. O Instalador só troca ou apaga um `.app` que diz abrir aquela Instalação. Atualizar e voltar refazem o Lançador.
- **Onde fica.** Na pasta `Applications` do usuário, sem privilégio de administrador. Com `--raiz`, nenhum Lançador é criado sem `--lancadores`: os testes nunca tocam a pasta do usuário.
- **A assinatura** cobre o executável e o `Info.plist`, que só tem o que nunca muda para aquele app. O nome, o ícone e os caminhos do Runtime e da Instalação ficam nos recursos, postos depois. A identidade não muda com a atualização, com outro nome nem com a mudança de uma pasta: só se o próprio programa do Lançador mudar no Runtime. Em troca, `codesign --verify` no `.app` acusa os recursos a mais, e uma edição deles não é detectada. Eles estão na pasta do usuário e não são código, mas dizem de que pasta o Runtime é carregado: quem já roda programas como o usuário, fora do sandbox, pode fazer o Lançador carregar outro.
- **Credenciais.** O que o app guarda fica cifrado em `dados/`, com chaves derivadas de uma chave mestra por Instalação no chaveiro de login, num item cujo serviço é o identificador do Lançador. O Lançador lê ou cria a chave antes de aplicar o perfil de sandbox, e o app não acessa o Keychain. O cofre de chaves do Degrau 5 (D5.5) a usa ([ADR 0030](0030-cofre-de-chaves-com-chave-mestra-no-keychain.md)). A remoção apaga todos os itens com aquele serviço.

## Considered Options

- **Executável fino que carrega o Runtime (escolhida).**
- **Um `.app` com um script que chama o `executar`:** recusada. O processo do app seria o do Runtime, com o nome e o ícone dele no Dock, e o mesmo dono de Keychain para todos os apps.
- **O Runtime inteiro dentro de cada `.app`:** recusada. São 197 MB por app, e atualizar o Runtime pediria refazer todos. Fica possível para o Dono do app que quiser distribuir um pacote só.
- **Lançador ligado à `libhost`, com o caminho do Runtime gravado no executável:** recusada. Dispensaria a exceção à libc de fachada, mas o caminho entraria na assinatura: mudar o Runtime de pasta mudaria a identidade do Lançador, e o app perderia a chave que está no Keychain.
- **Ícone por decodificadores próprios de WebP, PNG e vetor:** recusada. Repetiria, com menos fidelidade, o que o framework já faz.

## Consequences

- Se a pasta do Runtime mudar de lugar, os Lançadores precisam ser refeitos: `atualizar` com o mesmo APK faz isso.
- **O notarizado é o Runtime, e não o Lançador.** A máquina do usuário não tem a chave Developer ID, então o Lançador feito ali tem assinatura ad hoc. O macOS o aceita porque ele não tem a marca de quarentena, que o gerador tira do pacote. Um Lançador notarizado só existe se for montado antes, por app, por quem distribui o app; nele a assinatura cobre o pacote inteiro, e a identidade para o Keychain passa a ser o identificador com o Team ID.
- Sem Team ID comum ao Runtime e ao Lançador, o processo precisa do direito `disable-library-validation`.
- Uma versão do Runtime que mude o programa do Lançador muda a identidade de todos os Lançadores refeitos com ela. O programa foi feito para não mudar; se mudar, a chave mestra precisa ser regravada pelo Lançador antigo antes da troca.
- A pasta temporária do app fica dentro da Instalação (`temporaria/`), e não na do usuário. O soquete do CEF tem limite de 104 bytes de caminho, e a frente WebView precisa contar com isso ao escolher a pasta dele.

## Nota de 2026-12-23, depois do aceite

- **O nome ao lado de um app do Mac.** Se um app do Mac já tem o nome do app Android, o Lançador se chama "<Nome> (Android)", no arquivo e no que o macOS mostra. Contam os apps das pastas do usuário e do sistema, com as subpastas, pelo nome do arquivo e pelo exibido. O pacote no nome continua a distinguir dois apps Android com o mesmo nome. O nome fica fora da assinatura, e mudar de nome não muda a identidade.

## Nota de 2026-12-24

- **O caminho do soquete do CEF.** O limite de 104 bytes, citado em Consequences, não atrapalhou: o Chromium encontra os auxiliares com a pasta temporária dentro da Instalação ([Degrau 4](../roadmap/degrau-4-webview.md#descobertas)).
- **O tamanho do Runtime.** Os 197 MB citados são de antes do CEF. Com ele, são 480 MB, e o argumento contra um Runtime por app fica mais forte ([medições](../medicoes/degrau-4.md)).
