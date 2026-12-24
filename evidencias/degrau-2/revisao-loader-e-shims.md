# Loader e shims depois das duas revisões, Degrau 2

Data: 2026-12-23. Cada ponto das revisões foi conferido com um teste antes de qualquer correção.

Nove dos doze pontos eram defeitos e estão corrigidos. Três não se sustentaram como descritos (3, 5 e 11), e o motivo está na tabela. Os testes novos acharam mais quatro defeitos, também corrigidos.

## Loader

| Ponto | Resultado | Teste |
|---|---|---|
| 1. `dlclose` ou `dlopen` dentro de um destrutor | Corrigido. Quem sai é escolhido uma biblioteca por vez, e quem está saindo ainda segura as dependências. A dependência aberta de novo no destrutor fica; pedir uma que já está saindo é erro, com o nome dela | `fechar_outra_no_destrutor…`, `dependencia_fechada…`, `dependencia_aberta…`, `quem_ja_esta_saindo…` |
| 2. Carga dupla com `DT_SONAME` diferente do nome do arquivo | Corrigido: o caminho canônico é comparado também ao abrir, e antes de montar | `nome_interno_diferente…` |
| 3. `DF_1_NODELETE` numa dependência | **Não se sustenta.** O `soinfo::can_unload` do Android 16 só olha a raiz do grupo, e a dependência marcada sai junto. O mesmo código mostrou outro desvio: lá, a biblioteca aberta com `RTLD_GLOBAL` nunca sai, e aqui saía com símbolos dela ligados em outras. Corrigido | `permanente_ou_global_fica…` |
| 4. `RTLD_DEFAULT` | Corrigido: procura no grupo com que a biblioteca carregou. O `RTLD_NEXT` tinha o mesmo defeito | `busca_sem_alca_ve_o_grupo…` |
| 5. Exceção de C++ através de `dl_iterate_phdr` e `pthread_once` | O processo aborta com "terminating due to uncaught exception", e no Android a exceção sai da função. **Mas nenhum app pode contar com isso lá:** o `pthread_once.cpp` diz que não aceita exceção e deixa o controle "em curso", e a chamada seguinte nunca volta; o `dl_iterate_phdr` deixa a trava do linker tomada. Sem correção | Medido com uma sonda |
| 6. Tabelas hostis | Corrigido: deslocamento de 32 a 63 no `DT_GNU_HASH`, índice que passa do último e grupo APS2 maior que os dados do arquivo são erro | `elf.rs`, `mais_relocacoes_empacotadas…` |
| 7. Versões de símbolo | Limite registrado. Nenhuma das 31 bibliotecas define um nome em mais de uma versão | Conferido com `llvm-readelf` |

## Shims

| Ponto | Resultado | Teste |
|---|---|---|
| 8. `CLOCK_MONOTONIC` | **O errado era o relógio, e não a espera.** No Linux ele para na suspensão, e as esperas contam nele. Passou a ser o `CLOCK_UPTIME_RAW` do macOS nos shims, no ART, no `System.nanoTime`, no `uptimeMillis` e no relógio dos quadros. O `CLOCK_BOOTTIME` e o `elapsedRealtime` continuam contando o sono. Neste Mac, a diferença era de 1 h 47 min em 21 h ligado | `relogios_pelos_numeros_do_android`, `Relogios` em `teste_nativos_do_framework.py` |
| 9. Bloqueio de SIGSEGV e SIGBUS | Corrigido: os dois saem do conjunto sem aviso, como faz a `libsigchain` | `falhas_de_memoria_nao_ficam_bloqueadas` |
| 10. `si_code` | Os números que chegam ao app são iguais nos dois sistemas. O defeito era outro: no `SIGCHLD`, o endereço ocupava o lugar do pid, do uid e do estado do filho. Corrigido, com o uid e o número do sinal do Android | `sinal_de_filho_diz_quem_e_como_acabou` |
| 11. `MADV_DONTNEED` em mapeamento privado de arquivo | **Não se sustenta:** a página escrita não é zerada. Ela fica como está, e o Linux releria o arquivo | `descarte_de_mapeamento_privado…` |
| 12. `readdir` e `strftime("%s")` | Corrigidos. Nome com mais de 255 bytes é `ENAMETOOLONG` ao criar e fica fora da lista, com log; `%s` lê a data no fuso do processo, como o `mktime` | `nome_com_mais_de_255_bytes…`, `diretorio_lido…`, `segundos_desde_1970…` |
| `chdir("/")` | Aceito. O resto da fachada não muda. O ADR 0012 ganhou uma nota | `relativo_parte_do_diretorio…` |

## O que os testes novos acharam

- **Todo `@CriticalNative` de um app recebia argumentos errados.** No modo restrito do ART, que é o do Runtime, `IsCriticalNative()` responde sempre não. O ART montava a chamada sem a `JNIEnv`, mas dizia à ponte que o método era comum, e ela trocava o primeiro argumento pela `JNIEnv`. A correção está em `patches/art/0033`.
- **`FUTEX_WAKE` contava threads que já estavam acordadas.** O macOS responde que acordou alguém enquanto a thread anterior não sai do kernel. O teste falhou em 1 de 3 execuções. O `futex` passou a ter fila por endereço, com a conta exata e a espera por máscara, que era recusada.
- **A chamada 135 (`rt_sigprocmask`) era recusada.** A `libc++` da NDK 30 a usa, no desenrolador de pilha, para saber se um endereço pode ser lido.
- **Dois testes de sinal dependiam da ordem** em que os outros rodavam. Já passam sozinhos.

## Testes pedidos

- **Canário:** o caso `__stack_chk_fail` da conformidade escreve além do vetor de verdade.
- **ELF hostil:** cada byte de cabeçalho, tabela e dados é trocado, e a biblioteca é montada, relocada e ligada.
- **`@FastNative` e `@CriticalNative` com o ART real:** uma capacidade nova do `hello-jni`, pelo nome e por `RegisterNatives`, com argumentos na pilha.
- **`dlopen` e `dlclose` com `dl_iterate_phdr` ao mesmo tempo:** no teste de C++, com exceções no meio.
- **`FUTEX_WAKE` com alguém esperando:** nos testes do crate e na conformidade.
- **Prova de execução:** cada função das listas passa por um trecho que marca a chamada. As 343 rodam. Sem os casos de matemática, o teste acusa cada função dela pelo nome.

`scripts/guardrails.py` confere o formato de `.c`. Todos os do projeto já estavam no formato.

## Limites

- Exceção de C++ não atravessa função do hospedeiro que chama código do app. Vale também para o `qsort`, em que o C++ garante a passagem: o processo aborta. No Orca Mobile, só o Hermes e o `libbarhopper` o importam.
- Versões de símbolo são ignoradas.
- `raise` chega ao tratador como `SI_USER`, e não `SI_TKILL`: o macOS não distingue os dois.
- `MADV_DONTNEED` não descarta o que foi escrito num mapeamento privado de arquivo.
