# O caminho para Windows e Linux

Este guia responde o que do Runtime do macOS serve para outros sistemas, o que muda em cada um, e o que se sabe hoje sobre o porte.

Estado: só o macOS funciona; o Windows tem um estudo com medições feitas num Mac, e nada foi executado no Windows nem no Linux.

## O problema

O Runtime roda um APK como processo do sistema da máquina, com a máquina virtual (ART) e o framework reais do Android. Para isso, ele traduz o que o código do Android espera do Linux para o que o macOS oferece. Mudar de sistema é refazer essa tradução.

Dois assuntos se misturam aqui. Um é o **sistema operacional**: janelas, arquivos, memória, isolamento. O outro é o **processador**: um Mac com Apple Silicon é arm64, como quase todo celular, e a maioria dos PCs é x86_64. O código nativo de um app só roda direto se o APK trouxer bibliotecas para o processador da máquina.

Os três sistemas andam em paralelo. O dono do projeto decidiu, em 2026-12-24, começar o Windows e o Linux noutra máquina, um PC que tem os dois, sem esperar a primeira entrega no Mac. Por onde se começa está em [continuar no Windows e no Linux](../roadmap/continuar-no-windows-e-linux.md).

## O que foi feito para não prender o projeto ao macOS

A regra veio antes do código: só uma parte do Runtime fala com o sistema operacional, a **Camada de hospedeiro** ([arquitetura](../arquitetura.md#camada-de-hospedeiro)). O resto chama uma interface sem nenhum tipo do macOS. Um programa confere isso a cada mudança ([guardrails, G7](../guardrails.md#g7-escopo)).

O estudo do Windows mediu quanto a regra valeu ([tabela](../pesquisa/windows.md#os-crates)):

| Peça | O que serve no Windows |
|---|---|
| Serviços falsos, em Java e Kotlin | Tudo: o bytecode não depende do sistema |
| Leitura do APK, assinatura e troca de versão | Compila sem erro |
| Shims da bionic (a libc do Android) | A maior parte |
| Loader ELF | A parte de símbolos, dependências e exceções. Muda o que é do processador |
| Camada de hospedeiro | 42 dos 72 arquivos não dão erro de compilação. Os outros 30 têm 463 erros |

A regra também teve furos. O estudo achou 18 pontos do macOS fora da Camada de hospedeiro, e o programa não via nenhum: ele procura dependências e declarações, e não vê um comando executado, um nome de arquivo `.dylib` nem o código em C++ ([lista](../pesquisa/windows.md#onde-a-camada-de-hospedeiro-vazou)). Dentro da camada há outro problema: em 30 arquivos, a parte comum e a do macOS estão misturadas.

Se for fazer algo parecido, compile para o segundo sistema desde cedo, mesmo sem rodar. O compilador acha o que uma regra escrita não acha.

## Windows: a ideia que surpreendeu

O caminho óbvio seria compilar o ART como programa do Windows. O estudo mediu os dois, sem mudar o código do ART ([comparação](../pesquisa/windows.md#dois-caminhos)):

| | ART em ELF, o formato do Linux | ART como código nativo do Windows |
|---|---|---|
| Arquivos do runtime que compilam | 273 de 273 | 49 de 273 |
| Montagem x86_64 e interpretador rápido | 5 de 5 | 0 de 5 |
| A biblioteca `libart.so` liga | Sim, com 3 símbolos faltando | Não foi tentado |

A proposta é então levar o lado Android inteiro em ELF e carregá-lo com o loader que o Runtime já tem para as bibliotecas do APK. Só a Camada de hospedeiro e o motor de páginas seriam código de Windows.

```mermaid
flowchart TB
    subgraph elf["Compilado para Android x86_64, em ELF"]
        app["Bibliotecas do APK"]
        art["ART, libcore e framework gráfico"]
    end
    shims["Shims da bionic"]
    subgraph win["Código do Windows"]
        host["Camada de hospedeiro"]
        cef["Motor de páginas"]
    end
    app --> shims
    art --> shims
    shims --> host
    host --- cef
```

O ganho é ter uma convenção de chamada só entre o ART, o framework e o app. O preço é o diagnóstico: o depurador e o relatório de queda do Windows não entendem código em ELF.

Compilar e ligar não prova que roda. Nada disso foi iniciado.

### O que o Windows não tem

Cada linha vem do [estudo](../pesquisa/windows.md#o-que-cada-mecanismo-vira), com a fonte lá.

| O ART conta com | No Windows |
|---|---|
| Sinal de falha de memória, para retomar a execução | Um tratador de exceções do sistema. A provar |
| Memória devolvida que volta zerada | O pedido equivalente não garante zeros. É a [mesma armadilha do macOS](art-no-macos.md#a-matriz-nova-vinha-com-lixo) |
| Objetos abaixo de 4 GiB | Dá para pedir com um limite de endereço. A janela alta do macOS não é precisa |
| A thread atual nos registradores `fs` e `gs` | O sistema zera o `fs` e usa o `gs`. Pede um lugar próprio por thread |
| Desviar um retorno de função, para lançar exceções | Processadores novos conferem cada retorno numa segunda pilha. Num modo estrito, o ART não rodaria |

### As bibliotecas do app

O Orca Mobile, o app público que serve de alvo ao projeto, traz as 31 bibliotecas também em x86_64. Ele não precisaria de tradução de processador ([medida](../pesquisa/windows.md#x86_64-a-primeira-entrega)).

As bibliotecas leem um valor de proteção da pilha (o canário) pelo registrador `fs`, que no Windows não serve. São 55.365 leituras, todas na mesma forma de 9 bytes, e o loader pode trocá-las na carga, como já faz no macOS com outra instrução. O experimento rodou uma biblioteca de criptografia do APK com a troca, num processo x86_64 do Mac, e o resultado saiu certo ([medições](../../evidencias/windows/LEIA.md)).

Um app que só traz bibliotecas ARM não rodaria num PC x86_64. A tradução de ARM para x86_64 continua sem uma opção que se possa redistribuir ([pesquisa](../pesquisa/traducao-arm64-x86_64-windows.md)).

### O isolamento muda de forma

No Windows, a proteção equivalente é o AppContainer. Duas consequências ([estudo](../pesquisa/windows.md#o-que-isola-de-verdade)):

- Ele bloqueia conexões com o próprio computador. O Orca Mobile fala com o programa de desktop dele em `localhost`. A saída proposta é um processo de fora criar a conexão e entregá-la pronta.
- O processo principal do CEF, que no macOS é o do app, não é suportado dentro dele. O motor de páginas precisaria de um processo próprio.

## Linux: menos incerteza, nenhum teste

O AOSP mantém o ART para computadores com Linux, em x86_64. O kernel é o que o código espera: `futex`, `userfaultfd`, sinais e memória abaixo de 4 GiB. Os patches do macOS não se aplicam ([estudo](../pesquisa/windows.md#7-o-que-o-linux-aproveita)).

Falta a Camada de hospedeiro. Compilada para Linux, ela dá 160 erros em 19 arquivos, contra 463 em 30 no Windows. São dela a janela, o cofre de senhas e o sandbox. A estimativa é de umas 15 metas, sem inventário ([proposta](../roadmap/windows-proposta.md#o-linux-depois)).

Duas coisas não serão iguais ao macOS. A bionic e a glibc, a libc do Linux de computador, usam números diferentes em algumas constantes de rede, e a tabela de tradução continua necessária ([ADR 0008](../adr/0008-constantes-do-sistema-com-valores-do-android.md#consequences)). E `MAP_JIT`, a memória executável do macOS, não existe lá.

### O Linux adianta o Windows

As duas metas grandes que vêm antes do porte são pôr o loader e os shims em x86_64 e iniciar o ART em ELF. Elas foram pensadas para o Mac, sob o tradutor da Apple (Rosetta). Num PC com Linux o código roda direto, e o que se faz ali serve aos dois sistemas.

Há uma condição. O loader e os shims dependem da Camada de hospedeiro, e para Linux ela ainda não compila. Para x86_64 no Mac são 6 erros em 1 arquivo, e para Linux, 160 em 19 ([medida](../../evidencias/linux/ponto-de-partida.txt)). Separar essa camada por sistema vem primeiro.

O Linux não prova o que é só do Windows: as falhas de memória pelo tratador do sistema, a pilha protegida, a thread atual sem `fs` e sem `gs`. Isso fica para o programa de teste do Windows ([a conta completa](../roadmap/continuar-no-windows-e-linux.md#a-hipótese-conferida)).

## O que o porte do macOS ensina

- **Nem todo patch segue.** Dos 68, a leitura dos motivos indica que 13 servem para o Windows ([contagem](../pesquisa/windows.md#os-patches)). O que fica são as mudanças de comportamento, como a janela viva e o ritmo dos quadros.
- **Os testes seguem inteiros.** O conjunto DEX, os 118 testes do ART e a biblioteca de conformidade dos shims dizem se o porte está certo, em qualquer sistema ([testar um runtime](testar-um-runtime.md)).
- **As armadilhas têm parentes.** Temporizador que atrasa, memória que não volta zerada e relógio que conta o sono são perguntas a fazer a qualquer sistema novo ([armadilhas](armadilhas.md)).

## Armadilhas

São do próprio estudo, porque o porte não começou.

| Sintoma | Causa | Solução |
|---|---|---|
| "266 de 266 arquivos compilam" | A lista partia da do macOS e deixava de fora, sem avisar, o que não achava, inclusive o tratador de falhas | Tirar a lista dos `Android.bp` e listar o que falta ([correção](../pesquisa/windows.md#dois-caminhos)) |
| Um executável de teste diz que o desvio de retorno funciona | A conferência do processador só liga se o executável a pedir, e os do CEF pedem | Testar também pelo executável do CEF ([estudo](../pesquisa/windows.md#cet-a-pilha-protegida)) |
| A regra de separação passa, e o código depende do macOS | O programa não via comandos, nomes de arquivo nem C++ | Compilar para o segundo sistema |

## Números medidos

Todos num MacBook com Apple M4 e macOS 26, em 2026-12-24 ([saídas](../../evidencias/windows/resultados.txt)).

| O que | Valor |
|---|---|
| Arquivos do `libart` que compilam em ELF x86_64, sem patch | 607 de 608 |
| Arquivos da parte nativa do `java.*` que compilam | 81 de 81 |
| Funções da libc que o ART e o libcore pedem | 352, das quais os shims têm 172 |
| Leituras do canário por `fs` nas 31 bibliotecas do APK | 55.365 |

## Sem resposta ainda

- **O ART em ELF roda?** Ele foi compilado e ligado, e nunca iniciado.
- **O ART se sustenta num processo do Windows?** O estudo lista um experimento de oito itens que responderia, e o critério de parada ([experimento](../pesquisa/windows.md#o-primeiro-experimento)).
- **O isolamento fecha** com o CEF, o `localhost` e a janela juntos?
- **Quanto de memória** um app usaria. A meta de 700 MB é do macOS.
- **Windows em ARM.** A convenção de chamada comum é a mesma do Android, e o loader de hoje serviria quase inteiro. Não foi testado.
- **O Linux** não tem inventário próprio.

## Onde ler mais

- [O Runtime no Windows](../pesquisa/windows.md), o estudo completo.
- [Proposta de Degraus do Windows](../roadmap/windows-proposta.md).
- [Continuar no Windows e no Linux](../roadmap/continuar-no-windows-e-linux.md), o que fazer primeiro num PC.
- [Medições e como repetir](../../evidencias/windows/LEIA.md).
- [Arquitetura](../arquitetura.md), a Camada de hospedeiro.
- [ADR 0014](../adr/0014-camada-de-hospedeiro-da-janela.md), a interface da janela.
