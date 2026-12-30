# Isolamento e segredos de um app Android no macOS

Este guia responde como o Runtime separa um app do resto do computador, onde ele guarda as senhas que o app protege, como o app abre um link no navegador e o que essa separação não promete.

Estado: em `main`, todo app instalado abre sob um perfil de sandbox próprio e guarda chaves num cofre ligado ao Keychain; não há assinatura com certificado da Apple, e um APK malicioso está fora do escopo.

## O problema

No Android, o kernel dá a cada app um usuário próprio, e o sistema decide o que ele alcança. O Runtime não tem esse sistema: o app é um processo do usuário do Mac, com o framework do Android e o código do app juntos. Sem mais nada, esse processo lê tudo o que o usuário lê.

O projeto chama de **Isolado** um app que roda em processo próprio sob o sandbox do sistema operacional (a restrição que o kernel impõe a um processo), com dados próprios e sem estado compartilhado com outros apps. A definição diz também que isso não é garantia de contenção contra um APK malicioso ([glossário](../../GLOSSARY.md)). APK não confiável, cujo autor o usuário não conhece nem controla, está fora do escopo da primeira versão.

Há duas peças antes do sandbox. A **Fachada de sistema** traduz caminhos e ids do Android para pastas do Mac, para que o app veja `/data/data/<pacote>` ([ADR 0012](../adr/0012-caminhos-do-android-no-processo-inteiro.md)). Ela não é uma barreira: roda no mesmo processo que o código do app. A **Instalação** é a cópia do APK e dos dados de um app, separada das outras ([instalar e abrir](instalar-e-abrir.md)).

## Por que um perfil próprio, e não o App Sandbox

O macOS oferece o App Sandbox: um direito escrito na assinatura do programa, que o sistema aplica antes do `main`. A alternativa é o processo aplicar a si mesmo um perfil, um texto que lista o que é permitido e nega o resto, pela função `sandbox_init_with_parameters`. O projeto testou as duas formas com os mesmos apps ([experimento](../pesquisa/sandbox-no-macos.md)). As duas rodaram o ART, a memória executável e os apps de teste.

O App Sandbox perdeu nestes pontos ([ADR 0029](../adr/0029-sandbox-por-perfil-proprio-na-inicializacao.md#considered-options)):

- Sem exceções na assinatura, o processo não lê nem o Runtime nem a Instalação. Com as exceções, ele pode trocar o próprio APK.
- Ele libera o que o projeto não controla: o agente de chaves SSH do usuário, a execução de `/bin/bash` e a procura de qualquer serviço XPC (serviço entre processos do macOS).
- Ele cria um contêiner por app fora da Instalação.

O custo do perfil próprio é real. A Apple não documenta a função e marca a família dela como obsoleta. O Chromium depende dela em todo Mac, o que reduz o risco sem o eliminar. O perfil passa a ser do projeto para manter, e uma versão nova do macOS pode pedir uma regra a mais. O recuo registrado é o App Sandbox.

## Quando o perfil entra em vigor

```mermaid
sequenceDiagram
    participant L as Lançador
    participant K as Keychain
    participant A as acompanhante
    participant P as Processo do app, sob o perfil
    L->>L: Trava a Instalação e prepara as pastas
    L->>K: Lê ou cria a chave mestra
    L->>A: Cria o processo de fora do sandbox
    L->>P: Aplica o perfil e carrega a VM
    P->>A: Endereço da web, por um pipe
```

O **Lançador** é o `.app` fino de cada app, com o nome e o ícone dele ([ADR 0027](../adr/0027-lancador-fino-por-app-com-o-processo-no-runtime.md)). Ele carrega a camada de hospedeiro do Runtime, que faz a abertura em [`lancamento.rs`](../../crates/host/src/lancamento.rs). O processo que o usuário abriu vira o processo do app. O perfil é aplicado antes de carregar a VM e qualquer código do app ([`sandbox.rs`](../../crates/host/src/sandbox.rs)). Os processos filhos o herdam, e não há como sair dele.

O comando que abre um app instalado passa pelo mesmo caminho. O script `executar` do pacote, que os testes usam para programas soltos, não aplica o sandbox ([ADR 0027](../adr/0027-lancador-fino-por-app-com-o-processo-no-runtime.md#como-funciona)).

## O que o perfil barra e o que ele deixa

O perfil está em [`perfil.sb`](../../crates/host/src/sandbox/perfil.sb) e começa por negar tudo.

| Assunto | Permitido | Negado |
|---|---|---|
| Arquivos | Ler o Runtime, o Lançador e a Instalação | A pasta do usuário e as outras Instalações |
| Escrita | `dados/`, `dados-de-aparelho/`, `cofre/` e a pasta temporária da Instalação | O APK, as bibliotecas e o registro da Instalação |
| Rede | Saída por IP e resolução de nomes | Porta de escuta |
| Soquete local | Só na pasta temporária | Os de fora, como o do agente de chaves SSH |
| Serviços do macOS | Uma lista por nome: janela, fontes, teclado, área de transferência, estado da rede, compilador de shaders | A procura livre de serviços, inclusive os de permissão do usuário |
| Programas | Os do Runtime e o Lançador | Os demais |
| Keychain | Nada | Tudo |

As pastas de escrita não podem sair do lugar nem virar link para outra. Isso importa porque o Instalador lê e grava na Instalação fora do sandbox, e ele também não segue link simbólico de dentro dela.

**Cada regra tem um caso permitido e um negado.** O teste aplica o perfil a um programa de sonda e roda a mesma lista sem sandbox. O que o perfil nega precisa funcionar lá, ou a recusa não provaria nada ([`teste_sandbox.py`](../../scripts/teste_sandbox.py)). Vale copiar essa forma.

**O que o app ainda alcança**, e o projeto aceita ([ADR 0029](../adr/0029-sandbox-por-perfil-proprio-na-inicializacao.md#o-alcance-que-fica-aceito)):

- A rede inteira, inclusive serviços deste Mac em `localhost`. O App âncora, Orca Mobile, precisa disso para falar com o programa de desktop dele.
- A área de transferência do usuário.
- Saber se um arquivo existe, para um caminho que ele já conheça, sem ler.
- Os serviços do macOS citados no perfil.

Uma página no WebView (o navegador embutido do app) roda sem o sandbox do Chromium, porque um sandbox não se aplica por cima de outro. Ela alcança o mesmo que o app ([WebView sobre CEF](webview-sobre-cef.md)). Isso valeria igual com o App Sandbox.

## A rede não é fechada pelo sandbox

Até o Degrau 6 (a etapa da primeira entrega), o processo não devia ter rede. O sandbox foi recusado para isso: ele responde `EPERM`, que o Android traduz como falta da permissão INTERNET, e o app recebe `SecurityException` e encerra. A regra ficou na libc de fachada, por onde passa o código do Android ([ADR 0039](../adr/0039-processo-sem-rede-na-libc-de-fachada.md)).

O [ADR 0042](../adr/0042-rede-do-app-pela-libc-de-fachada-e-pelo-estado-do-mac.md) substituiu aquele. Hoje o app aberto pelo usuário tem a rede do Mac, só de saída, e o app aberto por um teste alcança só o próprio computador. A permissão INTERNET é lida do manifesto. A libc de fachada recusa escutar, e o sandbox também. Certificados e a confiança do Mac estão em [rede e certificados](rede-e-certificados.md).

O macOS também pergunta, por app, se ele pode falar com a rede local. Para a resposta ser de um app só, o Instalador dá a cada Lançador um UUID de executável próprio ([ADR 0044](../adr/0044-rede-local-e-o-uuid-de-cada-lancador.md)). Sem isso, a cópia do mesmo programa levava o mesmo UUID a todos os apps. O aviso em si não foi provocado em teste.

## O cofre de chaves: a operação no processo, a chave mestra no Keychain

`AndroidKeyStore` é o cofre de chaves do Android: o app pede uma chave e a usa sem guardar o segredo em arquivo. O Keychain é o cofre de senhas do macOS. O Runtime usa o provedor do próprio framework, sem mudança, e atende o serviço que está por baixo dele, o `keystore2` ([ADR 0030](../adr/0030-cofre-de-chaves-com-chave-mestra-no-keychain.md)).

O primeiro obstáculo foi o sandbox. Usar o chaveiro de login sob o perfil só funciona liberando a escrita no arquivo inteiro, com todas as senhas do usuário ([medição](../pesquisa/sandbox-no-macos.md#keychain)). A solução:

1. Cada Instalação tem uma **chave mestra** de 32 bytes aleatórios num item do Keychain.
2. O Lançador a lê, ou cria na primeira abertura, **antes** de aplicar o perfil. O app nunca chama o Keychain.
3. Cada chave do app é derivada da mestra, de um sal, do nome e das regras, com HKDF (uma função de derivação de chaves). Em disco ficam nome, regras e sal. Nenhum segredo, nem cifrado.
4. As operações são feitas pela BoringSSL, biblioteca de criptografia do Runtime, e as regras da chave são conferidas a cada uma.

O Keychain separa os itens pela identidade de código do programa, e não pelo sandbox. Por isso cada app tem o seu Lançador, com identificador próprio, e a assinatura cobre só o que nunca muda para aquele app. Se cobrisse nome ou ícone, atualizar o app mudaria a identidade, e a credencial antiga deixaria de abrir.

O cofre atende AES em modo GCM, o que o App âncora usa. O resto (RSA, curvas elípticas, HMAC, StrongBox, autenticação do usuário) é recusado com o código de erro do Android. O nível de segurança informado ao app é `SOFTWARE`.

**A falha mais perigosa é parecer que a chave sumiu.** Quando o serviço devolve um erro do `keystore2`, o framework responde ao app que a chave não existe, e o `expo-secure-store` apaga o valor. Um Keychain trancado apagaria a credencial. Por isso o cofre que não abre lança `IllegalStateException`, não cria uma mestra nova e não mexe no arquivo das chaves ([testes](../../scripts/teste_cofre.py)). A leitura roda sem diálogo do macOS.

**O que o cofre protege:** as credenciais de um app contra os outros apps do Runtime e contra quem só lê arquivos, como uma cópia da Instalação, um backup ou outro Mac.

**O que ele não protege:** um programa que já roda como o usuário, fora do sandbox, pode trocar arquivos que o Lançador carrega e receber a chave com a identidade dele. A assinatura local não fecha isso. A assinatura com Developer ID, o certificado que a Apple dá a desenvolvedores, fecharia a parte do Runtime, e não será feita: o projeto não vai abrir a conta, pelo custo ([Degrau 6](../roadmap/degrau-6-primeira-entrega.md#metas)). O código do app também roda no mesmo processo que as chaves: o cofre não esconde do app as chaves dele.

## Abrir um link sem dar ao app o poder de abrir qualquer coisa

No macOS, abrir um endereço pede a permissão `lsopen`, que não se restringe a `http` e `https`. Com ela, o app abriria também arquivos e programas, inclusive um que ele mesmo gravasse. Chamar o comando `open` não funciona: o processo filho herda o sandbox.

A solução é um processo pequeno fora do sandbox, o `acompanhante`, que o Lançador cria antes de aplicar o perfil e que recebe endereços por um pipe ([ADR 0031](../adr/0031-endereco-da-web-aberto-fora-do-sandbox.md), [`acompanhante.rs`](../../crates/host/src/acompanhante.rs)). Como o código nativo do app escreve nesse pipe sem passar por regra nenhuma, o processo de fora confere tudo de novo:

- O endereço é `http` ou `https`, sem usuário nem senha, de um servidor público. Este Mac e as redes privadas ficam de fora.
- O app está em primeiro plano, e o usuário clicou ou digitou nele há menos de 2 segundos.
- Uma ação abre um endereço só, e o navegador é o padrão do Mac.

Pelo mesmo pipe, um app que está fechando pede que o abram de novo, quando o usuário o reabre antes de o processo sair ([ADR 0046](../adr/0046-motor-das-paginas-desliga-depois-de-a-janela-sumir.md)). O processo de fora só abre o Lançador de que o app saiu, uma vez, e o caminho dele não vem do app.

O que sobra para um app hostil: abrir uma página pegando carona num clique, com os cookies do usuário no navegador. A regra confere o endereço pedido, e não para onde o servidor redireciona. Os testes usam um navegador falso ou só leem o log ([`teste_navegador.py`](../../scripts/teste_navegador.py)).

## O que as revisões acharam

O projeto passa as peças sensíveis por revisão independente. O que ela achou e foi corrigido antes ou depois de entrar:

- A primeira versão do perfil tinha quatro aberturas. As provas delas entraram na sonda do teste ([experimento](../pesquisa/sandbox-no-macos.md)).
- A primeira versão do cofre tinha sete defeitos. O pior: a variável `HOME` já estava trocada quando o Lançador procurava o Keychain, e o do usuário não seria achado. Os testes não viam, porque usavam um chaveiro por caminho ([relatório](../../evidencias/degrau-6/relatorio-produto.md#o-que-deu-errado)).
- Na rede, um certificado de servidor aceito no Mac podia virar autoridade certificadora dentro do app ([revisão](../../evidencias/degrau-6/relatorio-da-rede.md#revisão-da-rede-2026-12-23)).

## Armadilhas

| Sintoma | Causa | Solução |
|---|---|---|
| O Lançador não acharia o Keychain do usuário, e os testes passavam | `HOME` já trocada na hora da procura; os testes usavam um chaveiro por caminho | Ler a chave antes de trocar o ambiente, com teste que falha se a ordem voltar ([relatório](../../evidencias/degrau-6/relatorio-produto.md#o-que-deu-errado)) |
| Um comando de teste poderia abrir um diálogo de senha na tela | O chaveiro de teste trancava sozinho em 5 minutos ou com o Mac dormindo | Criar sem tranca e falhar antes do comando ([relatório](../../evidencias/degrau-6/relatorio-produto.md#o-que-deu-errado)) |
| Um núcleo ocupado em 31% a 41% depois da primeira tecla num campo | O AppKit tentava listar senhas salvas por um processo que o perfil barra | Desligar a oferta ([`macos.rs`](../../crates/host/src/hospedeiro/macos.rs)) |
| Leitores de tela e automação não veem a janela do app | O perfil nega a pergunta que o app faz ao macOS sobre a permissão do leitor | Fica negado no produto; só uma opção de teste libera ([pesquisa](../pesquisa/sandbox-no-macos.md#a-leitura-da-janela-por-outros-programas)) |
| Uma classe do app rodava sem verificação do bytecode | O patch decidia pelo carregador de classes, que o app também usa | Decidir pelo arquivo DEX da classe ([`art/0066`](../../patches/art/0066-verificar-so-as-classes-do-app.patch)) |
| Um certificado de servidor virava autoridade certificadora dentro do app | Certificado aceito no Mac entrava na lista sem dizer que é autoridade | Só entra autoridade que pode assinar ([revisão](../../evidencias/degrau-6/relatorio-da-rede.md#revisão-da-rede-2026-12-23)) |

## Números medidos

Os números são do MacBook do projeto, com macOS 26.

| O que | Valor | Onde foi medido |
|---|---|---|
| Ler a chave mestra no Keychain | 1 a 3 ms | chaveiro de teste ([ADR 0030](../adr/0030-cofre-de-chaves-com-chave-mestra-no-keychain.md#consequences)) |
| Criar a chave mestra, uma vez por Instalação | cerca de 170 ms | idem |
| Memória do processo `acompanhante`, parado | 6,7 MB | 2026-12-23 ([ADR 0031](../adr/0031-endereco-da-web-aberto-fora-do-sandbox.md#consequences)) |

## Sem resposta ainda

- O perfil e o cofre foram provados só no macOS 26.
- Acessibilidade: o VoiceOver não lê a janela de um app sob o perfil, e as Views do Android ainda não são expostas a ele.
- O cofre com o chaveiro real do usuário não é exercitado por teste automático, que usa um chaveiro próprio.
- Developer ID e notarização (a conferência que a Apple faz antes de distribuir) ficam de fora, porque pedem a conta da Apple. O direito `disable-library-validation` continua na assinatura.
- Levar a pasta da Instalação para outro Mac não leva as credenciais.
- Se o programa do Lançador mudar numa versão do Runtime, a identidade ad hoc (assinatura sem certificado) muda, e a chave deixa de abrir. A migração não existe ([ADR 0030](../adr/0030-cofre-de-chaves-com-chave-mestra-no-keychain.md#consequences)).
- Uma entrada apagada do arquivo de chaves pode ser reposta por quem guardou uma cópia. O Android impede isso com hardware.
- Conter um APK malicioso não é objetivo desta versão.

## Onde ler mais

- [ADR 0029: sandbox por perfil próprio](../adr/0029-sandbox-por-perfil-proprio-na-inicializacao.md)
- [Experimento: App Sandbox ou perfil próprio](../pesquisa/sandbox-no-macos.md)
- [ADR 0030: cofre de chaves](../adr/0030-cofre-de-chaves-com-chave-mestra-no-keychain.md)
- [ADR 0031: endereço da web fora do sandbox](../adr/0031-endereco-da-web-aberto-fora-do-sandbox.md)
- [Perfil de sandbox](../../crates/host/src/sandbox/perfil.sb) e [abertura do app](../../crates/host/src/lancamento.rs)
- [Degrau 6: primeira entrega](../roadmap/degrau-6-primeira-entrega.md)
