---
status: accepted
---

# Isolamento por um perfil de sandbox próprio, aplicado na inicialização

Cada app roda sob um perfil de sandbox nosso, que o processo aplica a si mesmo antes de carregar a VM e qualquer código do app. O que não está escrito no perfil é negado. Decidido pelo dono do projeto no portão P3, em 2026-12-22, entre o perfil próprio e o App Sandbox da Apple. Ele decidiu sabendo que a Apple considera a função obsoleta e sem suporte, que o perfil estava sendo corrigido, que o Keychain sob o perfil ainda não estava provado e que o Lançador criado no Mac do usuário não é notarizado.

O experimento que sustenta a decisão, com o que foi e o que não foi medido, está em [sandbox no macOS](../pesquisa/sandbox-no-macos.md).

## O perfil

- **Arquivos.** O Runtime, o Lançador e a Instalação, só para leitura. Escrita só dentro de `dados/`, `dados-de-aparelho/` e da pasta temporária, e essas pastas não saem do lugar nem viram link: o app não troca o próprio APK, as bibliotecas nem o registro, que o Instalador lê fora do sandbox. O Instalador também não segue link simbólico de dentro de uma Instalação.
- **Rede.** Saída por IP e resolução de nomes. Nenhuma porta de escuta. Soquete do sistema de arquivos, só na pasta temporária.
- **Serviços do macOS.** Pelo nome, um a um: janela, fontes, teclado, área de transferência, estado da rede e o compilador de shaders do Metal, para o CEF. A procura livre de serviços XPC, que o perfil base da Apple traz, volta a ser negada.
- **Preferências.** Nenhuma de outro app. As gerais, como o idioma, o macOS dá a qualquer processo.
- **Programas.** Só os do Runtime e o Lançador.
- **Keychain.** Nenhum acesso sob o perfil. O Lançador lê a chave mestra da Instalação antes de aplicá-lo ([ADR 0027](0027-lancador-fino-por-app-com-o-processo-no-runtime.md)).

## O alcance que fica aceito

Um app comprometido, ou uma página que explore um defeito do WebView, ainda alcança: a rede inteira, inclusive serviços deste Mac em `localhost`, porque o Orca desktop está lá; a área de transferência do usuário, porque o pareamento cola o código dela; e, para um caminho que ele já conheça, saber se o arquivo existe, sem ler. O glossário já diz que Isolado não é contenção contra um APK malicioso.

O renderizador do CEF roda sem a sandbox do Chromium, que não se aplica por cima de outra: ele alcança o mesmo que o app. Isso valeria igual com o App Sandbox.

## O risco da função

`sandbox_init_with_parameters` não tem documentação, e a Apple marca a família dela como obsoleta e diz que perfis escritos assim não têm suporte. O Chromium depende dela em todo Mac. O experimento é só do macOS 26. Uma versão do macOS que mude o perfil base ou um serviço aparece como falha nos testes da D6.8, com um caso permitido e um negado por regra.

**Recuo:** o App Sandbox. O experimento mostra o `hello-kotlin` inteiro e o CEF rodando sob ele, com exceções na assinatura para as pastas e para a porta de encontro do CEF. A troca é no ponto único em que o perfil é aplicado, mais a assinatura do Lançador.

## Considered Options

- **Perfil próprio na inicialização (escolhida).**
- **App Sandbox:** recusada, e fica de recuo. Precisa de exceções escritas na assinatura de cada Lançador, cria um container por app fora da Instalação, e libera o que não controlamos: por ele o processo fala com o agente de chaves SSH do usuário, executa `/bin/bash` e procura qualquer serviço XPC.
- **Só a fachada de sistema:** recusada. Ela dá ao app o layout do Android e recusa caminhos de fora, mas roda no mesmo processo que o código do app.

## Nota de 2026-12-24

O perfil deixa escrever também em `cofre/`, a pasta das chaves do app, com as mesmas regras de `dados/`: ela não sai do lugar nem vira link ([ADR 0030](0030-cofre-de-chaves-com-chave-mestra-no-keychain.md), [`perfil.sb`](../../crates/host/src/sandbox/perfil.sb)).
