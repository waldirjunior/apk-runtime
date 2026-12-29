---
status: proposed
---

# Duas chaves assinam as versões do Runtime, e uma delas fica fora do Mac

O Runtime aceita uma versão nova se a lista de arquivos dela foi assinada por **uma de duas chaves**: a do dia a dia, no chaveiro de quem publica, e a de reserva, num arquivo de chaveiro num pen drive guardado em outro lugar. O [ADR 0049](0049-instalador-para-baixar-com-janela-e-origem-de-versoes.md#3-a-atualização-do-runtime) já decidiu que há uma chave do projeto. Falta decidir o que acontece quando ela se perde ou vaza.

**É decisão do dono do projeto, e tem de vir antes da primeira versão pública.** O Runtime que alguém instala só confia nas chaves que ele traz. Uma chave que não estava nele não serve depois.

## O que está pronto

O código aceita quantas chaves houver em [`chaves-das-versoes`](../../compilacao/pacote/chaves-das-versoes), um arquivo do pacote. Hoje não há nenhuma, e sem chave a procura por versão nova do Runtime fica desligada. Nenhuma chave de verdade foi criada.

## O que muda em cada caso

| | Uma chave | Duas chaves (proposta) |
|---|---|---|
| **A chave se perde** | Quem já instalou não atualiza mais pela janela. Cada pessoa tem de baixar o DMG de novo, uma vez, e o projeto não tem como avisá-la pela janela | A versão seguinte é assinada com a de reserva e já traz uma chave nova. Ninguém percebe |
| **A chave vaza** | Não há como tirá-la dos Runtimes instalados. Todos têm de baixar o DMG de novo | A versão seguinte, assinada com a de reserva, tira a que vazou. Quem atualiza fica protegido. Quem ainda não atualizou continua exposto até atualizar |
| **As duas se perdem** | — | O mesmo que perder a única |
| **Custo** | Nenhum | Um pen drive com senha, guardado fora, e cerca de 15 minutos, uma vez. Uma vez por ano, conferir que ele ainda abre |

**O que um vazamento permite, nos dois casos.** Só a chave não basta: a pessoa mal-intencionada também precisa publicar no nosso repositório do GitHub. Com as duas coisas, ela entrega um programa dela a quem clicar em atualizar. Só com o repositório, sem a chave, a versão é recusada depois do clique.

O número protege em parte: uma versão velha, assinada de verdade quando saiu, é recusada, porque o número tem de passar do de todas as que já estão no computador.

## Como se faz

Nada disto foi feito com uma chave de verdade.

1. No Mac de quem publica: `publicar chave-nova`. O chaveiro do usuário guarda a chave, e só a pública aparece.
2. Com o pen drive ligado: `security create-keychain CAMINHO/reserva.keychain-db`, que pede uma senha, e `publicar --chaveiro CAMINHO/reserva.keychain-db chave-nova`.
3. As duas públicas entram em `compilacao/pacote/chaves-das-versoes`, por pull request.
4. O pen drive vai para outro lugar. A senha dele fica num gerenciador de senhas, e não junto.

O macOS só entrega a chave sem perguntar ao mesmo programa que a criou. Depois de recompilar o `publicar`, ele pergunta, e quem publica digita a senha do chaveiro. Isso nenhum teste vê, porque abriria o pedido na tela.

## Considered Options

- **Duas chaves, uma fora do Mac (proposta).** O preço é ter dois segredos: vazar um dos dois já basta. A de reserva quase nunca é usada, e fica desligada de tudo.
- **Uma chave só:** a mais simples. Perdê-la custa um download à mão de cada pessoa. Com poucos usuários, é um preço baixo. O problema é o vazamento, que não teria conserto pelos Runtimes instalados.
- **Exigir as duas assinaturas em cada versão:** recusada. Protege mais do vazamento, mas perder uma das duas para tudo, e toda versão pediria o pen drive.
- **A chave no Secure Enclave do Mac:** ela nunca sai do chip, e por isso não vaza copiada. Também não tem cópia: trocar de Mac seria perdê-la. Pode ser a do dia a dia mais tarde, com a de reserva por trás. Hoje pediria código novo.
- **Um aviso de chave revogada, buscado no GitHub:** recusada. Seria outra coisa para assinar, com o mesmo problema.

## Consequências

- Perder o pen drive não para nada: a chave do dia a dia assina uma versão que troca a de reserva.
- Trocar qualquer chave é publicar uma versão. Quem está parado numa muito antiga pode ficar sem nenhuma chave em comum e ter de baixar o DMG.
- Se a resposta for uma chave só, o código não muda: o arquivo fica com uma linha.
