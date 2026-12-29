---
status: accepted
---

# O app some na hora, e o processo desliga o motor das páginas antes de sair

Ao fechar um app, a janela some no pedido. O processo continua sem janela até o motor das páginas gravar o que elas guardaram e desligar por inteiro, num prazo de 3,3 s contado do pedido. Quem passa dele sai com o que estiver feito. Direção dada pelo coordenador e aceita pelo dono do projeto em 2026-12-29.

## O que se perdia

O app saía com o motor ligado. O Chromium não grava na hora: leva o `localStorage` ao disco cinco segundos depois da escrita e os cookies em até trinta ([`local_storage_impl.cc`](https://chromium.googlesource.com/chromium/src/+/refs/tags/158.0.8127.108/components/services/storage/dom_storage/local_storage_impl.cc), [`sqlite_persistent_cookie_store.cc`](https://chromium.googlesource.com/chromium/src/+/refs/tags/158.0.8127.108/net/extras/sqlite/sqlite_persistent_cookie_store.cc)). O que a página gravava logo antes de fechar sumia ([medida](../medicoes/degrau-4.md#2026-12-29-o-que-a-página-guarda-ao-fechar)).

**No Android é igual, e lá não se perde.** O `onPause` do WebView só diz à página que ela não aparece, e nem ele nem o `onStop` gravam nada ([`AwContents.java`](https://chromium.googlesource.com/chromium/src/+/refs/tags/158.0.8127.108/android_webview/java/src/org/chromium/android_webview/AwContents.java)). O processo do app é que continua vivo depois de a Activity terminar, e as gravações acontecem na hora delas. O Runtime já chamava `onPause`, `onStop` e `onDestroy` na ordem certa. Faltava o tempo que o Android dá depois.

## Como funciona

1. **O pedido.** O botão da janela, o Cmd+Q, o `SIGTERM` e o evento de sair do macOS chegam a [`fechamento.rs`](../../crates/host/src/hospedeiro/fechamento.rs). A janela some, o app sai do Dock e devolve o teclado ao app de trás. O prazo começa a contar.
2. **O ciclo de vida** da Activity, como antes, em até 3 s.
3. **O fim do processo.** `System.exit`, uma exceção não tratada e o fim do prazo do ciclo de vida passam pela mesma função, que a VM chama no lugar do `_exit` dela pela opção `exit` da API de invocação de JNI. Sem patch no ART.
4. **O motor** grava os cookies, fecha as páginas e desliga ([`motor.cc`](../../glue/cef/motor.cc)). O processo sai quando ele termina, ou no fim do prazo.

Um app que nunca abriu um `WebView` não tem motor, e sai como antes.

**O evento de sair do macOS** é o que chega do Dock, do fim da sessão e do desligamento. O AppKit não o leva a `terminate:`: o tratador dele pergunta ao app e, enquanto a resposta não vem, roda outro laço por dentro, de onde o motor não consegue sair. Responder que não sai interromperia o desligamento do Mac. O Runtime trata o evento ele mesmo e responde na hora. O macOS espera o processo.

## Abrir de novo enquanto o antigo grava

O processo antigo mantém a Instalação presa até sair: dois processos nunca gravam nela ao mesmo tempo. Ao começar a fechar, ele prende também um segundo arquivo, `fechando`. Quem quer a Instalação e a acha presa olha esse arquivo: preso, espera; solto, o app está aberto, e a recusa é na hora ([`uso.rs`](../../crates/instalacao/src/uso.rs)). Vale para abrir, atualizar, voltar e remover.

São duas travas, e não uma que passa de exclusiva a compartilhada, porque a troca solta antes de prender. O app de um Runtime anterior não conhece a segunda e conta como aberto até sair.

**Pelo Finder ou pelo Dock** há outro obstáculo. Enquanto o processo antigo vive, o macOS não cria outro: manda a ele um pedido de reabrir, mesmo que ele não apareça no Dock. O antigo repassa o pedido ao [acompanhante](0031-endereco-da-web-aberto-fora-do-sandbox.md), que está fora do sandbox e abre outro processo do Lançador na mesma hora. O novo espera a Instalação já como app que está abrindo.

O acompanhante não confia no app. Ele só abre o Lançador de que aquele processo saiu, cujo caminho recebeu antes de o perfil valer, e uma vez por processo.

## Considered Options

- **Gravar sem desligar:** recusada pelo coordenador. Fechar as páginas e gravar os cookies salvou os cookies em 18 de 18, mas o `localStorage` só em 13. O CEF não tem função para gravá-lo.
- **Gravar no `onPause` ou no `onStop`:** recusada. O Android não faz, não cobre `System.exit` nem a exceção, e custaria disco a cada troca de foco.
- **Pedir ao Chromium que grave mais depressa** (`enable-aggressive-domstorage-flushing`): recusada. Ainda deixa um segundo de perda, não cobre os cookies e grava mais o tempo todo.
- **Esperar com a janela na tela:** recusada. A pessoa veria o app travado.
- **Demorar a dizer que o app está aberto, sem distinguir os casos:** recusada. Quem tenta remover um app aberto esperaria segundos por uma recusa certa.

## Consequences

- O processo vive mais depois de a janela sumir: 0,71 s na mediana, contra 0,53 s, num app com página aberta ([medida](../medicoes/degrau-4.md#2026-12-29-o-que-a-página-guarda-ao-fechar)). A meta de nenhum processo 5 s depois de fechar continua.
- As outras threads do app continuam rodando nesse tempo. No Android também, até o sistema encerrar o processo.
- Perde-se o que o motor não gravar em 3,3 s, com o Mac muito ocupado, e o que o usuário força: `SIGKILL` e o Forçar Encerrar.
- `Runtime.halt` e o `exit` chamado por uma biblioteca nativa do app saem sem passar por aqui.
- Um app pode pedir ao acompanhante para abrir de novo ao ser fechado, uma vez por processo. Só abre a si mesmo, no mesmo sandbox.

## Nota de 2026-12-29, depois do aceite

**O `localStorage` ainda se perdia com o app preso.** Um app que trava, ou demora a terminar, gasta os 3 s dele, e ao motor sobravam 0,3 s. Fechar as páginas, que é o que leva o `localStorage` ao disco, espera a GPU e a thread principal. Em 6 de 165 fechamentos isso não coube, e uma vez na verificação completa ([medida](../medicoes/degrau-4.md#2026-12-29-o-app-preso-ao-fechar)).

O `localStorage` não está no motor. Está no serviço de armazenamento, um processo à parte, que o grava assim que o processo da página acaba. No fim do prazo, o Runtime encerra o processo da página e dá 100 ms ao serviço antes de sair ([`motor.cc`](../../glue/cef/motor.cc)). Isso vale também com o motor travado. Os 100 ms saem do prazo de 3,3 s, que não muda.

- **Recusado, começar a desligar o motor aos 2 s, ao lado do app:** fecharia páginas que um app lento ainda pode usar no `onPause`, e com a máquina ocupada as páginas às vezes levavam mais de 1 s para fechar.
- **O que ainda se perde no fim do prazo:** os cookies dos últimos 30 s, se a thread principal estiver travada, e o que a página gravaria ao ouvir que vai fechar.
