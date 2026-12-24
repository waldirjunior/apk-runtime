---
status: accepted
---

# Shims de host para bionic e NDK em vez do bionic real

As bibliotecas `.so` do APK são carregadas por um loader ELF próprio e ligadas a shims que implementam as funções de `libc`, `libm`, `libdl`, `liblog`, `libandroid` e `libjnigraphics` sobre a libc e as APIs do sistema hospedeiro. O app enxerga arquivos ELF de fachada em `/system/lib64` para que a resolução por nome funcione. Decidido em 2026-12-18.

## Considered Options

- **Bionic real com syscalls Linux redirecionadas**: rejeitado. Exige emular a interface de syscalls do kernel Linux em cada hospedeiro, o que no Windows e no macOS é um projeto à parte.

## Consequences

- Cada função com diferença de ABI entre bionic e o hospedeiro (layout de struct, valores de `errno`, flags) precisa de tradução explícita, e a cobertura cresce app a app.
- Código nativo que faz syscall direta, sem passar pela libc, não funciona. As bibliotecas do App âncora não fazem.
