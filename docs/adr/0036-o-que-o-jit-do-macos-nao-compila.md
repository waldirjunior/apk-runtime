---
status: accepted
---

# O JIT do macOS não compila stubs de JNI nem vetoriza laços

No macOS, o JIT compila os métodos do DEX com o compilador otimizador do ART, na variante rápida e na completa. Ficam fora os stubs de JNI, a vetorização de laços e o compilador rápido (`FastCompiler`). Aceito pelo dono do projeto em 2026-12-28; proposto em 2026-12-24, no [Degrau J](../roadmap/degrau-j-java-mais-rapido.md).

## Por quê

| Parte | O que falta para o macOS | O que se perde sem ela |
|---|---|---|
| Stubs de JNI | A ABI da Apple empacota os argumentos que vão pela pilha, e o gerador segue a do Android | Quase nada. A chamada comum custa 784 instruções no nterp e 809 no JIT, e a `@FastNative`, 381 e 128. O caminho genérico é 0,9% do que o Orca Mobile pareado executa ([medição](../medicoes/degrau-j.md)) |
| Vetorização | O gerador de código vetorial não conhece a janela do heap | Velocidade em laços sobre vetores. Não foi medida; entra se um app mostrar que precisa |
| `FastCompiler` | Um gerador de código próprio, à parte do otimizador | Compilação mais curta na variante rápida, que passa a usar o otimizador |

A chamada de um método nativo continua pelo trampolim genérico, que já segue a ABI da Apple. A de um `@CriticalNative` sai direto do código compilado quando todos os argumentos cabem nos registradores.

## Consequences

- O patch é o `art/0072`. Cada parte pode entrar depois, sem mexer nas outras.
- O teste `667-jit-jni-stub`, que confere os stubs, fica fora do conjunto.
