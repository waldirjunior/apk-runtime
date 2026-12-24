# Referências e cartões no código compilado

Leitura de todo ponto em que o código compilado lê, passa ou recebe uma referência, e de todo ponto que marca cartão, na árvore de `android-16.0.0_r4` com `patches/art`. A coluna **Falha sem a correção** diz o que aconteceria, e não o que foi observado, salvo onde dito. A regra também é conferida no código gerado, instrução a instrução ([resultado e ponto cego](codigo-gerado.txt)).

## A regra

| Onde está a referência | Forma |
|---|---|
| Num objeto, numa raiz do coletor, na pilha de um quadro compilado, num registrador de ponto flutuante | 32 bits, a metade baixa do endereço |
| Num registrador geral, produzida pelo próprio método | Endereço inteiro, ou nulo |
| Num registrador geral, vinda de outro método (argumento ou retorno) | Só a metade baixa é garantida |
| Num ponteiro do C++ (`mirror::Object*`, `JValue`, exceção da thread) | Endereço inteiro, ou nulo |

O coletor lê os registradores dos quadros compilados como ponteiros. Por isso a segunda linha é obrigatória, e não só conveniente.

## O código compilado completa

| Ponto | Função | No protótipo | Falha sem a correção |
|---|---|---|---|
| Campo, elemento de vetor, classe do objeto, supercl., tabela de interfaces | `MaybeUnpoisonHeapReference`, em toda leitura | sim | queda |
| Campo e elemento sem barreira de leitura | `MaybeGenerateReadBarrierSlow` | sim | queda |
| Raiz do coletor: classe do método, tabela de raízes do JIT, `ArtField` | `GenerateGcRootFieldLoad` | sim | queda |
| Endereço da entrada na tabela de raízes, literal de 32 bits | `VisitLoadClass`, `VisitLoadString`, `VisitLoadMethodType` | sim | queda |
| Endereço na imagem de boot, literal de 32 bits | `kJitBootImageAddress`, `LoadBootImageAddress` | **não** | queda; hoje não há imagem de boot |
| Classe do método na entrada, com verificação de `<clinit>` | `GenerateFrameEntry` | **não** | queda; o JIT de hoje não gera esse trecho |
| Argumentos | `VisitParameterValue` | sim, sem limpar a metade alta | endereço errado, se ela trouxer lixo |
| Retorno de chamada, inclusive nos caminhos lentos | `DecodeReturnedReference`, `MoveFromReturnRegister` | o segundo, **não** | queda ou coletor com ponteiro incompleto |
| Leitura da pilha, cópia de ponto flutuante | `MoveLocation`, `VisitInvokeInterface` | sim | queda |
| Cópia entre registradores e `HSelect` | `MoveLocation`, `VisitSelect` em 64 bits | sim | ponteiro incompleto |
| Objeto mais deslocamento | `VisitIntermediateAddress`, vetores, `instanceof` e `checkcast` de interface | sim | queda |
| Exceção pendente | `VisitLoadException`, `VisitClearException` em 64 bits | sim | exceção que não se apaga |
| Thread atual | `VisitThreadCurrentThread` | desligado | ponteiro incompleto |
| `String.compareTo` entre compressões diferentes | conta em 64 bits | desligado | queda |
| `MethodHandle` na pilha, e o retorno dele | `VisitMethodHandleInvokeExact` | desligado | queda |
| `Unsafe`, `VarHandle`, `Reference`, `arraycopy` | todas as leituras por `MaybeUnpoisonHeapReference` | desligado | nenhuma a mais |

## Do código compilado para o C++

| Ponto | Quem completa |
|---|---|
| `art_quick_invoke_stub`, `art_quick_invoke_static_stub`, `art_quick_osr_stub`: o `JValue` de quem devolve objeto | A montagem (`art/0067`). **É a causa da queda conhecida**, [provada](queda-conhecida.txt) |
| As 90 entradas rápidas que recebem objeto ou classe (alocação, `instanceof`, travas, campos sem resolver, `aput-object`, cópia de texto) | O chamador: o registrador vem do alocador de registradores, com o tipo da entrada, e já está completo |
| Trampolins (resolução, interpretador, JNI genérico, proxy, conflito de interface, polimórfico) | `QuickArgumentVisitor` guarda os registradores e lê 32 bits de cada um |
| Gancho de saída de método | `VisitMethodExitHook` recebe o retorno pelo alocador, já completo |
| Raízes nos registradores dos quadros, para o coletor | A segunda linha da regra |
| Volta ao interpretador | `quick_exception_handler.cc` lia o valor de 32 bits como ponteiro. **O protótipo não cobria.** Quem guarda trunca de novo, e por isso não caía; agora completa |
| Funções em C++ no lugar de métodos triviais | `small_pattern_matcher.cc` completa os argumentos. No protótipo estavam desligadas |

## Do C++ para o código compilado

Toda entrada rápida devolve `mirror::Object*` em `x0`, inteiro. O JNI genérico e a ponte com o interpretador também. A entrada de um método pelo C++ copia os argumentos de um vetor de 32 bits, e o método os completa. A troca de método em execução (OSR) copia os registradores do DEX para a pilha, em 32 bits, e o método os completa ao ler.

## Cartões

| Quem marca | De onde sai o cartão |
|---|---|
| Campo, elemento, `Unsafe`, `VarHandle` no código compilado | `CodeGeneratorARM64::MarkGCCard`, com o endereço inteiro do dono. Todo dono é registrador do próprio método, completo pela regra |
| Escrita em `Object[]` pelo caminho lento | `art_quick_aput_obj` completa os argumentos na entrada (`art/0067`) |
| nterp | Soma a base da janela à conta (`art/0068`) |
| C++ | `WriteBarrier`, sobre `ObjPtr` |
| Conferência do cartão (`CheckGCCardIsValid`) | Só com barreira de leitura, que este build não tem; a conta foi corrigida igual |

`HArraySet` marca o cartão antes de gravar. Com o vetor nulo, a marca cairia fora da tabela; não acontece, porque ele não aceita verificação implícita de nulo (`HArraySet::CanDoImplicitNullCheckOn` devolve falso).

## O que mais o protótipo tinha errado

| Ponto | Defeito | Correção |
|---|---|---|
| Chamada direta a nativo crítico | Usava a pilha do AAPCS64. A Apple empacota os argumentos: com mais de oito, o nativo leria valores errados | Com argumento na pilha, a chamada vai pelo trampolim genérico |
| Deslocamento de 32 bits do código ao mapa de pilha | Dependia de o kernel pôr o código logo acima da janela | Módulo 4 GiB, o tamanho da janela |
| Escrita no código | Abria todas as regiões `MAP_JIT`, e esperava trava com ela aberta | Segunda vista, e a trava antes |
