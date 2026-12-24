---
status: accepted
---

# O projeto é aberto, sem intenção de venda, sob a MPL-2.0

O código do projeto passa a ser aberto, no lugar do produto comercial fechado do [ADR 0002](0002-zero-gpl-no-runtime.md), para servir a quem tem o mesmo problema. O que é nosso fica sob a Mozilla Public License 2.0: quem distribui uma versão com arquivos nossos alterados publica essas alterações. Decidido pelo dono do projeto em 2026-12-24.

## O que muda

- **O nosso código** traz o aviso da MPL no começo de cada arquivo, e o `LICENSE` da raiz é o texto oficial.
- **O que foi adaptado** de outro projeto continua sob a licença de origem, com o aviso dele. Na dúvida sobre um arquivo, vale a origem. O [`NOTICE`](../../NOTICE) lista um por um.
- **Um patch** segue a licença do arquivo que altera. Os do `ojluni` seguem sob a GPLv2 com Classpath Exception.
- **O repositório de trabalho** continua local e sem remoto. O público é outro, feito por `scripts/exportar-publico` a partir de um commit daqui, sem os registros internos e com um commit inicial só.
- **Zero GPL continua.** A regra sobre o código que entra não muda, e agora protege quem usa o Runtime num produto fechado.

## Por que a MPL

A pergunta era se uma empresa que melhorasse o projeto teria de publicar as melhorias, e a resposta foi sim. A MPL pede isso arquivo por arquivo (seções 1.7, 1.10 e 3.1), e não alcança o resto do programa em que eles entram (seção 3.3). Ela convive com o que o Runtime junta: Apache-2.0, BSD, a biblioteca Java do Android e o CEF. É leitura técnica da licença, e não parecer jurídico.

## Considered Options

- **MPL-2.0 (escolhida).**
- **Apache-2.0:** recusada. É a do AOSP e a de parte do que adaptamos, mas deixa fechar uma versão melhorada.
- **GPLv3:** recusada. Alcançaria o programa inteiro e afastaria quem quer usar o Runtime num produto fechado.
- **MIT:** recusada, pelo mesmo motivo da Apache-2.0, e não trata de patente.

## Consequences

- Todo arquivo de código novo precisa do aviso. A verificação rápida confere, e `scripts/avisos_de_licenca.py --gravar` o põe.
- Código adaptado de outro projeto entra na lista de `scripts/avisos_de_licenca.py` e no `NOTICE`, no mesmo commit.
- A licença já dada a uma versão publicada não se retira.
- Quem distribuir um binário tem mais a cumprir: os avisos do [`THIRD_PARTY.md`](../../THIRD_PARTY.md), o fonte da biblioteca Java e o das partes LGPL e MPL do CEF.

## Nota de 2026-12-24

O dono do projeto decidiu que, depois de publicado, o repositório do GitHub vira o oficial, com o Mac e o PC trabalhando nele. A cópia gerada por `scripts/exportar-publico` serve só para a primeira publicação. O G2 e o G9 mudaram com a passagem do trabalho do Mac para lá, e essa cópia deixou de existir.
