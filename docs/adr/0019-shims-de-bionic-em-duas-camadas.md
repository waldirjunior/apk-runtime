---
status: accepted
---

# Shims de bionic em duas camadas: primitivas no hospedeiro, comportamento do Android nos shims

O [ADR 0004](0004-shims-de-host-em-vez-de-bionic-real.md) decidiu que as bibliotecas do app ligam a shims sobre o hospedeiro. Este diz como eles são feitos. `crates/host/src/sistema` oferece as chamadas do sistema operacional numa interface sem nada do hospedeiro: tipos simples, constantes com os valores do Android e o erro já como errno do Android. `crates/shims` tem a ABI do Android e o comportamento do bionic, e não conhece o sistema operacional. Aceito pelo dono do projeto em 2026-12-23, no fechamento do Degrau 2.

## O que o APK mostra

Medido nas 31 bibliotecas arm64 do Orca Mobile 0.0.78 (`tests/degrau-2-biblioteca-nativa/`):

- São 259 símbolos exigidos de `libc`, 56 de `libm`, 4 de `liblog`, 16 de `libandroid` e 3 de `libjnigraphics`, mais uma referência fraca (`__cxa_thread_atexit_impl`) que o bionic atende. Nenhuma biblioteca importa `socket`, `getaddrinfo` nem `epoll`: as diferenças de `sockaddr` e `addrinfo` não entram.
- `syscall` recebe cinco números: `futex` (98), `getcpu` (168), `gettid` (178), `process_vm_readv` (270) e `getrandom` (278). O `process_vm_readv` está em 26 bibliotecas: é o desenrolador de pilha do C++, que lê uma instrução sem cair se o endereço não valer.
- `getauxval` só é chamada com `AT_HWCAP` e `AT_HWCAP2`; `sysconf`, com o tamanho da página e o número de CPUs.

## Como funciona

- **O que é puro fica nos shims, em Rust:** números, `printf` e `scanf`, UTF-8 e `wchar_t`, locales, datas, mensagens de erro. Não há o que pedir ao sistema, e o resultado é o do Android em qualquer hospedeiro. O `long double` de 128 bits, que o macOS não tem, é convertido com inteiros de precisão arbitrária e arredondado uma vez.
- **A sincronização fica no objeto do app.** Mutex, variável de condição, trava de leitura e escrita, `pthread_once` e semáforo usam os bytes do próprio objeto, no formato do bionic, sobre a espera por endereço do hospedeiro (`os_sync_wait_on_address` no macOS, que o build já exige; `WaitOnAddress` no Windows; `futex` no Linux). Os inicializadores estáticos valem como estão, e nada é alocado.
- **O errno do app é outro.** `__errno` devolve uma variável por thread com os valores do Android, e só os shims a escrevem.
- **Passagem direta** (`host::sistema::direto`) só para função com a mesma ABI, sem errno, estrutura nem constante diferente: 50 de `libm` e 19 de memória e texto.
- **O que o Runtime tem em C++** (log, propriedades, assets, bitmaps) chega por funções C que a cola registra (`crates/shims/include/shims/ligacoes.h`). Sem registro, a função falha e diz por quê no log.
- **O que não é atendido falha:** número de `syscall`, pedido de `ioctl`, comando de `fcntl` e opção de `prctl` fora dos usados voltam com o errno do kernel sem o recurso, e uma linha no log.
- **A tabela é a lista.** `scripts/cobertura-dos-shims` falha se faltar um símbolo que o app importa e também se sobrar um que ninguém importa.

## Como se confere

- **Testes de unidade por função**, em `crates/shims`, com o valor do Android em cada diferença de ABI: argumento menor que 32 bits com lixo na parte alta, estrutura, constante, errno.
- **Uma biblioteca de conformidade** (`tests/degrau-2-biblioteca-nativa/conformidade`), compilada com o NDK como a de um app e carregada pelo loader, chama cada símbolo das listas e compara com o valor do Android; os casos que acabam com o processo rodam cada um no seu. O teste falha se um símbolo da lista não tiver caso. Os valores esperados saem do código do bionic e da documentação: o projeto não usa emulador nem aparelho (`docs/plano.md`), e nenhum foi medido num Android real.

## Considered Options

- **Guardar no objeto do app um ponteiro para o `pthread_mutex_t` do hospedeiro**, criado no primeiro uso, como o apksim: rejeitado. Aloca por objeto, perde a memória do objeto que o app zera ou não destrói, exige um protocolo para dois primeiros usos simultâneos e distingue o ponteiro do inicializador estático pelo valor.
- **Chamar o `printf` do hospedeiro com a conversão reescrita:** rejeitado. Não faz o `long double`, muda com o locale do processo e, chamado com argumentos variáveis montados à mão, volta ao problema de ABI que o shim resolve.
- **`shims` depender do crate `libc`:** rejeitado pelo G7. A interface sem nada do hospedeiro é o que um porte precisa implementar.

## Consequences

- `getauxval(AT_HWCAP)` não anuncia `HWCAP_CPUID`, SVE nem SME: com o primeiro, as bibliotecas leem registradores que no macOS são instrução ilegal.
- `popen` falha: o app não tem `/system/bin/sh`, e o Runtime não executa processo filho. Quem o importa é o envio de e-mail do glog, que o React Native não usa.
- `sigaction` recusa os sinais que o ART trata (`SIGSEGV`, `SIGBUS`, `SIGILL`, `SIGTRAP`, `SIGFPE` e `SIGABRT`). No Android a `libsigchain` os divide entre o ART e o app; nenhuma biblioteca do Orca Mobile os define (só o Hermes, com `SIGPROF`).
- O mutex não herda a prioridade de quem espera, como o do bionic sem `PTHREAD_PRIO_INHERIT`; o do macOS herda.
- As versões do Unicode das classes de caractere são duas: a do Rust para letra, caixa e espaço, e a do ICU do Android 16 para dígito, pontuação e impressão.
- As marcas de `ATrace` não fazem nada: é o que o Android faz sem rastreador, e a cola do Java já é assim.
