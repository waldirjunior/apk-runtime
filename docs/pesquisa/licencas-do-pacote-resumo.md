# Podemos publicar o download? As licenças, em uma página

**Data:** 2026-12-29 · Para o dono do projeto · Os detalhes e as provas estão em [`licencas-do-pacote.md`](licencas-do-pacote.md)

> **Isto não é parecer jurídico.** É a leitura técnica de quem conferiu os arquivos. Nenhum advogado revisou.

**Em resumo: não achei nada que impeça publicar.** Quatro peças do framework tinham licença fora da nossa lista, e já saíram. Restam três perguntas para você. Até você responder, o comando que libera a publicação falha de propósito.

## O que pode ir

- **O framework do Android 16, do Robolectric.** Conferi as 53.158 classes contra o código público do Android. Para 99,5% dos itens achei o arquivo de origem e li a licença. O resto é código gerado, em projetos com licença aceita. Quase tudo é Apache-2.0.
- **O que nós compilamos**, com as exceções que você já aceitou.
- **O CEF**, como você decidiu em 2026-12-22.

O download leva um arquivo `AVISOS.txt`, com o que há dentro, de quem é e sob que licença. A verificação falha, com o nome, se aparecer um arquivo sem licença ou sem aviso.

## O que não podia, e já saiu

Um conjunto de anotações, uma cópia do Kotlin, uma biblioteca de matemática e uma lista de domínios da internet. O Runtime não usava nenhuma. O arquivo ficou 3,4 MB menor. Uma classe dos serviços do sistema do Android, que o Runtime não roda, deixou de carregar por isso.

## O que depende de você

| | Pergunta | O que recomendo | Se a resposta for não |
|---|---|---|---|
| 1 | Aceita publicar o framework que o Robolectric compilou? | **Sim.** As licenças permitem, com os avisos. O que fica sem prova é que o arquivo saiu exatamente do código público: os nomes batem todos, mas o interior de cada função não foi comparado | Compilar do código num Linux: 400 GB de disco, cerca de 6 horas de máquina, e todos os testes de novo |
| 2 | Aceita a licença da Boost (BSL-1.0) só para a biblioteca do Kotlin, que os nossos serviços usam? | **Sim.** É das mais livres que há: nem pede aviso em programa compilado. São três funções de matemática | Tirar essa parte do Kotlin e trocar duas chamadas nossas. É pouco trabalho, e uma função de tempo do Kotlin deixaria de funcionar se alguém a usasse |
| 3 | A sua decisão diz que o CEF vai "sem alteração". Tirar os idiomas e uma peça de vídeo, e assinar de novo, cabe nela? | **Sim.** A biblioteca principal é idêntica à oficial, byte a byte. As licenças permitem até modificar | Levar o CEF inteiro: cerca de 66 MB a mais no disco. E a assinatura da Apple ficaria sem saída |

**Uma dúvida menor**, em que recomendo só confirmar: o dicionário de japonês dentro do ICU tem um termo próprio, livre, com aviso. Você aceitou "os dados do ICU", e entendo que ele está incluído. O aviso já vai.

## O que vai na página de download

Três licenças pedem o código-fonte ao lado do programa. Nada foi enviado.

| Arquivo | Tamanho | Situação |
|---|---|---|
| O nosso código, os patches, os scripts e a biblioteca Java | 7,5 MB | O programa que o faz está pronto |
| O projeto CEF, com os patches dele | 2,6 MB | Medido |
| O Chromium, na versão sem os dados de teste | 991 MB | **Não baixei.** Somados, passam de 1 GB |

**Recomendo** publicar os três. São 1 GB por versão do CEF, e não por versão nossa. Cabe no GitHub, sem custo.

## O que um advogado deveria olhar antes

- Esta página, se você quiser segurança além da leitura técnica. O que se publica não se recolhe.
- O programa tem criptografia. Alguns países pedem um aviso para publicar isso, e não conferi.
- O nome e o logotipo do Android são marcas do Google. O programa pode levar os desenhos que vêm no framework, mas não devemos usá-los para apresentar o nosso produto.
