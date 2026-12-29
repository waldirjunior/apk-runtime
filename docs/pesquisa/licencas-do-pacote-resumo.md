# Podemos publicar o download? As licenças, em uma página

**Data:** 2026-12-29 · Para o dono do projeto · Os detalhes e as provas estão em [`licencas-do-pacote.md`](licencas-do-pacote.md)

> **Isto não é parecer jurídico.** É a leitura técnica de quem conferiu os arquivos. Nenhum advogado revisou.

**Em resumo: pode publicar, no que depende de licença.** Não achei nada que impeça. Quatro peças do framework tinham licença fora da nossa lista, e já saíram. Você respondeu às perguntas em 2026-12-29, e o comando que libera a publicação não falha mais por elas.

## O que pode ir

- **O framework do Android 16, do Robolectric.** Conferi as 53.158 classes contra o código público do Android. Para 99,5% dos itens achei o arquivo de origem e li a licença. O resto é código gerado, em projetos com licença aceita. Quase tudo é Apache-2.0.
- **O que nós compilamos**, com as exceções que você já aceitou.
- **O CEF**, como você decidiu em 2026-12-22.

O download leva um arquivo `AVISOS.txt`, com o que há dentro, de quem é e sob que licença. A verificação falha, com o nome, se aparecer um arquivo sem licença ou sem aviso.

## O que não podia, e já saiu

Um conjunto de anotações, uma cópia do Kotlin, uma biblioteca de matemática e uma lista de domínios da internet. O Runtime não usava nenhuma. O arquivo ficou 3,4 MB menor. Uma classe dos serviços do sistema do Android, que o Runtime não roda, deixou de carregar por isso.

## O que você decidiu, em 2026-12-29

| | Pergunta | Resposta |
|---|---|---|
| 1 | Publicar o framework que o Robolectric compilou? | **Sim**, no primeiro download, com o resultado da conferência. O que fica sem prova é que o arquivo saiu exatamente do código público: os nomes batem todos, mas o interior de cada função não foi comparado |
| 2 | A licença da Boost (BSL-1.0) para a biblioteca do Kotlin? | **Sim**, só para o `kotlin-stdlib` que vai no `servicos.jar` |
| 3 | Tirar os idiomas e uma peça de vídeo do CEF, e assinar de novo, cabe em "sem alteração"? | **Sim** |
| 4 | O dicionário de japonês do ICU, com termo próprio? | **Sim**, só para os dados do ICU |
| 5 | Baixar o fonte do Chromium, de cerca de 1 GB? | **Sim** |

As de licença e a do CEF estão nos [guardrails](../guardrails.md#g1-licenças), com o alcance de cada uma.

## O que vai na página de download

Três licenças pedem o código-fonte ao lado do programa. Nada foi enviado.

| Arquivo | Tamanho | Situação |
|---|---|---|
| O nosso código, os patches, os scripts e a biblioteca Java | 8,2 MB | Junto e conferido |
| O projeto CEF, com os patches dele | 2,6 MB | Junto e conferido |
| O Chromium, na versão sem os dados de teste | 991 MB | Baixado, com o SHA-256 que o Chromium publica |

**Basta para o que as licenças pedem** ([o que conferi](../../evidencias/instalador/fontes.txt)). A versão é a que a biblioteca do pacote diz de si mesma, os 118 patches do CEF aplicam nesse fonte, e as cinco peças sob LGPL e MPL estão nele. Não compilei o CEF a partir dele.

**Recomendo** publicar os três. São 1 GB por versão do CEF, e não por versão nossa. Cabe no GitHub, sem custo.

## O que um advogado deveria olhar antes

- Esta página, se você quiser segurança além da leitura técnica. O que se publica não se recolhe.
- O programa tem criptografia. Alguns países pedem um aviso para publicar isso, e não conferi.
- O nome e o logotipo do Android são marcas do Google. O programa pode levar os desenhos que vêm no framework, mas não devemos usá-los para apresentar o nosso produto.
