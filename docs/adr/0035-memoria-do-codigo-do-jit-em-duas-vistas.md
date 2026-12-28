---
status: accepted
---

# O código do JIT executa numa vista da memória e é gravado por outra

A memória do código do JIT é uma região `MAP_JIT`, que só executa, e uma segunda vista das mesmas páginas, que só lê e grava. A segunda fica fechada e abre só durante cada gravação. Nenhuma permissão nova entra no pacote. Aceito pelo dono do projeto em 2026-12-28; proposto em 2026-12-24, no [Degrau J](../roadmap/degrau-j-java-mais-rapido.md).

## O problema

O macOS só executa código sem assinatura em memória `MAP_JIT` ([ADR 0016](0016-memoria-do-codigo-carregado.md)). O modo comum de gravar nela é `pthread_jit_write_protect_np(0)`, que abre a escrita da thread em **toda** região `MAP_JIT` do processo. As bibliotecas nativas do APK estão em regiões assim. O protótipo abria tudo a cada método compilado, e às vezes esperava uma trava com tudo aberto.

## O que o experimento mostrou

Um programa em C, assinado com o hardened runtime e as permissões do pacote, neste MacBook (M4, macOS 26.7.5). O fonte está em [`evidencias/degrau-j/jit/`](../../evidencias/degrau-j/jit/).

| Operação | Resultado |
|---|---|
| Segunda vista por `mach_vm_remap` | Recusada, ou uma cópia sem ligação com a primeira |
| Segunda vista por `mach_make_memory_entry_64` e `mach_vm_map`, para leitura e escrita | Aceita: o que se grava nela executa na primeira |
| Tornar a segunda vista executável | Recusada |
| Gravar pela segunda vista aberta | Grava só ali. A primeira vista e as outras regiões `MAP_JIT` continuam fechadas |
| Abrir, gravar e fechar, com três threads executando o código | 30 µs |
| O mesmo por `pthread_jit_write_protect_np` | 0,02 µs |

## Como funciona

- O JIT do ART já trabalha com duas vistas no Android, por um arquivo em memória que o macOS não tem. Só a criação delas muda (`patches/art/0071`).
- `ScopedCodeCacheWrite` abre a segunda vista com `mprotect` e a fecha no fim. Quem remove um método toma a trava antes de abrir.
- Se o macOS recusar a segunda vista, o JIT não é criado, e o app roda no nterp.
- Os dados do JIT ficam na janela do heap, porque o código guarda o endereço da tabela de raízes em 32 bits. O código fica fora dela, onde o macOS o puser.

## O que um app hostil ganharia

- **Um app com código nativo hostil não ganha nada com nenhum dos dois modos.** Ele já executa o que quiser dentro do próprio processo, e pode abrir as regiões `MAP_JIT` por conta própria. O que o contém é o sandbox ([ADR 0029](0029-sandbox-por-perfil-proprio-na-inicializacao.md)).
- **O caso que importa é o do app honesto com um defeito**, explorado por um dado que chega da rede. Com a janela por thread, um endereço de destino corrompido na thread do compilador alcançaria o código de qualquer biblioteca. Com as duas vistas, alcança só o código do JIT, e as bibliotecas nunca ficam graváveis depois de carregadas.
- **O que sobra:** durante a gravação, a segunda vista está aberta para todas as threads do processo. Quem tiver uma escrita livre na memória, souber o endereço dela e acertar o momento pode trocar código do JIT. No Android a vista fica aberta sempre.

## Considered Options

- **`pthread_jit_write_protect_np`, com a janela no menor trecho possível:** recusada. É mais barata, mas continua abrindo as bibliotecas do APK.
- **Deixar a segunda vista sempre aberta**, como no Android: recusada. O custo de fechar é pequeno perto do de compilar.
- **`pthread_jit_write_with_callback_np`**, que só aceita gravar por funções declaradas: recusada. Pede uma permissão nova no pacote, e abre as mesmas regiões.

## Consequences

- A segunda vista usa chamadas documentadas do sistema numa combinação que a Apple não promete. Se uma versão do macOS a recusar, os apps continuam, mais lentos, e o aviso sai no log.
- A memória do código tem teto (`-Xjitmaxsize`), e o que não é mais usado sai dela.
