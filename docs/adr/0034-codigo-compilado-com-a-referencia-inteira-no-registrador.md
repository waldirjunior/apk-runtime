---
status: accepted
---

# No código do JIT, uma referência num registrador é o endereço inteiro

O compilador do ART passa a gerar código para o macOS em que toda referência que um método produz fica num registrador já como endereço, com a base da janela do heap que o registrador `x20` guarda ([ADR 0033](0033-nterp-com-a-base-da-janela-no-x20.md)). A que vem de outro método, como argumento ou retorno, é completada ao chegar. Aceito pelo dono do projeto em 2026-12-28; proposto em 2026-12-24, no [Degrau J](../roadmap/degrau-j-java-mais-rapido.md).

## O problema

- O gerador arm64 do ART usa os 32 bits de uma referência como endereço. No macOS eles são só a metade baixa ([ADR 0009](0009-janela-de-referencias-do-heap-alinhada-a-4-gib.md)).
- O nterp guarda as referências em 32 bits, na memória, e completa cada uma ao usar. O código compilado as deixa em registradores, e o coletor de lixo lê os registradores dos quadros parados **como ponteiros**. Um registrador pela metade ali não é só um defeito a corrigir no uso: é um ponteiro errado entregue ao coletor.

## Como funciona

| Onde está a referência | Forma |
|---|---|
| Objeto, raiz do coletor, pilha do quadro compilado, registrador de ponto flutuante | 32 bits |
| Registrador geral, produzida pelo próprio método | Endereço inteiro, ou nulo |
| Registrador geral, vinda de outro método | Só a metade baixa é garantida |

- **Ao ler:** `MaybeUnpoisonHeapReference`, que o AOSP já chama em toda leitura de referência de um objeto, passa a completar. As leituras que não passam por ela, como as raízes do coletor e a pilha, completam à parte.
- **Ao chegar:** todo argumento e todo retorno passam por `NormalizeHeapReference`, que limpa a metade alta antes.
- **O nulo continua zero.** A conta é um salto e um `orr`. A leitura por referência nula continua a falhar perto do endereço zero, e a verificação de nulo por sinal do ART não muda.
- **O cartão** do coletor sai do endereço inteiro do dono.
- **Os métodos comuns em montagem** (`String`, `Math`, `Unsafe`, `VarHandle`) seguem a mesma regra.

O patch é o `art/0070`, com o `art/0073` para os métodos comuns. A [auditoria](../../evidencias/degrau-j/jit/auditoria-das-referencias.md) lista cada ponto.

## Como se confere

`scripts/codigo_do_jit.py` lê o código que o compilador gerou, instrução a instrução e por todos os caminhos, e acusa todo endereço montado a partir de um registrador escrito pela metade. Nenhum endereço do processo cabe em 32 bits, então não há exceção à regra. A conferência não olha o fonte do gerador.

## Considered Options

- **Guardar 32 bits no registrador e completar em cada uso**, como o nterp: recusada. O coletor leria ponteiros errados, e um objeto usado várias vezes seria completado várias vezes.
- **Endereçar com a base e a metade como índice** (`ldr w0, [x20, w1, uxtw]`): recusada. Não aceita deslocamento, e quase toda leitura de campo tem um.
- **Somar a base sem testar o nulo:** recusada. O nulo viraria o começo da janela, e todo ponteiro nulo entregue ao C++ deixaria de ser nulo.
- **Garantir o endereço inteiro também entre métodos:** recusada. O nterp passa e devolve 32 bits, e a regra dele teria de mudar.

## Consequences

- Cada leitura de referência ganha duas instruções. O nterp faz a mesma conta em cada uso.
- Um coletor que mova objetos com barreira de leitura precisaria do `x20`, e este ADR teria de ser revisto.
- Um ponto novo do gerador, numa versão nova do Android, pode trazer uma leitura sem a conta. A conferência do código a acusa se algum teste passar por ela.
- A regra só vale no macOS (`ART_HEAP_REFERENCE_WINDOW`).
