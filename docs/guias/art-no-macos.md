# O ART no macOS

Este guia responde como o ART, a máquina virtual do Android que executa o código Java e Kotlin, foi compilado e posto para rodar como um processo comum do macOS em Apple Silicon.

Estado: o ART do Android 16 roda em `main` no macOS arm64 com o nterp, o interpretador em montagem, e com o JIT, que compila os métodos mais usados durante a execução. Nada é compilado na instalação, e o coletor é o de marcação e varredura.

## O problema

O AOSP, o código aberto do Android, não se compila no macOS desde o Android 11, e o `libart` (a biblioteca principal do ART) não declara o darwin no sistema de build dele ([pesquisa](../pesquisa/origem-do-framework-e-build-do-art-no-macos.md#3c-soong-e-macos-no-android-16)). O ART executa DEX, o bytecode do Android, e foi escrito para o núcleo do Linux. No macOS faltam coisas que ele usa sem perguntar: memória abaixo de 4 GiB, `futex` (a espera sobre um endereço), `userfaultfd` (tratamento de falta de página em modo de usuário), um `madvise` que zera memória e o formato de binário ELF.

O projeto partiu do [`tiann/art-darwin`](../pesquisa/inventario-art-darwin.md), um porte público do ART do Android 13. Ele serviu de referência, e as mudanças foram refeitas como patches próprios sobre o Android 16 ([ADR 0003](../adr/0003-art-portado-em-vez-de-hotspot.md)).

Em `main` há 45 patches em [`patches/art/`](../../patches/art) e 13 em [`patches/libcore/`](../../patches/libcore) (o `libcore` é a biblioteca de classes Java do Android). Nem todos são de porte, e cada um diz o motivo no cabeçalho ([regra](../../patches/README.md)).

## O build sai dos `Android.bp`, sem o Soong

O Soong é o sistema de build do AOSP, e os arquivos `Android.bp` descrevem cada módulo para ele. O Soong precisa da árvore completa do Android e não gera o ART para darwin. O projeto escreveu um leitor de `Android.bp` em Python ([`blueprint.py`](../../compilacao/ferramentas/blueprint.py)) que alimenta um projeto CMake ([`CMakeLists.txt`](../../compilacao/CMakeLists.txt)). Os fontes são copiados por clone APFS, recebem os patches e compilam com o clang das Command Line Tools ([ADR 0007](../adr/0007-build-do-art-fora-do-soong.md), [`compilacao/`](../../compilacao/README.md)).

Ler as listas de fontes não bastou. O Soong também põe opções em todo módulo, fora dos `Android.bp`. Reproduzi-las na mesma ordem eliminou a maior parte dos ajustes que pareciam ser de código ([D0.4](../roadmap/degrau-0-art-macos.md#d04)).

A montagem arm64 do ART foi escrita para ELF. O montador da Apple não aceita `.type`, `.size` nem `.hidden`, e trata um rótulo `.Lfoo` como símbolo comum, o que parte a função ao meio. A solução tem três partes: macros trocadas por patch ([0005](../../patches/art/0005-montagem-arm64-em-mach-o.patch)), uma cópia dos `.S` com os rótulos renomeados ([`montagem_macho.py`](../../compilacao/ferramentas/montagem_macho.py)) e apelidos de ligação para os nomes sem o sublinhado do Mach-O ([`simbolos_macho.py`](../../compilacao/ferramentas/simbolos_macho.py)).

Outras diferenças só aparecem ao executar:

- A página de memória do macOS arm64 tem 16 KiB. O ART compilado com página variável só perguntava o tamanho ao sistema no Linux e assumia 4 KiB no resto ([0001](../../patches/art/0001-pagina-do-sistema-no-macos.patch)).
- As bibliotecas dinâmicas terminam em `.dylib`, e o runtime pedia `.so` ([0022](../../patches/art/0022-nomes-das-nativas-no-macos.patch)).
- O Android fixa no Java os números do Linux para `errno`, `open` e sockets. A tradução fica no código nativo ([ADR 0008](../adr/0008-constantes-do-sistema-com-valores-do-android.md)).

## Os objetos ficam numa janela de 4 GiB no alto da memória

### Por que o macOS arm64 não mapeia abaixo de 4 GiB

O ART guarda cada referência a objeto em 32 bits. No Linux ele põe o heap (a área dos objetos) abaixo de 4 GiB, e a referência é o próprio endereço. No macOS arm64 essa faixa inteira é o `__PAGEZERO` do executável, um trecho sem permissão nenhuma. Um `mmap` com dica ali devolve um endereço alto, um `MAP_FIXED` falha, e um executável ligado com `__PAGEZERO` menor é morto ao iniciar, com código 137 ([experimento](../../evidencias/degrau-0/inventario/experimentos-do-hospedeiro.txt)).

A primeira execução da VM não dava erro: ela parava de produzir saída. Uma amostra de pilha mostrou o alocador do ART varrendo página por página a faixa abaixo de 4 GiB, atrás de um lugar que não existe ([D0.5](../roadmap/degrau-0-art-macos.md#d05)).

### A referência comprimida continua sendo os 32 bits baixos

`MemMap::Init` reserva 8 GiB sem permissão, fica com os 4 GiB que começam num múltiplo de 4 GiB e devolve o resto ([0017](../../patches/art/0017-janela-de-referencias-do-heap.patch)). Tudo o que o ART pedia "abaixo de 4 GiB" vai para dentro dessa janela. Comprimir uma referência é truncar o ponteiro. Descomprimir é somar a base, e a referência 0 continua nula, porque a primeira página da janela nunca é mapeada.

```mermaid
flowchart TB
  R["Referência de 32 bits: 0x0040_1000"] --> D["base | referência"]
  B["Base da janela: múltiplo de 4 GiB"] --> D
  D --> O["Objeto dentro da janela"]
  E["Ponto que esqueceu de somar a base"] --> Z["Endereço abaixo de 4 GiB: cai no __PAGEZERO"]
```

O alinhamento faz o porte ser pequeno. O `art-darwin` usa uma janela alinhada só à página, e precisa mudar todo ponto que comprime. Com o alinhamento a 4 GiB, quem comprime por truncamento continua certo sem patch. Quem esquece de descomprimir falha na hora, em vez de corromper algo que aparece depois ([ADR 0009](../adr/0009-janela-de-referencias-do-heap-alinhada-a-4-gib.md)).

Os pontos de descompressão estão em [0018](../../patches/art/0018-espacos-do-heap-na-janela.patch) e [0019](../../patches/art/0019-referencias-comprimidas-pela-janela.patch). A janela ocupa espaço de endereços, e não memória. A consequência é um teto: o `-Xmx` (o tamanho máximo do heap) fica perto de 1 GiB, porque o espaço principal e o de objetos grandes reservam a capacidade cada um. `-Xmx1g` inicia e `-Xmx1500m` não. Os apps rodam com `-Xmx128m` ([`lancamento.rs`](../../crates/host/src/lancamento.rs)).

## Como o coletor de lixo do ART roda no macOS

O coletor padrão do Android 16 é o CMC, que compacta o heap enquanto o app roda e depende de `userfaultfd` e `mremap`. O macOS não tem nenhum dos dois. **O projeto não portou o CMC.** O build escolhe o coletor `MS` do próprio ART, de marcação e varredura, com `ART_DEFAULT_GC_TYPE_IS_MS` e sem read barrier (o código que corrige referências durante a coleta) ([`CMakeLists.txt`](../../compilacao/CMakeLists.txt)). O `MS` marca os objetos alcançáveis e libera os outros, sem mover nada. No código do ART ele é o coletor não concorrente: o app fica parado enquanto ele trabalha.

O CMC ainda precisa compilar, porque o resto do ART se refere a ele. O patch [0012](../../patches/art/0012-cmc-sem-userfaultfd-no-macos.patch) troca `<linux/userfaultfd.h>` por declarações próprias e faz a abertura do `userfaultfd` falhar com `ENOSYS`. Escolher `-Xgc:CMC` no macOS não funciona.

Para o `MS` funcionar, cinco coisas tiveram de mudar:

1. **O heap precisava existir**, na janela descrita acima.
2. **A tabela de cartões** (um mapa que diz quais trechos do heap mudaram) passou a cobrir a janela ([0018](../../patches/art/0018-espacos-do-heap-na-janela.patch)).
3. **Os bitmaps de objetos grandes** cobriam de 0 a 4 GiB. A primeira coleta que encontrava um objeto grande abortava em `heap_bitmap-inl.h` com `Invalid object`, e três programas de teste não passavam ([0025](../../patches/art/0025-bitmaps-de-objetos-grandes-na-janela.patch)).
4. **Suspender as threads** usa `futex` (seção adiante).
5. **Memória liberada tem de voltar zerada**, e este foi o defeito que mais demorou a aparecer.

### A matriz nova vinha com lixo

O Java garante que uma matriz nova vem zerada. No Linux, `madvise(MADV_DONTNEED)` devolve a memória ao sistema e a leitura seguinte vê zeros. No macOS a mesma chamada não garante nada, e o conteúdo fica. O ART guarda objetos de 12 KB ou mais num espaço à parte, devolvia as páginas com `madvise` e as entregava de novo como estavam. Quase toda matriz grande nascia com o conteúdo de outra já coletada.

O defeito existiu desde o primeiro dia e só foi visto muito depois: o App âncora (o Orca Mobile, app público) recusava, algumas vezes, uma página baixada, porque um decodificador brotli lia o conteúdo anterior do buffer e a soma SHA-256 não conferia ([0086](../../patches/art/0086-objeto-grande-liberado-zerado-no-macos.patch), [relatório](../../evidencias/degrau-6/relatorio-do-pareamento.md#o-que-se-achou)). O teste [`MatrizesNovas`](../../tests/degrau-0-art-macos/vm/MatrizesNovas.java) suja, coleta e aloca de novo, de várias faixas de tamanho.

### Zerar e devolver sem escrever em cada página

O mesmo `madvise` tinha causado antes o problema oposto. O ART, sabendo que fora do Linux ele não zera, escrevia zeros com `memset` em tudo o que ia devolver, inclusive na capacidade máxima do heap ao iniciar. Todas as páginas ficavam residentes: o processo de um programa de uma linha ocupava 72 MB com `-Xmx64m` e 1,08 GB com `-Xmx1g`.

A solução é mapear páginas anônimas novas por cima do trecho, com `mmap` e `MAP_FIXED`. Isso zera e devolve numa operação só; as bordas que não enchem uma página continuam zeradas por escrita ([0030](../../patches/art/0030-zerar-e-devolver-memoria-no-macos.patch)). O `Os.madvise` chamado pelo app e o `madvise` das bibliotecas nativas seguem a mesma regra. A [auditoria](../pesquisa/memoria-que-volta-zerada.md) lista quem conta com zeros. Para o JIT ela foi refeita em 2026-12-28. Trocar de coletor exige refazê-la de novo.

## Sinais: o ART registra os tratadores, e o app não toma os dele

Um sinal é a interrupção que o sistema entrega a um processo, por exemplo `SIGSEGV` num acesso inválido à memória. No Android, o ART usa `SIGSEGV` de propósito para detectar referência nula e estouro de pilha, e certos coletores dependem de falhas de memória.

**Aqui o estouro de pilha usa sinal desde a entrada do nterp, em 2026-12-24.** O nterp lê um endereço abaixo da pilha, e, se ela acabou, a leitura cai numa página protegida. O interpretador em C++ compara o endereço e não depende disso. A referência nula, no nterp, é comparada com zero antes do uso. No código do JIT, ela é percebida por sinal, como no Android. O coletor `MS` não usa falta de página.

**O sinal não é o mesmo do Linux.** No macOS, um acesso a página protegida chega como `SIGBUS`, menos na pilha da thread principal do processo, em que chega como `SIGSEGV`. Um acesso a endereço sem mapa, inclusive o nulo, é `SIGSEGV`. O ART só esperava o `SIGSEGV`: a recursão sem fim lançava `StackOverflowError` na thread principal e derrubava o processo em qualquer outra, que é onde todo app roda. O teste do ART só enchia a pilha da principal. Agora o `SIGBUS` passa pelos mesmos tratadores, e cada um só aceita a falha que reconhece ([0013](../../patches/art/0013-tratador-de-falhas-no-macos.patch)). O de um arquivo mapeado que encolheu, por exemplo, continua derrubando o processo.

O ART continua registrando tratadores de `SIGSEGV` e `SIGBUS` ao iniciar, pela `libsigchain`, que encadeia tratadores de várias partes do processo. O build do AOSP põe no darwin uma versão falsa dela, que aborta nesse registro. O projeto compila a verdadeira, procurando `sigaction` na `libSystem` ([0020](../../patches/art/0020-sigchain-no-macos.patch)). O tratador lê os registradores pelo formato de contexto da Apple ([0013](../../patches/art/0013-tratador-de-falhas-no-macos.patch)). O que nenhum tratador reconhece vira relatório de queda: a [pilha nativa](../../patches/art/0024-pilha-nativa-no-macos.patch) sai pela cadeia de frame pointers. Sem o modo de desenvolvedor do macOS, o `lldb` não abre o processo, e essa pilha é o que resta.

Uma biblioteca nativa do APK que chame `sigaction` para `SIGILL`, `SIGTRAP`, `SIGABRT`, `SIGBUS`, `SIGFPE` ou `SIGSEGV` recebe `ENOTSUP` ([`sinais.rs`](../../crates/shims/src/sinais.rs)). Ver [bibliotecas nativas](bibliotecas-nativas.md).

Três outros sinais mudam de comportamento:

- Interromper E/S bloqueada usa `SIGIO`, porque não há sinais de tempo real ([libcore 0001](../../patches/libcore/0001-sinal-de-interrupcao-de-es-no-macos.patch)).
- Um `SIGPIPE` vai para o processo, e não só para a thread que escreveu. O app morria quando o servidor fechava a conexão ([0087](../../patches/art/0087-escrita-em-conexao-fechada-no-macos.patch)).
- Um `SIGQUIT` bloqueado e ignorado é descartado. A VM não terminava quando um script a punha em segundo plano ([0055](../../patches/art/0055-sinal-ignorado-no-fim-da-vm.patch)).

## Espera, relógios e pilhas

**`futex`.** Sem ele o `monitor.cc` do Android 16 não compila, e `LockSupport.park` vira um `sched_yield` que não espera nada. O macOS 14.4 tem `os_sync_wait_on_address`, e um cabeçalho novo oferece sobre ela as operações de `futex` que o ART usa ([0009](../../patches/art/0009-futex-no-macos.patch)). Essa é a versão mínima do sistema que o patch impõe. As bibliotecas do APK têm um `futex` à parte, que conta quantas threads acordou ([`futex.rs`](../../crates/shims/src/futex.rs)).

**Relógios.** O relógio monotônico do Linux para com a máquina dormindo. O `CLOCK_MONOTONIC` do macOS continua andando, e o que para é o `CLOCK_UPTIME_RAW`. Um prazo medido num e esperado no outro dura o tempo errado depois de o Mac dormir. O ART, o `System.nanoTime` e o `uptimeMillis` do framework passaram a usar o mesmo relógio ([0032](../../patches/art/0032-relogios-do-art-no-macos.patch), [libcore 0040](../../patches/libcore/0040-relogio-monotonico-no-macos.patch), [libutils](../../patches/system/core/0001-relogios-do-libutils-no-macos.patch)). Antes disso, o `uptimeMillis` era o relógio de parede, o `Choreographer` (o agendador de quadros) nunca vencia o prazo do desenho e a thread principal parava.

O tempo desde que o aparelho ligou, com o sono, é o `elapsedRealtime`, e no macOS ele é o `CLOCK_MONOTONIC_RAW`. O `CLOCK_MONOTONIC` do macOS também conta o sono, mas vem da hora do Mac: ele se desloca quando a hora é acertada. Num Mac que não tinha dormido, ele estava 5,66 s atrás do `CLOCK_UPTIME_RAW` e a diferença diminuía 40 ms por hora (uma leitura, 2026-12-29).

**Pilhas.** O macOS exige que a interface rode na thread principal do processo. Por isso o processo do app entrega a principal à janela e cria a VM numa segunda thread, com 8 MiB de pilha ([`processo_do_app.cpp`](../../glue/processo/processo_do_app.cpp)). O macOS também não tem prioridade (niceness) por thread: passar o id de uma thread a `setpriority` pode atingir outro processo ([0023](../../patches/art/0023-niceness-de-thread-no-macos.patch)).

## A ABI da Apple empacota os argumentos da pilha

A ABI é o contrato de como uma função passa argumentos à outra. No arm64 padrão, cada argumento que não cabe nos registradores ocupa 8 bytes na pilha. No arm64 da Apple, cada um ocupa o próprio tamanho: 1 byte para `boolean`, 4 para `int`. O trampolim genérico de JNI (o trecho do ART que chama uma função nativa a partir do Java) seguia a regra padrão. Um nativo do framework com 14 argumentos recebia um `float[]` inválido, e o processo caía ao medir texto ([0031](../../patches/art/0031-argumentos-de-pilha-na-abi-da-apple.patch)).

Os testes anteriores de JNI passavam, porque nenhum tinha argumentos suficientes para chegar à pilha. O programa `AbiJni` do [conjunto de testes DEX](../../apps/dex-testes/programas.json) cobre o caso.

## O nterp, e o interpretador em C++ de reserva

O nterp é o interpretador rápido do ART, escrito em montagem. Todo método começa nele, e o [JIT](#o-jit) compila os mais usados. O interpretador `switch`, em C++, continua no pacote, de reserva ([como voltar](#voltar-ao-nterp-ou-ao-interpretador-em-c)).

O obstáculo era a janela: a montagem usa a referência de 32 bits direto como endereço. Três coisas o resolveram ([ADR 0033](../adr/0033-nterp-com-a-base-da-janela-no-x20.md)):

- **A base da janela fica no registrador `x20`**, que o ART reserva para coletores que movem objetos e o nosso não usa. Quem lê um objeto ou marca o cartão dele completa o endereço antes ([0067](../../patches/art/0067-referencias-na-montagem-arm64-no-macos.patch), [0068](../../patches/art/0068-nterp-no-macos.patch)).
- **Esquecer a conversão num registrador inesperado é erro de compilação.** A macro do protótipo não emitia nada, em silêncio.
- **A montagem vira Mach-O no build**, a partir do fonte do AOSP ([`nterp_macho.py`](../../compilacao/ferramentas/nterp_macho.py)). Os saltos curtos entre instruções não atravessam símbolos no formato da Apple, e o nterp inteiro vira um símbolo só.

O risco maior era marcar o cartão errado. O app não cai na hora: o coletor libera um objeto em uso, e o estrago aparece longe. Um teste escreve referências por todos os caminhos com a coleta parcial rodando, e outro programa retira cada marca, uma por vez, e confere que o teste percebe. A primeira versão do teste não percebia cinco das oito, porque um cartão cobre 1 KB e um caminho escondia o outro ([auditoria](../../evidencias/degrau-j/auditoria-das-referencias.md)).

## O JIT

O JIT é o compilador do ART durante a execução. Ele vem ligado desde 2026-12-28, por decisão do dono do projeto. O que ele rende está em [desempenho](desempenho.md#o-jit). Três coisas mudam no macOS:

- **Num registrador do código compilado, uma referência é o endereço inteiro.** O coletor lê os registradores como ponteiros, e um deles pela metade seria um ponteiro errado ([ADR 0034](../adr/0034-codigo-compilado-com-a-referencia-inteira-no-registrador.md), [0070](../../patches/art/0070-referencias-no-codigo-compilado.patch)). Um roteiro confere isso no código gerado, instrução a instrução ([`codigo_do_jit.py`](../../scripts/codigo_do_jit.py)).
- **O código executa numa vista da memória e é gravado por outra.** A segunda só abre durante a gravação, e as bibliotecas do app continuam fechadas ([ADR 0035](../adr/0035-memoria-do-codigo-do-jit-em-duas-vistas.md), [0071](../../patches/art/0071-memoria-do-codigo-compilado-em-duas-vistas.patch)).
- **Ficam sem compilar** as chamadas a métodos nativos e os laços vetoriais ([ADR 0036](../adr/0036-o-que-o-jit-do-macos-nao-compila.md)).

### Voltar ao nterp ou ao interpretador em C++

O pacote não passa opção nenhuma sobre o JIT, porque o padrão do ART já é ligado. Uma opção da VM o desliga naquele processo:

| Opção | O que executa o Java |
|---|---|
| nenhuma | O nterp, e o JIT nos métodos mais usados |
| `-Xusejit:false` | Só o nterp |
| `-Xint` | Só o interpretador em C++ |

```sh
# Um programa Java
saida/pacote/executar -Xusejit:false -cp ARQUIVO Classe

# Um app instalado
saida/pacote/apk-runtime executar PACOTE --janela -- -Xusejit:false \
  -cp /system/framework/servicos.jar apkruntime.servicos.ProcessoDoApp /data/app/PACOTE/base.apk
```

O ART recusa `-Xusejit:true` junto com `-Xint`, e encerra o processo. Por isso o pacote não escreve `-Xusejit:true`: a volta por `-Xint` deixaria de funcionar.

## As classes do sistema não são verificadas de novo

Sem imagem de boot (classes do sistema preparadas de antemão), cada abertura verificava essas classes de novo. A opção `-Xverify:app` verifica só o que não vem do boot classpath ([0066](../../patches/art/0066-verificar-so-as-classes-do-app.patch)).

## Armadilhas

| Sintoma | Causa | Solução |
|---|---|---|
| A VM para de produzir saída ao iniciar | O alocador procura lugar abaixo de 4 GiB | Janela alta, [0017](../../patches/art/0017-janela-de-referencias-do-heap.patch) |
| `Invalid object` na primeira coleta com objeto grande | Bitmaps cobrindo [0, 4 GiB) | [0025](../../patches/art/0025-bitmaps-de-objetos-grandes-na-janela.patch) |
| `-Xgc:gcstress` termina rápido demais e não acha nada | Fora do Linux o ART não lia a pilha de quem aloca, e via um ponto de alocação só: uma coleta | [0069](../../patches/art/0069-gcstress-no-macos.patch) |
| `-Xgc:gcstress` passa, e falta marcar um cartão | A coleta que ele pede é a completa, que não usa os cartões | Somar `preverify`: antes de cada coleta, o ART confere os cartões dos objetos que apontam para recém-criados ([0069](../../patches/art/0069-gcstress-no-macos.patch)) |
| O processo cai com `SIGBUS` numa recursão sem fim, só fora da thread principal | Página protegida é `SIGBUS` no macOS | [0013](../../patches/art/0013-tratador-de-falhas-no-macos.patch) |
| Matriz nova com conteúdo antigo; soma de arquivo não confere | `madvise` não zera | [0086](../../patches/art/0086-objeto-grande-liberado-zerado-no-macos.patch) |
| VM aborta com `SetSpecialSignalHandlerFn is not exported` | `sigchain_fake.cc` no darwin | [0020](../../patches/art/0020-sigchain-no-macos.patch) |
| `elapsedRealtime` menor que `uptimeMillis` | O `CLOCK_MONOTONIC` do macOS vem da hora do Mac | [libutils](../../patches/system/core/0001-relogios-do-libutils-no-macos.patch) e [`tempo/macos.rs`](../../crates/host/src/sistema/tempo/macos.rs), com o `CLOCK_MONOTONIC_RAW` |
| Thread principal parada, sem desenhar | `uptimeMillis` e `nanoTime` em relógios diferentes | [libutils](../../patches/system/core/0001-relogios-do-libutils-no-macos.patch) |
| `Os.mmap` anônimo falha com `EBADF`; `MS_SYNC` descarta páginas | Números do Android passados ao macOS | [libcore 0087](../../patches/libcore/0087-mmap-msync-e-madvise-do-android-no-macos.patch) |
| Leitura em socket aceito falha com `EAGAIN` | No macOS o `accept` herda `O_NONBLOCK` | [libcore 0009](../../patches/libcore/0009-socket-aceito-sem-o-nonblock-no-macos.patch) |

## Números medidos

| O que | Valor | Onde foi medido |
|---|---|---|
| Início da VM, programa de uma linha, `-Xmx64m` (2026-12-19) | 0,22 s e 32,7 MB | [MacBook de 10 núcleos, macOS arm64](../medicoes/degrau-b.md) |
| Subconjunto dos testes do ART, 118 testes, quente (2026-12-19) | 53 s, pico de 296 MB | [MacBook de 10 núcleos, macOS arm64](../medicoes/degrau-0.md) |
| Alocar 4 GB em matrizes de 100 KB, antes e depois do patch 0086 (2026-12-23) | 296 ms e 277 ms | [mesma máquina, com outra carga](../../evidencias/degrau-6/custo-da-matriz-zerada.txt) |
| Tempo dentro dessas 184 coletas, antes e depois | 65 ms e 89 ms | idem |
| Memória do processo depois de coletar 60 MB, antes e depois | 94 MB e 28 MB | idem |
| Pausa do coletor na abertura do Orca Mobile, mediana | 4,5 ms | idem |

Os testes do ART que rodam são 28 arquivos de gtest (testes em C++) e 92 run-tests (programas Java com saída esperada). Os 90 da primeira lista passavam no fechamento do porte ([D0.7](../roadmap/degrau-0-art-macos.md#d07)), e os outros dois entraram com o nterp. Com o JIT, a verificação completa roda também a lista que confere o compilador, 642 run-tests no modo que compila tudo na primeira chamada ([`conjunto.txt`](../../tests/degrau-j-java-mais-rapido/jit/conjunto.txt)). Quatro casos de um gtest têm a afirmação trocada no macOS, de "abaixo de 4 GiB" para "dentro da janela" ([0027](../../patches/art/0027-mem-map-test-na-janela.patch)). Como eles rodam está em [testar um runtime](testar-um-runtime.md).

## Sem resposta ainda

- **Os coletores que movem objetos continuam sem adaptação.** Eles gravam o endereço novo de um objeto num campo de 32 bits do próprio objeto, e esse ponto não soma a base da janela ([0019](../../patches/art/0019-referencias-comprimidas-pela-janela.patch) o deixa de fora). Com o `MS` esse código não roda: a compactação de emergência do ART, que copia o heap quando falta memória, só atende o coletor `CMS`. Isto vem da leitura de `Heap::SupportHomogeneousSpaceCompactAndCollectorTransitions`, e nenhum teste provoca o caminho. Trocar de coletor exige adaptar esse ponto primeiro.
- O coletor concorrente `CMS` também não usa `userfaultfd`. Não há registro de que ele tenha sido testado, nem do motivo da escolha do `MS`.
- O despejo de heap não foi adaptado à janela nem exercitado ([ADR 0009](../adr/0009-janela-de-referencias-do-heap-alinhada-a-4-gib.md)).
- `Selector` e `WatchService` do NIO não têm implementação nativa no build: `EPoll` e `inotify` não existem no macOS ([D0.4](../roadmap/degrau-0-art-macos.md#d04)). Não foi conferido se algo posterior mudou isso.

## Onde ler mais

- [Degrau 0: ART no macOS](../roadmap/degrau-0-art-macos.md), a ordem em que os problemas apareceram.
- [ADR 0009](../adr/0009-janela-de-referencias-do-heap-alinhada-a-4-gib.md), a janela e o que ela exige de um compilador.
- [ADR 0007](../adr/0007-build-do-art-fora-do-soong.md), o build.
- [Patch 0017](../../patches/art/0017-janela-de-referencias-do-heap.patch), o código da janela.
- [Framework sem o sistema](framework-sem-o-sistema.md), o que roda em cima deste ART.
- [Windows e Linux](windows-e-linux.md), o que muda em outros hospedeiros.
