---
status: proposed
---

# Duas chaves assinam as versões do Runtime, e uma delas fica fora do Mac

O Runtime aceita uma versão nova se a lista de arquivos dela foi assinada por **uma de duas chaves**: a do dia a dia, no chaveiro de quem publica, e a de reserva, num arquivo de chaveiro num pen drive guardado em outro lugar. O [ADR 0049](0049-instalador-para-baixar-com-janela-e-origem-de-versoes.md#3-a-atualização-do-runtime) já decidiu que há uma chave do projeto. Falta decidir o que acontece quando ela se perde ou vaza.

**É decisão do dono do projeto, e tem de vir antes da primeira versão pública.** O Runtime que alguém instala só confia nas chaves que ele traz. Uma chave que não estava nele não serve depois.

## O que está pronto

O código aceita quantas chaves houver em [`chaves-das-versoes`](../../compilacao/pacote/chaves-das-versoes), um arquivo do pacote. Hoje não há nenhuma, e sem chave a procura por versão nova do Runtime fica desligada. Nenhuma chave de verdade foi criada.

Duas regras do código valem para qualquer resposta, e a conta abaixo depende delas:

- **A procura desce até a versão mais nova que o Runtime instalado aceita**, e só anuncia essa. Quem pulou a versão da troca de chave passa por ela e chega à última no segundo pedido.
- **As chaves que valem são as do Runtime mais novo do computador**, o em vigor ou o guardado para voltar. Voltar de versão não traz de volta uma chave retirada.

## O que muda em cada caso

| | Uma chave | Uma chave, com uma cópia no pen drive | Duas chaves, uma no pen drive (proposta) |
|---|---|---|---|
| **A do Mac se perde** | Quem já instalou não atualiza mais pela janela: ela diz que não reconhece quem assinou a versão nova, e cada pessoa baixa o DMG de novo, uma vez | A cópia volta para o Mac, e nada muda para ninguém | A versão seguinte é assinada com a de reserva e já traz uma chave nova. Quem pulou essa versão passa por ela |
| **A do Mac vaza** | Sai em **duas** versões: a primeira, assinada pela que vazou, traz também a nova; a segunda, assinada pela nova, já não traz a velha. Entre as duas, todos ainda aceitam a que vazou | O mesmo: a cópia é da chave que vazou | Sai em **uma** versão, assinada com a de reserva, que já traz uma nova no lugar |
| **O pen drive se perde ou vaza** | — | Perdido, faz-se outra cópia. Vazado, é a única chave que vazou: duas versões | Uma versão, assinada com a do dia a dia, que troca a de reserva |
| **As duas coisas se perdem** | — | O mesmo que perder a única | O mesmo que perder a única |
| **Custo** | Nenhum | Um pen drive com senha, guardado fora, e cerca de 15 minutos, uma vez. Uma vez por ano, conferir que ele ainda abre | O mesmo, e duas linhas no arquivo de chaves |

**Tirar a chave que vazou só protege quem atualiza.** Quem ainda não atualizou continua a aceitar o que ela assinar, com uma chave ou com duas.

**O que um vazamento permite, nos dois casos.** Só a chave não basta: a pessoa mal-intencionada também precisa publicar no nosso repositório do GitHub. Com as duas coisas, ela entrega um programa dela a quem clicar em atualizar. Só com o repositório, sem a chave, a versão dela nem é anunciada.

O número protege em parte: uma versão velha, assinada de verdade quando saiu, é recusada, porque o número tem de passar do de todas as que já estão no computador.

## Como se faz

Nada disto foi feito com uma chave de verdade.

1. No Mac de quem publica: `publicar chave-nova`. O chaveiro do usuário guarda a chave, e só a pública aparece.
2. Com o pen drive ligado: `security create-keychain CAMINHO/reserva.keychain-db`, que pede uma senha, e `publicar --chaveiro CAMINHO/reserva.keychain-db chave-nova`.
3. As duas públicas entram em `compilacao/pacote/chaves-das-versoes`, por pull request.
4. O pen drive vai para outro lugar. A senha dele fica num gerenciador de senhas, e não junto.

O macOS só entrega a chave sem perguntar ao mesmo programa que a criou. Depois de recompilar o `publicar`, ele pergunta, e quem publica digita a senha do chaveiro. Isso nenhum teste vê, porque abriria o pedido na tela.

## Considered Options

- **Duas chaves, uma fora do Mac (proposta).** Ganha das outras em dois casos: na perda da chave do Mac, contra uma chave só, e no vazamento dela, contra as duas, porque a que vazou sai em uma versão, e não em duas. O preço é ter dois segredos: vazar um dos dois já basta. A de reserva quase nunca é usada, e fica desligada de tudo.
- **Uma chave, com uma cópia num pen drive:** resolve a perda tão bem quanto duas, e é mais simples de publicar, porque a chave não muda. No vazamento, perde: a primeira versão do conserto é assinada pela própria chave que vazou, e até a segunda quem a tem ainda assina uma versão que todos aceitam. A cópia também não protege de nada sozinha, porque é o mesmo segredo em dois lugares.
- **Uma chave só:** a mais simples. Um vazamento se conserta igual ao de cima, em duas versões. Perdê-la é que não tem conserto pela janela: custa um download à mão de cada pessoa. Com poucos usuários, é um preço baixo.
- **Exigir as duas assinaturas em cada versão:** recusada. Protege mais do vazamento, mas perder uma das duas para tudo, e toda versão pediria o pen drive.
- **A chave no Secure Enclave do Mac:** ela nunca sai do chip, e por isso não vaza copiada. Também não tem cópia: trocar de Mac seria perdê-la. Pode ser a do dia a dia mais tarde, com a de reserva por trás. Hoje pediria código novo.
- **Um aviso de chave revogada, buscado no GitHub:** recusada. Seria outra coisa para assinar, com o mesmo problema.

## Consequências

- Perder o pen drive não para nada: a chave do dia a dia assina uma versão que troca a de reserva.
- **Uma procura confere no máximo 20 versões**, da mais nova para baixo. Quem publica conta com isso: depois de uma troca de chave, quem está parado antes dela é servido enquanto a versão da troca estiver entre as 20 mais novas. A partir da 21ª, essa pessoa baixa o DMG de novo, e a janela diz isso a ela. Assinar com a chave que os Runtimes antigos conhecem, enquanto ela for boa, evita o corte.
- **A versão que troca uma chave fica publicada.** Apagá-la do GitHub quebra o caminho de quem ainda não passou por ela.
- Quem toma o repositório sem ter a chave não consegue mais que esconder versões: uma lista que nenhuma chave assinou é pulada.
- Se a resposta for uma chave só, com cópia ou sem, o código não muda: o arquivo fica com uma linha.
