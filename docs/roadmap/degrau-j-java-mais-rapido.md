# Degrau J: Java mais rápido

**Estado:** Em andamento (iniciado em 2026-12-24) · **Prazo:** o do JIT, a fechar na DJ.6; o nterp não tem prazo próprio · **Critério de parada:** o dobro do prazo do JIT · **Ordem:** Degrau de otimização pedido no portão P4; anda junto com os Degraus 5 e 6

## Objetivo

O Java dos apps gasta menos processador: o Orca Mobile parado fica abaixo do teto de instruções que o dono do projeto aceitou, e a abertura e as animações melhoram, sem que nada mude no comportamento dos apps.

## Depende de

- [Degrau 0](degrau-0-art-macos.md) concluído: o ART compilado para macOS e o subconjunto dos testes dele.
- A decisão do dono do projeto no portão P4, de 2026-12-24: o nterp e o JIT, os dois agora, e o teto de 25 milhões de instruções por segundo com o app parado (`decisoes.md`).

## App do Degrau

O Orca Mobile oficial (`android-v0.0.78`), que é o app da meta, e o `rn-template`. As medidas de partida estão no [estudo](../pesquisa/desempenho-do-java.md).

## Contexto

- **nterp** é o interpretador em montagem do ART. Ele não gera código, e entrega cerca de três quartos do ganho.
- **JIT** é o compilador do ART durante a execução. Ele parte da mesma regra das referências que o nterp ([ADR 0033](../adr/0033-nterp-com-a-base-da-janela-no-x20.md)), e o risco dele é alto: um erro do compilador dá resultado errado, e não só lentidão.
- As duas partes andam em árvores diferentes. A do nterp entra em `main` primeiro.

## Metas do nterp

| Meta | Resultado | Verificação |
|---|---|---|
| DJ.1 | O nterp é o interpretador do pacote, com a conversão para o formato do macOS feita no build, a partir do fonte do AOSP. O interpretador em C++ continua no pacote e volta com `-Xint` | `scripts/teste_nterp.py` confere o que roda com cada opção; nenhum arquivo gerado no repositório |
| DJ.2 | Toda referência que a montagem lê, e todo cartão que ela marca, parte do endereço inteiro. Registrador que as macros não conhecem é erro de compilação | A [auditoria](../../evidencias/degrau-j/auditoria-das-referencias.md) ponto a ponto, e a retirada de cada ponto percebida pelos testes (`mutacoes.py`) |
| DJ.3 | Os testes do ART e os nossos passam nos dois interpretadores, com o coletor sob pressão | Os 92 run-tests em `nterp` e `-Xint`, e 91 em `gcstress`, e os programas de `teste_nterp.py`, a cada verificação local; várias rodadas na evidência |
| DJ.4 | O Orca Mobile parado na tela inicial gasta até 25 milhões de instruções por segundo, somando os processos do app | `tests/degrau-j-java-mais-rapido/integracao.sh` |
| DJ.5 | Abertura, app parado, rolagem e trocas de página, antes e depois | [`docs/medicoes/degrau-j.md`](../medicoes/degrau-j.md) |

## Metas do JIT

Saem do [critério do estudo](../pesquisa/desempenho-do-java.md#riscos-do-jit). Quem faz o JIT as detalha e completa.

| Meta | Resultado | Verificação |
|---|---|---|
| DJ.6 | O conjunto dos testes do ART cresce para as séries 4xx a 8xx e os 2xxx que conferem o compilador, com a lista fechada e o motivo de cada um que ficar de fora | [`conjunto.txt`](../../tests/degrau-j-java-mais-rapido/jit/conjunto.txt), por `scripts/run_tests_do_art.py`, no modo comum do JIT e no que compila tudo: dez rodadas seguidas sem falha em cada um |
| DJ.7 | O compilador completa toda referência que lê e marca o cartão certo | `2231-checker-heap-poisoning`, `2247-checker-write-barrier-elimination` e `2272-checker-codegen-honor-write-barrier-kind`; o conjunto com `gcstress` e a conferência dos cartões; e `scripts/codigo_do_jit.py` sobre o código gerado ([auditoria](../../evidencias/degrau-j/jit/auditoria-das-referencias.md)) |
| DJ.8 | O método em execução troca para o código compilado, e volta ao interpretador quando uma suposição deixa de valer | OSR: `570-checker-osr`, `570-checker-osr-locals` e `837-deopt`. Volta: `471`, `513`, `597`, `602`, `652`, `656` e `680`. Suposição sobre classes: a série `616-cha` |
| DJ.9 | A memória do código tem limite, o que não serve mais sai dela, e gravar um método não abre as bibliotecas do APK | `708-jit-cache-churn`, a memória medida no uso longo, e o experimento das duas vistas ([ADR 0035](../adr/0035-memoria-do-codigo-do-jit-em-duas-vistas.md)) |
| DJ.10 | Uma hora de uso do Orca Mobile pareado, com o terminal recebendo saída, sem queda nem resultado errado | `tests/degrau-j-java-mais-rapido/uso_longo.py` |
| DJ.11 | O JIT entra no pacote, ou fica fora, por decisão do dono do projeto com a medida nova sobre o nterp | A decisão registrada, e a medida em [`docs/medicoes/degrau-j.md`](../medicoes/degrau-j.md) |

DJ.6 vem antes das outras. DJ.7 a DJ.9 podem andar juntas.

### Andamento

- **DJ.1 a DJ.4, prontas em 2026-12-24.** O pacote interpreta com o nterp, e o Orca Mobile parado gasta 17,5 milhões de instruções por segundo, contra 37,7 antes. Os 90 run-tests passaram em cinco rodadas nos dois interpretadores e com `gcstress` ([rodadas](../../evidencias/degrau-j/rodadas-dos-testes.txt)).
- **A revisão independente achou uma queda, corrigida no mesmo dia.** Com o nterp, uma recursão sem fim fora da thread principal derrubava o app com `SIGBUS` em vez de lançar `StackOverflowError`. O pacote de `a923e0d` tem esse defeito. A correção, os testes dela e os outros pontos da revisão estão na [auditoria](../../evidencias/degrau-j/auditoria-das-referencias.md#a-revisão-independente).
- **DJ.5, pronta em 2026-12-24.** A abertura do Orca Mobile foi de 1,38 para 1,00 s, e as trocas de página, de 58,1 para 59,1 quadros por segundo. A rolagem não mudou.
- **DJ.6 a DJ.10, prontas em 2026-12-24, com o JIT desligado por padrão.** Dez rodadas seguidas sem falha em cada modo do JIT ([rodadas](../../evidencias/degrau-j/jit/rodadas.txt)), uma hora de uso do Orca Mobile pareado sem queda ([uso longo](../../evidencias/degrau-j/jit/uso-longo.txt)), e o app parado com 45% menos instruções que com o nterp ([medição](../medicoes/degrau-j.md)). A DJ.11 ficou para a decisão do dono do projeto.
- **O que o JIT muda com agentes trabalhando, medido em 2026-12-28.** A lista com 10 agentes gasta 41% menos instruções, o Feed com 3, 30% menos, e o terminal com um agente, 23% menos, sem diferença de memória ([medição](../medicoes/degrau-j.md#2026-12-28-a-lista-com-agentes-o-feed-e-o-terminal-com-e-sem-o-jit)). A verificação local não rodava nenhum teste com o JIT ligado; os dele entraram nela no mesmo dia.
- **DJ.11, decidida em 2026-12-28 pelo dono do projeto: o JIT vem ligado por padrão**, depois de os testes dele entrarem na verificação completa. Ele aceitou também os ADRs [0034](../adr/0034-codigo-compilado-com-a-referencia-inteira-no-registrador.md), [0035](../adr/0035-memoria-do-codigo-do-jit-em-duas-vistas.md) e [0036](../adr/0036-o-que-o-jit-do-macos-nao-compila.md). O nterp e o interpretador em C++ continuam no pacote, voltam por uma opção ([como](../guias/art-no-macos.md#voltar-ao-nterp-ou-ao-interpretador-em-c)) e têm os testes de antes.
- **DJ.10, repetida em 2026-12-28 no pacote com o JIT ligado por padrão:** uma hora sem queda. A memória a mais de 2026-12-24 não se repetiu: 462 MB com o JIT e 464 sem ele ([medição](../medicoes/degrau-j.md#2026-12-28-uma-hora-de-uso-e-a-memória-com-e-sem-o-jit)).

## Descobertas

- **O `gcstress` do ART não testava nada no macOS.** Ele coleta a cada ponto novo de alocação e reconhece o ponto pela pilha nativa, que fora do Linux vinha vazia: uma coleta só por processo.
- **Um cartão cobre 1 KB, e um teste ingênuo não vê a falta de um.** A primeira versão do nosso não percebia cinco dos oito defeitos plantados.
- **`System.gc()` e o `gcstress` escondem cartão errado,** porque fazem a coleta completa, que não usa os cartões. Só a parcial depende deles. O ART tem uma verificação que os confere antes de qualquer coleta, desligada no código do AOSP; ligada no modo `gcstress`, ela denuncia os oito defeitos plantados em qualquer programa.
- **Página protegida é `SIGBUS` no macOS, menos na pilha da thread principal.** Um teste que só enche a pilha da principal não vê a diferença.
- **O interpretador em C++ tinha um defeito** nas chamadas por `MethodHandle`: o objeto chegava nulo. Estava no Runtime desde o Degrau 0.

- **A queda rara do protótipo do JIT vinha de quem chama, e não do compilador.** O trecho por onde o C++ chama um método devolvia a referência pela metade. Só caía quando o método chamado já estava compilado.
- **Compilar na primeira chamada não compila tudo.** O ART adia um método estático até a inicialização da classe ficar visível a todas as threads, e um teste que só passa em código compilado falha às vezes.

## Fora do escopo

- Compilar na instalação (AOT) e a imagem de boot.
- Skia sobre Metal e o espaçamento das batidas da tela.
- Windows e Linux. A mudança das referências só existe no macOS.
- Mudar o app ou o React Native para gastar menos.

## Testes unitários

- A conversão do nterp: os símbolos viram rótulos de um bloco só, e uma montagem que mudou de forma é recusada (`scripts/teste_montagem_macho.py`).
- As macros de referência: montam com os registradores conhecidos e falham com os outros (`scripts/teste_nterp.py`).

## Validação

- **Automática:** os testes de DJ.1 a DJ.3 na verificação local, e `integracao.sh` com o Degrau concluído.
- **Manual:** o roteiro do [Degrau 5](degrau-5-conferencia-manual.md) no pacote com o nterp. Não há tela nova para conferir.

## Guardrails do Degrau

- Nenhum teste do ART muda para passar.
- Um defeito que só aparece às vezes conta como defeito: cada modo roda várias vezes antes de uma meta fechar.
- O interpretador em C++ continua no pacote e na verificação enquanto o JIT não estiver decidido.
- O nterp cuida de `runtime/interpreter/mterp`, de `runtime/arch/arm64` e da conversão no build. O JIT, de `compiler/`, de `runtime/jit` e da `vixl`.

## Definição de concluído

Além da lista comum em [`qualidade.md`](../qualidade.md):

- [ ] DJ.1 a DJ.5 concluídas.
- [ ] DJ.6 a DJ.11 concluídas, ou o JIT fora do pacote por decisão registrada.
- [x] ADR 0033 aceito pelo dono do projeto.

## Riscos e saída

| Risco | Saída |
|---|---|
| Um cartão errado, que só aparece como um objeto trocado muito depois | A auditoria, os testes com o coletor sob pressão e a volta ao interpretador em C++ por opção |
| Uma versão nova do Android muda a montagem | A conversão recusa a forma que não conhece, e `mutacoes.py` mostra o que os testes deixam de perceber |
| O JIT com um defeito raro | Ele fica fora do pacote; o nterp já entrega a maior parte do ganho |

## Registro de conclusão

| Campo | Valor |
|---|---|
| Data | |
| Commit | |
| Saída da verificação local | |
| Medições | [`docs/medicoes/degrau-j.md`](../medicoes/degrau-j.md) |
| Conferência | |
