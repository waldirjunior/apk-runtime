---
status: accepted
---

# Uma chave só, sem cópia, assina as versões do Runtime

O Runtime aceita uma versão nova se a lista de arquivos dela foi assinada pela chave do projeto. Há **uma chave só**, no chaveiro de quem publica, e **nenhuma cópia dela**. O [ADR 0049](0049-instalador-para-baixar-com-janela-e-origem-de-versoes.md#3-a-atualização-do-runtime) já tinha decidido que haveria uma chave do projeto. Este diz o que acontece quando ela se perde ou vaza. Decidido pelo dono do projeto em 2026-12-29; a proposta era de duas chaves.

**O que a escolha custa:**

- **Se a chave se perde, quem já instalou não atualiza mais pela janela.** Cada pessoa baixa o APK Runtime de novo, uma vez. Não há outro conserto.
- **Se a chave vaza, ela sai em duas versões**, e não em uma. Entre as duas, todos ainda aceitam o que ela assinar.

**A chave tem de existir antes da primeira versão pública.** O Runtime que alguém instala só confia nas chaves que ele traz. Uma chave que não estava nele não serve depois. Ela ainda não foi criada: isso só acontece com o dono do projeto, na hora da primeira versão.

## O que está pronto

O código não muda. Ele aceita quantas chaves houver em [`chaves-das-versoes`](../../compilacao/pacote/chaves-das-versoes), um arquivo do pacote, que passa a ter uma linha quando a chave for criada. Hoje não há nenhuma, e sem chave a procura por versão nova do Runtime fica desligada.

Duas regras do código sustentam a conta abaixo:

- **A procura desce até a versão mais nova que o Runtime instalado aceita**, e só anuncia essa. Quem pulou a versão da troca de chave passa por ela e chega à última no segundo pedido.
- **As chaves que valem são as que vieram com a versão mais nova que já entrou no computador**, mesmo que ela não esteja mais nele. Elas ficam escritas ao lado dos Runtimes. Voltar de versão, ou um Runtime que se estragou, não traz de volta uma chave retirada.

## O que muda em cada caso

| | Uma chave (escolhida) | Uma chave, com uma cópia no pen drive | Duas chaves, uma no pen drive |
|---|---|---|---|
| **A do Mac se perde** | Quem já instalou não atualiza mais pela janela: ela diz que não reconhece quem assinou a versão nova, e cada pessoa baixa o APK Runtime de novo, uma vez | A cópia volta para o Mac, e nada muda para ninguém | A versão seguinte é assinada com a de reserva e já traz uma chave nova. Quem pulou essa versão passa por ela |
| **A do Mac vaza** | Sai em **duas** versões: a primeira, assinada pela que vazou, traz também a nova; a segunda, assinada pela nova, já não traz a velha. Entre as duas, todos ainda aceitam a que vazou | O mesmo: a cópia é da chave que vazou | Sai em **uma** versão, assinada com a de reserva, que já traz uma nova no lugar |
| **O pen drive se perde ou vaza** | — | Perdido, faz-se outra cópia. Vazado, é a única chave que vazou: duas versões | Uma versão, assinada com a do dia a dia, que troca a de reserva |
| **As duas coisas se perdem** | — | O mesmo que perder a única | O mesmo que perder a única |
| **Custo** | Nenhum | Um pen drive com senha, guardado fora, e cerca de 15 minutos, uma vez. Uma vez por ano, conferir que ele ainda abre | O mesmo, e duas linhas no arquivo de chaves |

**Tirar a chave que vazou só protege quem atualiza.** Quem ainda não atualizou continua a aceitar o que ela assinar.

**O que um vazamento permite.** Só a chave não basta: a pessoa mal-intencionada também precisa publicar no nosso repositório do GitHub. Com as duas coisas, ela entrega um programa dela a quem clicar em atualizar. Só com o repositório, sem a chave, a versão dela nem é anunciada.

O número protege em parte: uma versão velha, assinada de verdade quando saiu, é recusada, porque o número tem de passar do maior que já entrou no computador, esteja essa versão ainda nele ou não.

## Como se faz

Nada disto foi feito com uma chave de verdade.

1. No Mac de quem publica: `publicar chave-nova`. O chaveiro do usuário guarda a chave, e só a pública aparece.
2. A pública entra em `compilacao/pacote/chaves-das-versoes`, por pull request. É a única linha dele que não é comentário.

O macOS só entrega a chave sem perguntar ao mesmo programa que a criou. Depois de recompilar o `publicar`, ele pergunta, e quem publica digita a senha do chaveiro. Isso nenhum teste vê, porque abriria o pedido na tela.

Se um dia a chave tiver de ser trocada, `publicar chave-nova` recusa um chaveiro que já tem uma. A nova nasce noutro arquivo de chaveiro, dito com `--chaveiro`.

## Considered Options

- **Uma chave só, sem cópia (escolhida).** A mais simples: um segredo, num lugar só, e nada para guardar nem conferir. Um vazamento se conserta em duas versões. Perdê-la é que não tem conserto pela janela: custa um download à mão de cada pessoa. Com poucos usuários, é um preço baixo.
- **Uma chave, com uma cópia num pen drive:** recusada. Resolveria a perda sem ninguém baixar nada de novo. No vazamento, daria no mesmo que uma só: a cópia é o mesmo segredo, em dois lugares. Pede um pen drive guardado fora e conferido todo ano.
- **Duas chaves, uma fora do Mac:** recusada. Era a proposta. Ganha das outras em dois casos: na perda da chave do Mac, contra uma chave só, e no vazamento dela, contra as duas, porque a que vazou sai em uma versão. O preço é o do pen drive, e ter dois segredos: vazar um dos dois já basta.
- **Exigir duas assinaturas em cada versão:** recusada. Protege mais do vazamento, mas perder uma das duas para tudo, e toda versão pediria o pen drive.
- **A chave no Secure Enclave do Mac:** recusada por ora. Ela nunca sai do chip, e por isso não vaza copiada, mas trocar de Mac seria perdê-la. Pediria código novo.
- **Um aviso de chave revogada, buscado no GitHub:** recusada. Seria outra coisa para assinar, com o mesmo problema.

## Consequências

- **O que apaga o chaveiro de quem publica apaga a chave:** o Mac que quebra, é roubado ou é trocado sem levar o chaveiro.
- **Dá para mudar de ideia enquanto a chave existir.** Uma versão assinada por ela pode trazer uma segunda, e quem atualizar passa a confiar nas duas. Depois de perdida, não.
- **Uma procura confere no máximo 20 versões**, da mais nova para baixo. Só contam as publicadas que não são prévia. Quem publica conta com isso: depois de uma troca de chave, quem está parado antes dela é servido enquanto a versão da troca estiver entre as 20 mais novas. A partir da 21ª, essa pessoa baixa o APK Runtime de novo, e a janela diz isso a ela. Assinar com a chave que os Runtimes antigos conhecem, enquanto ela for boa, evita o corte.
- **A versão que troca uma chave fica publicada.** Apagá-la do GitHub quebra o caminho de quem ainda não passou por ela.
- Quem toma o repositório sem ter a chave não consegue mais que esconder versões: uma lista que nenhuma chave assinou é pulada.
