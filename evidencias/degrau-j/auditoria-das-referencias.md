# Auditoria das referências e dos cartões no nterp

2026-12-24, sobre os patches [`art/0067`](../../patches/art/0067-referencias-na-montagem-arm64-no-macos.patch) e [`art/0068`](../../patches/art/0068-nterp-no-macos.patch). A regra é a do [ADR 0033](../../docs/adr/0033-nterp-com-a-base-da-janela-no-x20.md): a metade baixa do registrador é a referência, e quem lê o objeto ou marca o cartão completa o endereço antes.

Dois trabalhos separados, um para o que falta e outro para o que existe:

1. **Leitura do fonte**, ponto a ponto, atrás de quem usa uma referência sem completar. É a lista abaixo.
2. **Retirada de cada ponto**, um de cada vez, com a `libart` religada e os dois programas de teste rodando nela (`mutacoes.py`). Mostra se os testes perceberiam a falta. As saídas estão em [`mutacoes-cartoes.txt`](mutacoes-cartoes.txt) e [`mutacoes-referencias.txt`](mutacoes-referencias.txt).

## Quem marca cartão

A marca errada não falha na hora, e por isso cada ponto foi retirado sozinho, em três rodadas. **Os oito defeitos foram percebidos nas três, por dois caminhos independentes:** o `EscritasComColeta`, que confere o conteúdo, e a verificação de cartões do próprio ART, no modo `gcstress` dos testes.

| Ponto | Quem é o dono | De onde sai o endereço do cartão |
|---|---|---|
| `op_iput_object` | `w2`, o objeto | `WRITE_BARRIER_IF_OBJECT`: metade baixa do dono e base da janela, as duas deslocadas |
| `op_iput_object_slow_path`, campo volátil ou ainda não resolvido | `w2`, o objeto | a mesma macro |
| `op_sput_object` | `w0`, a classe | a mesma macro |
| `op_sput_object_slow_path` | `w0`, a classe | a mesma macro |
| `art_quick_aput_obj`, valor do tipo exato do componente | `x0`, a matriz | `NORMALIZE_HEAP_REF x0` na entrada |
| `art_quick_aput_obj`, valor de um subtipo | `x0`, a matriz | `x0` guardado inteiro na pilha durante a verificação de tipo |
| `filled-new-array`, em C++ (`DoFilledNewArray`) | a matriz nova | ponteiro inteiro, pelo `SetWithoutChecks` do ART. Conferido só na leitura |

Além de retirar a marca de cada um, a prova estragou a conta da macro de dois jeitos: o cartão pela metade baixa do endereço, e o cartão do valor no lugar do dono.

`iput` e `sput` dos outros tipos passam pela mesma macro com `is_object` igual a 0, e ela não gera nada.

**O primeiro teste não percebia cinco dos oito.** Ele escrevia por todos os caminhos nos mesmos objetos, e um cartão cobre 1 KB: a marca de um caminho escondia a falta de outro. O programa passou a escrever por um caminho de cada vez, com matrizes de um tamanho que mais ninguém usa.

## Quem lê objeto

| Grupo | O que é completado |
|---|---|
| `aget*`, `aput*`, `array-length`, `fill-array-data` | a matriz |
| `iget*`, `iput*`, nos dois caminhos | o objeto; no caminho lento, também a classe do método, para achar o campo |
| `sget*`, `sput*`, nos dois caminhos | a classe do campo; no caminho lento, também a do método |
| `check-cast`, `instance-of` | o objeto, a classe dele, as superclasses e os tipos de componente |
| `invoke-virtual`, `invoke-interface`, com e sem `/range` | o objeto e a classe dele. O nulo é comparado antes. A conta da tabela de métodos passou de `w` para `x` |
| `invoke-polymorphic`, com e sem `/range` | o `MethodHandle` ou `VarHandle` |
| `throw` | a exceção |
| `monitor-enter`, `monitor-exit` | o objeto, na entrada `art_quick_lock_object` ou `art_quick_unlock_object` |
| `ExecuteNterpWithClinitImpl` | a classe do método |
| Volta ao C++: os três stubs de chamada | o objeto devolvido |
| `art_quick_proxy_invoke_handler` | o `this`, que chega com 32 bits quando o C++ chama o proxy |

## Quem passa os 32 bits adiante, de propósito

| Ponto | Por que não completa |
|---|---|
| Argumentos de `invoke-*`, inclusive o `this` de `invoke-direct` e `invoke-super` | quem recebe guarda a metade baixa nos registradores do DEX e completa ao usar |
| `return-object` | o nterp que chamou guarda 32 bits; o C++ recebe completo pelos stubs |
| `move-object*`, `move-result-object`, comparações | só a metade baixa importa |
| Valor escrito por `iput-object`, `sput-object` e `aput-object` | o campo tem 32 bits |
| `const-string`, `const-class`, `new-instance`, `move-exception` | vêm do C++ com o ponteiro inteiro, e são guardados em 32 bits |

## Os pontos que a prova não percebe

De 144 retiradas que mudam o código gerado, 19 não foram percebidas. Todas foram lidas, e nenhuma esconde um defeito:

| Ponto | Por que nada muda |
|---|---|
| `aget-object`, `iget-object` e `sget-object`, no valor lido (6 pontos) | o valor só é guardado em 32 bits. O `UNPOISON_HEAP_REF` é do AOSP |
| `check-cast` e `instance-of` lentos, na superclasse do componente (2) | só é comparada com nulo |
| `throw`, `invoke-polymorphic` e `invoke-polymorphic/range` (3) | o C++ guarda o objeto num `Handle`, que é de 32 bits e completa ao ler. O ponto fica: entre a entrada e o `Handle`, o C++ tem um ponteiro errado na mão |
| `art_quick_lock_object_no_inline`, `art_quick_unlock_object_no_inline`, `art_quick_check_instance_of` e o dono em `art_quick_aput_obj` (5) | o nterp já chega com o endereço completo. Servem a quem chegar com 32 bits, como o código do JIT |
| `ExecuteNterpWithClinitImpl` (1) | só é usado num build de depuração do ART e depois do `fork` do zygote, que não existem aqui |
| `art_quick_osr_stub`, o resultado de um método trocado durante a execução (1) | só o JIT o usa |
| `art_quick_proxy_invoke_handler`, o `this` (fora da contagem) | ver o ponto 3 da [revisão](#a-revisão-independente) |
| `READ_BARRIER_MARK_INTROSPECTION_SLOW_PATH` (1) | é da barreira de leitura, que o nosso coletor não usa |

## Achado fora do nterp

Numa chamada por `MethodHandle` com o interpretador em C++, o ART comparava os 32 bits do registrador com o endereço inteiro do objeto, nunca achava referência, e o método chamado recebia nulo. O defeito já estava no pacote de `f9dd045`: `CadaInstrucao` cai nele com `NullPointerException`. Corrigido no [`art/0019`](../../patches/art/0019-referencias-comprimidas-pela-janela.patch), que tem os outros pontos do mesmo tipo.

## A revisão independente

Outra sessão leu os dois commits do nterp sem rodar nada, e não achou referência incompleta nem cartão errado. Achou três outras coisas, conferidas aqui:

**1. A pilha cheia derrubava o app. Corrigido.** O nterp percebe o fim da pilha lendo uma página protegida. Medido num programa em C, no macOS 26.7.5:

| Acesso | Sinal |
|---|---|
| Referência nula | `SIGSEGV` |
| Endereço sem mapa | `SIGSEGV` |
| Página protegida na pilha da thread principal do processo | `SIGSEGV` |
| Página protegida em qualquer outro lugar, inclusive na pilha das outras threads | `SIGBUS` |
| Arquivo mapeado que encolheu | `SIGBUS` |

O ART só tratava o `SIGSEGV`. Todo app roda numa thread que não é a principal, e uma recursão sem fim ali derrubava o processo. O `art/0013` passa o `SIGBUS` pelos mesmos tratadores. `PilhaCheia` enche a pilha por Java, por um proxy e pela JNI em oito threads: a do `main`, quatro do Java e três nativas, de 128 KB a 8 MB. O `TestesDoWebView` faz o mesmo com o motor do CEF aberto, que roda no mesmo processo e também usa `sigaction`. `ArquivoEncolhido` confere que um `SIGBUS` de verdade continua derrubando.

Quem mais depende de página protegida no Runtime:

| Quem | Como chega | Situação |
|---|---|---|
| Pilha cheia no nterp e no código do JIT | `SIGBUS` fora da principal | tratado, no código registrado como gerado |
| Referência nula no código do JIT | `SIGSEGV`, porque ele testa o nulo antes de somar a base | já era tratado. O agente do JIT confirmou pela leitura |
| Pausa por sinal, só no código do JIT | `SIGSEGV`, porque a leitura é no endereço zero | já era tratado |
| Pilha cheia em código nativo do APK, do CEF ou do ART | `SIGBUS` | derruba, como no Android com `SIGSEGV` |
| Faixas reservadas da janela do heap e das bibliotecas do APK | `SIGBUS` | só um defeito as toca, e derruba |

**2. O `gcstress` quase não percebia cartão que falta. Corrigido.** A coleta que ele pede é a completa. Com as opções de antes, o `CadaInstrucao` não percebeu nenhum dos oito defeitos, e cinco deles escaparam também do `EscritasComColeta` em alguma das três rodadas ([`mutacoes-so-com-gcstress.txt`](mutacoes-so-com-gcstress.txt)). O modo passou a usar também o `-Xgc:preverify`, com a verificação de cartões do ART ligada (`art/0069`). Ela percebe os oito defeitos nas três rodadas com o `CadaInstrucao`, que não foi escrito para isso ([`mutacoes-cartoes.txt`](mutacoes-cartoes.txt)). Limite dela: só olha objetos criados desde a última coleta.

**3. O `this` de um proxy chegava ao C++ com 32 bits. Corrigido.** Sem efeito no nosso build, porque o C++ o guarda num campo de 32 bits antes de ler. Só cairia num build de depuração do ART, que não temos, e por isso não há teste que falhe sem a correção.

A lacuna que ela apontou também fechou: os run-tests `952-invoke-custom` e `979-const-method-handle` entraram no subconjunto e passam nos dois interpretadores.

## O que não foi coberto

- `const-string/jumbo` e `move-object/16`, que só aparecem em DEX muito grande. São variações de largura das instruções cobertas.
- O caminho de volta do código compilado para o interpretador (`quick_exception_handler.cc`), que é do JIT.
