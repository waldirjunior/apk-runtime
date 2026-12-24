# O Runtime no Windows

2026-12-24, revisto no mesmo dia depois de uma revisão independente. Estudo, sem mudança no produto. A decisão de começar é do dono do projeto. A proposta de Degraus está em [`roadmap/windows-proposta.md`](../roadmap/windows-proposta.md), e as medições, em [`evidencias/windows`](../../evidencias/windows/LEIA.md).

De onde vem cada afirmação: **[M]** medido neste Mac, **[L]** lido no código, **[F]** fonte pública com link, **[S]** suposição. **Nada deste estudo rodou no Windows.**

## Recomendação

**Fazer o porte em x86_64, com o lado Android em ELF.** O ART, o libcore nativo e o framework gráfico são compilados para Android x86_64 com o NDK, neste Mac, e entram no processo do Windows pelo nosso loader, como as bibliotecas do APK já entram. Só a camada de hospedeiro e o CEF são código de Windows.

**É a melhor hipótese, e não uma prova.** O que está provado é que esse código compila e liga. Nada dele iniciou.

1. **É o caminho com menos patch.** Os 273 arquivos do runtime do ART, com o tratador de falhas, a montagem e o nterp, viram objetos ELF sem mudar nada, e o `libart.so` liga com 3 símbolos faltando. Como código nativo do Windows, compilam 49 [M].
2. **O Orca Mobile não precisa de tradução.** O APK traz as 31 bibliotecas em `x86_64` [M].
3. **O risco que pode matar o porte é o ART não se sustentar no processo do Windows**: retomar falhas, achar a pilha cheia, ter o heap nos 4 GiB baixos, receber memória zerada e desviar retornos com a [pilha protegida do processador](#cet-a-pilha-protegida). Dois projetos dizem ter o ART rodando ali ([abaixo](#o-que-já-existe)). Isso baixa a chance, e não prova nada para nós.
4. **O risco que pode matar o produto é o isolamento.** O processo principal do CEF, que hoje é o do app, não é suportado dentro de um AppContainer. No Windows ele precisa de [outro lugar](#o-cef-e-o-appcontainer).
5. **O nterp entra já no primeiro Degrau, e o JIT depois do Orca Mobile.**
6. **O primeiro "não" custa cerca de US$ 10**, numa máquina alugada por hora. O "sim" pede um PC de verdade, por causa da pilha protegida.

## 1. O que já serve

### Os crates

Linhas sem os testes [M]. "Compila" é o `cargo check` com o alvo do Windows (`x86_64-pc-windows-gnullvm`).

| Peça | Linhas | O que serve | O que muda |
|---|---|---|---|
| `instalacao` | 590 | Compila sem erro | Os nomes `.dylib` da lista de arquivos do Runtime |
| `instalador` | 3.800 | Compila sem erro: leitura do APK, assinatura, troca atômica | O Lançador, as credenciais e os comandos do macOS que ele executa |
| `shims` | 9.896 | A maior parte: formatação, Unicode, datas, sincronização | Quatro arquivos com instruções arm64 e a convenção de chamada |
| `loader` | 4.548 | Dependências, símbolos, `dlopen`, exceções C++ | Relocações, canário e máquina do ELF. A ponte JNI (1.467 linhas) deixa de ser usada |
| `host` | 21.702 | 42 dos 72 arquivos não dão erro | 30 arquivos, com 8.298 linhas e 463 erros |
| `glue/jni` | 4.238 | Quase tudo | Dois pontos do macOS |
| `glue/cef` | 3.236 | A lógica das páginas | Vira biblioteca do Windows, separada da parte JNI |
| `glue/processo` e `glue/libc` | 783 | O repasse da libc | O executável e o Lançador |
| `services`, em Java e Kotlin | 6.886 | Tudo: o DEX não depende do sistema | Nomes, como `codigoDoMacos` |

Os 42 arquivos sem erro no `host` não estão prontos: o compilador não vê um caminho do macOS num texto, nem uma suposição sobre descritores.

### Os patches

São 68. **Pela leitura dos motivos, 13 seguem para o Windows e 55 são só do macOS** [L]:

| Pasta | Total | Seguem | Por quê |
|---|---|---|---|
| `art` | 38 | 2 | `0003` (o `libart` sem compilador) e `0066` (verificar só o app). Os outros tratam de Mach-O, da janela do heap, da ABI da Apple e do que falta no macOS. O motivo de dois deles, `0030` e `0086`, [volta no Windows](#memória-zerada-e-o-coletor) |
| `libcore` | 13 | 0 | Em ELF o libcore fala com um Linux: constantes e nomes já são os do Android |
| `frameworks/base` | 10 | 10 | Janela viva, sem `Parcel`, ritmo dos quadros. O `0066` chama uma espera do hospedeiro, que o Windows precisa oferecer |
| `frameworks/native` | 1 | 1 | `Input` sem o `libbinder` |
| `system`, `libnativehelper`, `external` | 6 | 0 | Nomes, relógios e configuração do macOS |

### Onde a camada de hospedeiro vazou

**Fora do `host`: 18 pontos.** A verificação do G7 não vê nenhum: ela procura dependências e blocos `extern`, só em `crates/`, e não vê programa executado, nome de arquivo nem a cola em C++.

| Onde | O quê |
|---|---|
| [`runtimes.rs:159`](../../crates/instalador/src/runtimes.rs) | Executa `/bin/ln` |
| [`lancador.rs:36`](../../crates/instalador/src/lancador.rs), `:286` e `:337` | O pacote `.app`, o `xattr` e o `codesign` |
| [`apps_do_mac.rs:61`](../../crates/instalador/src/apps_do_mac.rs) | Executa o `osascript` |
| [`credenciais.rs:25`](../../crates/instalador/src/credenciais.rs) | Executa o `security` |
| [`main.rs:81`](../../crates/instalador/src/main.rs) e `:130` | Pastas do macOS |
| [`runtime.rs:10`](../../crates/instalacao/src/runtime.rs) | Nomes `.dylib` |
| [`elf.rs:9`](../../crates/loader/src/elf.rs) | O alinhamento mínimo é a página do macOS |
| [`processo.cpp:11`](../../glue/jni/processo.cpp) | `sysctl` |
| [`cofre.cpp:21`](../../glue/jni/cofre.cpp) | `memset_s` |
| [`preferencias.c:13`](../../glue/processo/preferencias.c) e [`lancador.c:6`](../../glue/processo/lancador.c) | CoreFoundation |
| [`auxiliar.cc:8`](../../glue/cef/auxiliar.cc) | A sandbox do CEF no macOS |
| [`hospedeiro.h:177`](../../crates/host/include/host/hospedeiro.h) e [`Hospedeiro.kt:237`](../../services/src/main/kotlin/apkruntime/servicos/Hospedeiro.kt) | O código de tecla do macOS na interface |
| [`paginas.h:47`](../../crates/host/include/host/paginas.h) | `IOSurface` no contrato da página |

**Presos ao arm64: 13 arquivos.** Não é vazamento de sistema, mas o x86_64 pede a outra metade de cada um:

- **`loader`:** `elf.rs:11` (máquina e relocações), `canario.rs`, `trampolim.rs:84`, `jni.rs:312`, `libdl.rs:113` e `fachada_elf.rs:189`.
- **`shims`:** `saltos.rs:58`, `variadicas.rs:168`, `matematica.rs:63`, `numeros.rs:4`, `chamadas.rs` (os números de `syscall`) e `sinais.rs:61` (o contexto).
- **`instalador`:** `bibliotecas.rs:15`, a ABI `arm64-v8a`.

**Dentro do `host`, o vazamento é outro:** a interface existe, mas em 30 arquivos a implementação do macOS está no mesmo arquivo que a parte comum. Cinco áreas já têm o macOS num arquivo próprio (janela, rede, fontes, certificados e constantes), e só a janela tem uma segunda implementação. Exemplos: a fila de mensagens sobre `kqueue` ([`fila.rs:18`](../../crates/host/src/fila.rs)), o relógio de quadros ([`quadros.rs:105`](../../crates/host/src/quadros.rs)), a espera por endereço ([`espera.rs:30`](../../crates/host/src/sistema/espera.rs)), o erro da thread ([`sistema.rs:53`](../../crates/host/src/sistema.rs)) e a memória de código ([`imagem.rs`](../../crates/host/src/imagem.rs)). Para o Linux são 160 erros em 19 arquivos, contra 463 no Windows.

## 2. O ART

### Dois caminhos

A lista de arquivos sai do `Android.bp` de cada módulo, para o `linux_bionic`, o alvo de computador com bionic que o AOSP [já mantém](https://android.googlesource.com/platform/build/soong/+/refs/tags/android-16.0.0_r4/cc/config/x86_linux_bionic_host.go) [F]. São objetos de verdade, sem patch, com o nterp ligado e o coletor de hoje ([o script](../../evidencias/windows/art_em_elf.py)).

| | **ELF pelo nosso loader** | Código nativo do Windows (PE) |
|---|---|---|
| Runtime do ART (`libart-runtime`) [M] | **273 de 273** | 49 de 273 |
| Desses, a montagem x86_64 e o nterp [M] | **5 de 5** | 0 de 5 |
| Compilador JIT (`libart-compiler`) [M] | **95 de 95** | 11 de 95 |
| Tudo o que o `libart` junta [M] | **607 de 608** | 256 de 608 |
| Nativo do `java.*` e da VM (libcore) [M] | **81 de 81** | 37 de 81 |
| O `libart.so` liga? [M] | **Sim, com 3 símbolos faltando** | Não tentei |
| Convenção de chamada | Uma só entre o ART, o código gerado, o framework e o APK | Troca em cada entrada do ART, em cada método nativo e em cada função da libc |
| Tamanho do `long` | 64 bits, como o AOSP espera | [32 bits](https://learn.microsoft.com/en-us/cpp/build/x64-software-conventions) [F] |
| Ponte JNI | Não existe | Uma nova, para x86_64 |
| Depurador e relatório de queda do Windows | **Não entendem o código** | Entendem |
| Memória do código | Privada de cada processo, salvo trabalho extra | Compartilhada entre os apps |

**A contagem do PE exagera a distância.** Só a falta do tipo `uint` barra 199 arquivos. Com ele, passam a compilar 63 de 273. O que sobra são os cabeçalhos do Linux, os sinais, os tamanhos de tipo e a montagem.

**A primeira versão dizia "266 de 266" e estava errada.** Ela partia da lista do macOS, trocando `arm64` por `x86_64` no nome, e deixava de fora, sem avisar, o que não achava: o tratador de falhas, que no x86_64 é o `arch/x86/fault_handler_x86.cc`. Também contava um arquivo duas vezes e não incluía o nterp. Agora o que falta aparece no relatório.

**O que falta para o `libart.so`:** uma função de log do bionic (`async_safe_format_log_va_list`), o desmontador do ART (`create_disassembler`) e a tradução de nomes do Rust na pilha nativa, que é também o único arquivo que não compila, por um cabeçalho de um projeto não baixado. Nenhum dos três é do funcionamento do ART.

O framework gráfico foi medido como antes, pela lista do macOS e só na sintaxe: 215 de 220 no `libhwui` e dependências, e 39 de 50 no `libandroid_runtime`, que tem a nossa cola. **Vale menos que o resto da tabela.**

**Não é o bionic real sobre chamadas do Linux**, que o [ADR 0004](../adr/0004-shims-de-host-em-vez-de-bionic-real.md) recusou. O ART passa a usar os shims que as bibliotecas do APK já usam. **São 352 símbolos da libc, e faltam 180.** É uma contagem de nomes, e não de trabalho [M]:

| Grupo | Símbolos | O que é |
|---|---|---|
| Arquivos e descritores | 53 | `open64`, `stat64`, `pipe2`, `epoll_*`, `inotify_*`. É o trabalho grande |
| Texto, números e tempo | 29 | Simples |
| Rede | 27 | Sockets sobre o Winsock |
| Identidade, grupos e limites | 27 | A fachada responde; as que mudam de usuário falham |
| Próprias do bionic | 17 | Propriedades, dono de descritor |
| Sinais | 13 | `sigaltstack` **não tem equivalente** no Windows: o tratador roda na pilha da thread |
| Processo filho | 9 | `fork`, `execv` e companhia. O Runtime não cria processo: falham com o erro do Android |
| Memória | 5 | `mincore`, `msync`, `process_vm_readv` |

O `mremap`, que os shims já atendem no macOS, também não existe no Windows. No ART, quem o chama é o coletor que não usamos e o JIT dividido com o zygote, que não temos [L].

**O preço do caminho ELF** é o diagnóstico. Será preciso um relatório de queda próprio, e os desvios de erro do Windows não atravessam essas funções. A saída conhecida é registrar tabelas com `RtlAddFunctionTable`; não conferi se basta.

### O que já existe

Li só a página pública de cada um, e nenhum código. Nenhum serve de base, por licença ou por regra do projeto.

| Projeto | O que diz | O que ensina |
|---|---|---|
| [android-for-windows, PR 28](https://github.com/anutk11/android-for-windows/pull/28), sem licença declarada, aberto em 2026-11-25 | Carrega o `libart.so` do Android 14, em **ELF**, num processo do Windows, com o `gs` reescrito para uma posição por thread. Relata 12 de 15 apps passando | O caminho ELF anda. Memória de 0,9 a 1,2 GB por app: o nosso orçamento é 700 MB |
| [Gesher](https://github.com/gesher-runtime/gesher), proprietário | O ART portado, com JIT, e um AppContainer por app, com administrador na instalação | O ART e o AppContainer convivem |
| [Shiraz](https://github.com/spectre-oss/shiraz), GPL-3.0 | O ART como `libart.dll`; a execução no Windows ainda está em aberto | O caminho PE custa mais |

Nada disso foi conferido por mim.

### O que cada mecanismo vira

| No Linux | No Windows | Situação |
|---|---|---|
| **Sinal de falha de memória** | Um tratador vetorado, chamado [antes de o sistema desfazer a pilha](https://learn.microsoft.com/en-us/windows/win32/debug/vectored-exception-handling) [F]. Ele muda os registradores e retoma, como o ART faz no Linux | A provar |
| **Pilha separada para sinais** | Não há: o aviso é escrito na pilha da própria thread [F, abaixo]. A sonda de pilha cheia do ART deixa uma folga, que precisa caber o aviso e o tratador | A provar, e talvez aumentar a folga |
| **Zona vermelha**, os 128 bytes abaixo do topo da pilha | O Windows considera essa memória [volátil](https://learn.microsoft.com/en-us/cpp/build/stack-usage) [F] | Nosso código é compilado sem ela (`-mno-red-zone`). As bibliotecas do APK a usam 19.528 vezes [M], e isso só importa se uma falha dentro delas for retomada, o que o Runtime não faz |
| **`mmap` e `mprotect`** | `VirtualAlloc2` e `MapViewOfFile3` com reservas que se dividem, a partir do [Windows 10 1803](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-mapviewoffile3) [F]. Sem elas, só há blocos de 64 KiB | Trabalho conhecido |
| **Heap nos 4 GiB baixos** | `VirtualAlloc2` aceita [um limite de endereço](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-virtualalloc2) [F]. O ajuste das referências do [ADR 0009](../adr/0009-janela-de-referencias-do-heap-alinhada-a-4-gib.md) não é preciso. Há uma página fixa do sistema perto dos 2 GiB [S], e o maior trecho livre fica menor | A provar em muitas aberturas. Sem espaço, o pedido tem de falhar, e nunca ir para cima dos 4 GiB: a referência seria cortada em silêncio |
| **`futex`** | `WaitOnAddress`, só dentro do processo, que basta. O [ADR 0019](../adr/0019-shims-de-bionic-em-duas-camadas.md) já o previa | Trabalho conhecido |
| **Suspender threads** | O ART não usa sinal para isso em x86_64: a thread confere um aviso [L]. Sinal entre threads aparece no fim da VM, no aborto e ao fechar um descritor em uso | Três pontos a refazer |
| **Pilha das threads** | O Windows aumenta a pilha página a página, e código do Android salta páginas: em 82 pontos o APK abre 4 KiB ou mais de uma vez [M] | Criar as threads com a pilha inteira já alocada |
| **A thread atual**, que o ART lê por `gs` na montagem e por `fs` no C++ | Nenhum dos dois serve | [Uma posição própria](#a-thread-atual-fs-e-gs) |
| **`madvise`, `userfaultfd` e `memfd`** | Nenhum existe | [Memória zerada e o coletor](#memória-zerada-e-o-coletor) |
| **Desviar um retorno** | A pilha protegida do processador pode recusar | [CET](#cet-a-pilha-protegida) |

### A thread atual: `fs` e `gs`

Compilado para Android, o ART guarda a thread atual em **dois** registradores. A primeira versão só tratava do `gs`:

| Registrador e uso | No fonte [L] | No código gerado [M] | No Windows |
|---|---|---|---|
| **`gs`**, na montagem e no nterp | 72 linhas | 1.545 leituras | É do sistema |
| **`gs`**, no código que o JIT gera | 36 pontos | não se aplica | O mesmo |
| **`fs`**, no C++ (`Thread::Current`) | 4 pontos, em 3 arquivos | 1.615 leituras | O sistema zera |
| **`fs`**, no canário de pilha | nenhum | 22.828 leituras | O mesmo |
| **`fs`**, no `thread_local` | 1 variável do ART em uso | 2 pontos | O mesmo |

Os 4 pontos do C++ são `thread-current-inl.h:37`, `thread.cc:1089` e `:2551` e `thread_list.cc:1631`. Todos passam por uma função só, `__get_tls`, de um cabeçalho do bionic que o NDK não traz e que nós temos de fornecer.

**Compilei tudo de novo sem o `fs`:** não sobrou nenhuma leitura nos 688 objetos, as 1.615 do C++ passaram para o `gs`, e o `libart.so` liga com os mesmos 3 símbolos faltando [M]. São três coisas, e nenhuma é patch no ART:

- **O nosso [`bionic/tls.h`](../../evidencias/windows/tls/bionic/tls.h)**, com `__get_tls` lendo uma posição de `gs`. Resolve o `Thread::Current`.
- **`-femulated-tls`** resolve o `thread_local`, e só ele. Cada acesso vira uma chamada de função. No ART é um contador do perfil de memória. No framework aparece no `Looper` e no Skia, a medir.
- **Sem canário no nosso código**, ou com o loader trocando as leituras, como faz nas bibliotecas do APK.

**O `gs` continua pedindo um patch no ART**, nas 72 linhas da montagem: ler a thread da posição própria, com uma instrução a mais. O JIT pede o mesmo nos 36 pontos dele.

A posição é um dos 64 espaços por thread do Windows. O lugar deles está na [estrutura publicada](https://learn.microsoft.com/en-us/windows/win32/api/winternl/ns-winternl-teb), com o aviso de que pode mudar [F]. O Runtime confere isso ao iniciar e recusa rodar se não bater.

### Memória zerada e o coletor

**O ART em ELF acredita que está num Linux**, e conta com três coisas que o Windows não tem [L]:

- **`madvise(MADV_DONTNEED)` devolve a memória e a entrega zerada.** O ART conta com o zero no RosAlloc, nos objetos grandes, na tabela de cartões e nos bitmaps. No macOS o mesmo engano deu matrizes com lixo, e os patches [`0030`](../../patches/art/0030-zerar-e-devolver-memoria-no-macos.patch) e [`0086`](../../patches/art/0086-objeto-grande-liberado-zerado-no-macos.patch) existem por isso ([a auditoria](memoria-que-volta-zerada.md)). No Windows, o `MEM_RESET` [não garante zeros](https://learn.microsoft.com/en-us/windows/win32/api/memoryapi/nf-memoryapi-virtualalloc2): é preciso devolver as páginas e pedi-las de novo [F]. O shim faz as duas coisas, com três cuidados: entre uma e outra a memória não existe; o segundo pedido pode falhar por falta de memória; e isso não vale para memória mapeada de arquivo ou partilhada.
- **`userfaultfd`**, de que depende o coletor padrão do Android 16, o CMC. **Ficamos no coletor de hoje**, marcação e varredura (`MS`), que não move objetos e não o usa. O ART pergunta por ele ao iniciar, e recebe que não há.
- **`memfd_create`**, com que o JIT vê o mesmo código com escrita e com execução. No Windows é uma seção de memória mapeada duas vezes. Só importa com o JIT.

O defeito do zero **não derruba na hora**. Por isso entra no experimento e no critério de parada.

### CET, a pilha protegida

Processadores Intel desde a 11ª geração móvel e AMD desde o Zen 3 guardam uma segunda pilha, só com os endereços de retorno, e conferem cada `ret` [[F]](https://techcommunity.microsoft.com/blog/windowsosplatform/developer-guidance-for-hardware-enforced-stack-protection/2163340). O ART desvia retornos de propósito [L]:

- **Exceções do Java no nterp e no código compilado, e as voltas ao interpretador**, terminam em `art_quick_do_long_jump`, com um `ret` para um endereço que ninguém chamou (`quick_entrypoints_x86_64.S:659`).
- **O tratador de falhas** escreve um endereço de retorno na pilha à mão (`fault_handler_x86.cc:322` e `:395`).
- As exceções C++ e o `longjmp` das bibliotecas do APK também voltam por onde não foram chamados.

**Quem liga a conferência é o executável.** O `bootstrap.exe`, a `libcef.dll` e todos os outros executáveis e bibliotecas do pacote oficial do CEF [vêm marcados](../../evidencias/windows/resultados.txt) para ela [M]. Um executável nosso de teste, sem a marca, diria sim sem ter provado nada.

O que a Microsoft documenta é favorável: no [modo de compatibilidade](https://learn.microsoft.com/en-us/windows/win32/api/winnt/ns-winnt-process_mitigation_user_shadow_stack_policy), o padrão, só é fatal o desvio dentro de um módulo marcado, e o [código dinâmico é tolerado](https://techcommunity.microsoft.com/blog/windowsosplatform/developer-guidance-for-hardware-enforced-stack-protection/2163340) [F]. O nosso ELF é código dinâmico. Falta provar três coisas:

1. Que é assim mesmo.
2. Quanto custa cada desvio tolerado, porque exceção do Java é comum.
3. Que o tratador de falhas pode mandar a thread para dentro do ELF.

**O modo estrito mataria o ART.** Uma empresa pode impô-lo aos programas dela, e o produto precisa dizer que não roda assim.

### Interpretador, nterp e JIT

- **Interpretador `switch` primeiro**, para isolar defeitos.
- **O nterp em seguida, no mesmo Degrau.** Ele depende do tratador de falhas e da sonda de pilha [L]. Na montagem, pede o mesmo patch do `gs`.
- **O JIT depois do Orca Mobile**, com o critério do [estudo do desempenho](desempenho-do-java.md#riscos-do-jit). O gerador x86_64 do AOSP serve, e a memória dupla de escrita e execução existe no Windows. Mudam os 36 pontos de `gs`.

## 3. As bibliotecas do APK

### x86_64, a primeira entrega

O APK oficial tem quatro ABIs, com as mesmas 31 bibliotecas em cada uma [M]. As de `x86_64` pedem 358 símbolos do sistema, contra 358 em `arm64`, e só três são novos: `lround`, `llround` e um da própria biblioteca de leitura de QR.

| Ponto | Como fica |
|---|---|
| **Troca de convenção** | Cada shim é declarado `extern "sysv64"` em Rust, e o [compilador faz a troca](https://doc.rust-lang.org/reference/items/external-blocks.html) [F]. Conferi o código gerado nas duas direções [M]: na entrada pelo Windows, ele salva `rdi`, `rsi` e `xmm6` a `xmm15`, que o código do Android pode sujar. São 291 funções nos shims, por macro |
| **Callbacks** | O ponteiro do app tem tipo próprio (`extern "sysv64" fn`), e chamá-lo pela convenção errada não compila. O Windows nunca recebe um ponteiro do app: recebe uma função nossa |
| **Variádicas** | O Rust não define funções variádicas estáveis. É refazer para x86_64 a entrada em montagem que os shims já têm, em [`variadicas.rs:168`](../../crates/shims/src/variadicas.rs), e a `va_list` |
| **Canário de pilha (`fs`)** | **As 55.365 leituras de `fs:` são todas do canário, numa forma só, de 9 bytes** [M]. O loader as troca, no lugar, por uma leitura da página que ele já põe no fim da imagem. É o que o [ADR 0016](../adr/0016-memoria-do-codigo-carregado.md) faz no macOS |
| **TLS do ELF** | Nenhuma das 31 usa [M]. As nossas são compiladas [sem ele](#a-thread-atual-fs-e-gs) |
| **Relocações compactas** | A `libexpo-modules-v2.so` usa o formato APS2 do Android (`DT_ANDROID_RELA`), também em x86_64 [M]. O loader já o lê em arm64, e só mudam os tipos. A primeira versão contou só as tabelas comuns |
| **Exceções C++** | O desenrolador vem na biblioteca do APK e lê as tabelas do ELF: não passa pelo Windows. O loader já entrega essas tabelas. Exceção não atravessa a fronteira: nenhum shim lança, e a que escapar encerra o processo com o motivo |
| **Chamada direta ao kernel** | Há **uma** instrução `syscall`, na biblioteca de QR, que está fora da entrega [M]. No Windows ela pediria outro serviço ao sistema, com o mesmo número. O loader precisa trocá-la ou recusar a biblioteca |

**O canário trocado funciona.** A `libsodium.so` x86_64 do APK, num processo do macOS sob o Rosetta, calculou um SHA-256 e assinou em Ed25519 com o resultado certo, chamada e chamando de volta pela convenção do Windows. Sem a troca, cai na primeira função [M].

**Não dá para usar o `fs` como no Linux.** Um projeto público que roda as bibliotecas do Minecraft para Android no Windows mediu que [o sistema zera a base do `fs`](https://github.com/ChuuniKingdom/Minecraft-APK-Windows/issues/14) quando troca de thread, e acabou reescrevendo as leituras [F, dezembro de 2026]. Ele e os portes de jogos do PlayStation 4 mostram que código System V roda no Windows sem VM. Li só os textos deles.

### Apps só com ARM64, e Windows em ARM

- **App só com ARM64 num PC x86_64:** o Instalador recusa e diz por quê, como hoje faz o contrário. A tradução [continua sem opção limpa](traducao-arm64-x86_64-windows.md) e fica fora.
- **App com x86_64 no Windows em ARM:** o emulador do próprio Windows deve rodar o Runtime x86_64 inteiro [S]. É o que se tenta primeiro.
- **Runtime nativo para Windows em ARM:** a chamada comum é [a mesma do Android](https://learn.microsoft.com/en-us/cpp/build/arm64-windows-abi-conventions), e mudam as variádicas e o registrador `x18`, que é do sistema [F]. O loader e os shims de arm64 de hoje servem quase inteiros. Vale depois: a TrendForce previa [3,2% dos notebooks em 2026](https://windowsforum.com/news/windows-11-arm-vs-x86-business-laptops-dell-and-lenovo-on-compatibility-and-fleet-planning.454808/) [F, por fonte secundária].

## 4. Compilador e ferramentas

| O que | Com o quê | Onde |
|---|---|---|
| ART, libcore nativo, framework gráfico, Skia em CPU | clang do NDK, para Android x86_64 | **Neste Mac** [M, menos o Skia, que não testei] |
| `framework.jar`, boot classpath, serviços | Os mesmos arquivos do macOS | Neste Mac |
| `host`, Instalador, Lançador | Rust com o alvo `gnullvm` e a [llvm-mingw](https://github.com/mstorsjo/llvm-mingw) | **Neste Mac**; o `cargo check` já roda [M] |
| Cola do CEF | A mesma, pela interface C do CEF. A C++ do CEF é feita para o compilador da Microsoft, e não testei com a llvm-mingw | Neste Mac [S]; se falhar, clang-cl com o SDK do Windows |
| CEF | [Pacote oficial](https://cef-builds.spotifycdn.com/index.html) `windows64`, da mesma versão de hoje (158.0.7), 181 MB | Só baixar |
| `d3dcompiler_47.dll`, dentro do pacote do CEF | **É da Microsoft, e o `CREDITS.html` não a cita** [M] | A exceção do G1 cobre só o que ele lista: pede decisão. A Microsoft [permite levá-la com o app](https://learn.microsoft.com/en-us/windows/win32/directx-sdk--august-2009-) [F], e o CEF a trata como opcional |

**MinGW, e não clang-cl, enquanto o CEF deixar.** As ferramentas de linha de comando da Microsoft trazem licença própria, que não analisei, e baixá-las num Mac não é caminho apoiado. A llvm-mingw é só ferramenta aberta. O [Skia recomenda o clang](https://skia.org/docs/user/build/) no Windows [F]; em ELF ele já é compilado com clang.

**O que dá para testar neste Mac.** Mais do que eu esperava:

- **O ART em ELF pode iniciar aqui, sob o Rosetta**, antes de haver um PC. Um processo x86_64 tem os 4 GiB baixos livres e páginas de 4 KiB [M], e o macOS também fica com o `gs`, como o Windows. Prova o loader, os shims e o ART juntos. Não prova falhas, memória nem threads do Windows. **É trabalho grande, e não uma sonda:** pede o loader e boa parte dos shims em x86_64.
- **Tem prazo:** o [macOS 27 é o último com o Rosetta](https://developer.apple.com/news/?id=w5ngl9k2) para apps comuns [F].

**O que exige um PC com Windows:** tratador de falhas, memória baixa, pilhas, janela, teclado, sandbox, CEF, medições e assinatura. **O Wine serve para pouco:** ele imita justamente o que precisa ser provado, e neste Mac ainda rodaria sobre o Rosetta. No máximo, um teste rápido de que o executável abre. Não vale instalar.

## 5. O sistema em volta

| Peça | No Windows | Observação |
|---|---|---|
| **Janela e desenho** | Janela Win32, com Direct3D 11 e DirectComposition mostrando o buffer do Skia | O contrato dos três buffers do [ADR 0014](../adr/0014-camada-de-hospedeiro-da-janela.md) serve |
| **Ritmo dos quadros** | Espera pelo monitor e temporizador de alta resolução | O temporizador comum tem o mesmo defeito que custou quadros no macOS [S] |
| **Teclado e acentos** | Texto composto pelo sistema (TSF), e a tecla à parte | O contrato de dois eventos serve. Testar ABNT2, tecla morta, AltGr e emoji |
| **Área de transferência** | A do Win32, em texto Unicode | |
| **WebView** | CEF com textura compartilhada do Direct3D | Desde a versão 138, a sandbox do CEF pede [o executável `bootstrap.exe`](https://chromiumembedded.github.io/cef/sandbox_setup.html) e o app como DLL [F]. Isso decide a forma do processo do motor, que [não deve ser o do app](#o-cef-e-o-appcontainer) |
| **Rede** | Winsock, atrás de uma tabela de descritores nossa | **É o maior trabalho do `host`**: no Windows, socket, arquivo e pipe não são o mesmo tipo, e o Android os mistura em `poll` e `epoll` |
| **Certificados** | O repositório de raízes do usuário | O Windows baixa raízes só quando precisa [S]: listar pode não trazer todas |
| **Arquivos** | A fachada de caminhos do [ADR 0012](../adr/0012-caminhos-do-android-no-processo-inteiro.md) | Apagar arquivo aberto, nomes com `:` e maiúsculas pedem regra própria |
| **Cofre** | A chave mestra cifrada pela DPAPI, num arquivo da Instalação | Ver abaixo |
| **Instalação** | Runtime em `%LOCALAPPDATA%`, uma pasta por versão, sem administrador | O link `atual` vira arquivo com o nome da versão: criar link simbólico pede privilégio |
| **Lançador** | Um executável só, assinado por nós, e um atalho por app com nome, ícone e identidade próprios. Fica vivo como [acompanhante](#o-orca-no-mesmo-computador) | Gerar um `.exe` por app no PC do usuário quebraria a assinatura |

**O cofre protege menos do que no Mac.** A DPAPI entrega a chave a [qualquer programa do mesmo usuário](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata) [F]; o Keychain confere quem pede. O Credential Manager tem o mesmo alcance [S]. Contra outros apps do Runtime, quem protege é o AppContainer. É aceitável, e precisa ser dito.

### O que isola de verdade

O código nativo do APK pode chamar o Windows direto, sem passar por nós. **Só o que o kernel confere vale:**

- **AppContainer: é a proteção.** Nega por padrão [arquivos, registro, rede, outros processos, janelas e credenciais](https://learn.microsoft.com/en-us/windows/win32/secauthz/appcontainer-isolation) [F]. É dado ao criar o processo, e não depois. O Lançador fica de fora, abre a chave mestra e cria o processo do app já isolado.
- **Job Object: não isola, administra.** [Limita recursos e encerra tudo junto](https://learn.microsoft.com/en-us/windows/win32/procthread/job-objects) [F]. Garante que nada sobre com o app fechado.
- **A fachada de caminhos não protege** contra código nativo, como já se sabe no macOS.
- **O isolamento de apps Win32 da Microsoft** é [prévia, só no Windows 11 24H2](https://learn.microsoft.com/en-us/windows/win32/secauthz/app-isolation-overview) [F, página de maio de 2025]. Não serve de base.

Dois problemas mudam o desenho: o AppContainer bloqueia conexões com o próprio computador, onde está o Orca desktop, e o processo principal do CEF não é suportado dentro dele.

### O Orca no mesmo computador

**Liberar o app pede administrador.** A Microsoft diz que a liberação [só serve para teste e exige administrador](https://learn.microsoft.com/en-us/windows/uwp/communication/interprocess-communication). O Project Zero, que leu o mecanismo por dentro, [diz o mesmo](https://projectzero.google/2021/08/understanding-network-access-windows-app.html), e que o bloqueio vale também para o endereço de rede do próprio PC, e não só para `127.0.0.1` [F]. Com a liberação, a instalação sem administrador acabaria.

**A saída é o acompanhante**, um processo do Runtime que fica fora do isolamento, como já existe no macOS para o navegador ([ADR 0031](../adr/0031-endereco-da-web-aberto-fora-do-sandbox.md)):

1. O Lançador cria o app isolado e segue vivo como acompanhante, ligado a ele por um canal herdado, que nenhum outro programa abre.
2. O app conecta a um endereço deste PC. A libc de fachada reconhece o endereço e pede o socket ao acompanhante.
3. O acompanhante confere a regra (só conectar, só TCP, só com a permissão INTERNET), **cria e conecta o socket**, e o entrega pronto ao app com `WSADuplicateSocket`. Os dados não passam por ele.

O Project Zero mostra que o Windows guarda a identidade de **quem criou o socket** [F]. Por isso deve funcionar [S]. Se não funcionar, o acompanhante repassa os dados, com uma cópia a mais. O código nativo do APK não escapa disso: sem o acompanhante, o kernel o barra.

O alcance fica igual ao [aceito no macOS](../adr/0029-sandbox-por-perfil-proprio-na-inicializacao.md): o app fala com qualquer serviço deste PC.

### O CEF e o AppContainer

No macOS o motor das páginas roda no processo do app ([ADR 0022](../adr/0022-motor-das-paginas-no-processo-do-app.md)). No Windows, isso poria o **processo principal** do Chromium dentro do AppContainer, e não só os auxiliares.

- **O mantenedor do CEF diz que não é suportado:** esse processo usa funções do sistema que o AppContainer nega ([fórum do CEF, julho de 2019](https://www.magpcss.org/ceforum/viewtopic.php?f=6&t=16889)) [F]. Li a resposta no resumo de uma busca, porque o site recusou a conexão. É antiga, e não achei nada que a desminta.
- **O desenho do Chromium pressupõe o contrário:** o processo principal é o [controlador com privilégio](https://chromium.googlesource.com/chromium/src/+/main/docs/design/sandbox.md), que cria os isolados [F].

| Opção | A favor | Contra |
|---|---|---|
| **A. O motor num processo próprio, fora do AppContainer** | É como o Chromium foi feito para rodar. A página ganha a sandbox dele, que no macOS não tem | Um processo a mais, com a memória dele, e um protocolo entre os dois. O motor não pode obedecer a qualquer pedido do app |
| B. Tudo dentro, com os auxiliares herdando o isolamento | É o desenho de hoje | Sem suporte. Pode quebrar a cada versão |
| C. O app inteiro sem AppContainer, com token restrito | Mais simples | Protege bem menos |

**Recomendo a A**, com um ADR próprio do Windows. O 0022 recusou o processo separado no macOS, e lá segue valendo. A W0.3 testa a A e a B antes da escolha. A opção A traz um ganho: a marca da pilha protegida fica no processo do motor, e não no do app. O WebView2 da Microsoft não foi avaliado.

### Assinatura

- **O serviço barato da Microsoft não atende o Brasil.** O Artifact Signing custa cerca de US$ 9,99 por mês, e [a lista de países](https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart) não o inclui [F].
- **Certificado comum (OV):** [de US$ 150 a 300 por ano](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options), com a chave em dispositivo próprio [F].
- **O caro (EV) não compensa:** desde 2024 ele não evita mais o aviso do SmartScreen [F, mesma página]. O aviso some com o tempo de uso.
- **Pela Microsoft Store** a assinatura do pacote MSIX é grátis [F, mesma página]. Pede aprovação da loja, que não avaliei para um programa que executa APKs.
- **Nossos arquivos ELF o Windows não confere.** O Lançador precisa conferir a lista de resumos deles antes de carregar.
- **Antivírus:** código em memória, fora de um arquivo do Windows, pode levantar suspeita [S]. Vale para as bibliotecas do APK em qualquer caminho.

## 6. Os riscos, em ordem

| | Risco | O experimento mais barato | Se falhar |
|---|---|---|---|
| 1 | **O ART não se sustenta num processo do Windows**: falha retomada, pilha cheia, 4 GiB baixos, memória zerada, retorno desviado | **O primeiro experimento**, abaixo | Falhas: verificações explícitas, só com o interpretador `switch`. 4 GiB: a janela do ADR 0009. Pilha protegida: um executável do app sem a marca, que a opção A permite. Se nem isso, o porte para |
| 2 | **O isolamento não fecha**: o CEF, o `localhost` ou a janela não convivem com o AppContainer | O exemplo oficial do CEF fora e dentro dele, e o socket entregue pelo acompanhante | Opção C, que protege menos: decisão do dono do projeto |
| 3 | O ART em ELF compila e não roda | Iniciá-lo neste Mac, sob o Rosetta | O caminho PE, com a maior parte do runtime por patchar |
| 4 | A tabela de descritores não reproduz `epoll`, `poll` e pipes do Android | Um programa com os casos da fila de mensagens e do OkHttp | Mais trabalho; não impede |
| 5 | A memória passa do orçamento: o projeto mais parecido relata de 0,9 a 1,2 GB por app | Medir já no W2, e não só no W4 | Partilhar o código entre os apps; rever o heap |
| 6 | O CEF não liga com o MinGW | O exemplo mínimo pela interface C | clang-cl e o SDK da Microsoft, com a licença analisada |
| 7 | Quedas sem diagnóstico, por não haver suporte a ELF | Derrubar de propósito e ler a pilha pelo nosso relatório | Gerar tabelas do Windows no build |
| 8 | Antivírus ou SmartScreen barram o produto | Assinar o executável de teste e abri-lo em dois PCs limpos | Contato com os fabricantes; Store |

### O primeiro experimento

Uma biblioteca só, feita neste Mac, que responde sim ou não a cada item. Ela roda **duas vezes: por um executável nosso e pelo `bootstrap.exe` do CEF**, que liga a pilha protegida. O programa diz se ela estava mesmo ligada. Se não estava, os itens 1, 2 e 5 não valem como sim.

1. **Falha retomada.** Código em ELF, sem zona vermelha, lê o endereço nulo, e o tratador o desvia. Um milhão de vezes, em oito threads.
2. **Pilha cheia.** A sonda do ART numa thread com a pilha no fim. O tratador precisa rodar na pilha que resta e a thread seguir. O programa mede quanto o aviso do Windows ocupa.
3. **Memória baixa.** Reservar abaixo de 4 GiB o que um heap de 512 MB pede, **1.000 vezes, ao longo de 10 reinicializações**: o Windows sorteia o lugar das bibliotecas do sistema ao ligar, e não a cada abertura [S].
4. **Memória zerada.** Devolver e pedir de novo trechos do heap, com outras threads alocando, e conferir cada byte. O custo de cada volta entra no relatório.
5. **Retorno desviado.** O salto do ART, a exceção C++ e o `longjmp`, um milhão de vezes, com o custo de cada um.
6. **A thread atual sem `fs`**, pela posição própria em `gs`, conferida em toda thread, inclusive nas criadas pelo Windows.
7. **As 31 bibliotecas do APK** carregadas, com o canário trocado; a `libsodium` calculando; e uma exceção C++ lançada numa biblioteca e capturada em outra.
8. **Ida e volta.** Uma janela que chama código do app, que chama o Windows de volta, por dez minutos, com as threads disputando os núcleos.

**Critério de parada:** os itens 1 a 6 decidem se o porte existe. Se um falhar, e o recuo da tabela também, o porte para. O isolamento é a prova seguinte, e decide se ele dá para vender.

### Que máquina responde o quê

| Pergunta | Qualquer PC com Windows 11 | Alugada por hora, só com binários | Pede um processador |
|---|---|---|---|
| Itens 1, 3, 4, 6, 7 e 8 | Sim | **Sim** | |
| Item 2 | Com o estado que o processador tiver | **Sim, e no pior caso:** a [`Dsv6`](https://learn.microsoft.com/en-us/azure/virtual-machines/sizes/general-purpose/dsv6-series) tem AVX-512 e AMX [F] | Num PC comum, o maior estado é o AVX-512, do Zen 4 em diante |
| Item 5, e o 1 e o 2 com a pilha protegida | Só se o processador tiver | Provável que não: em 2022 a Microsoft dizia que [não valia em máquina virtual](https://techcommunity.microsoft.com/blog/windowsosplatform/developer-guidance-for-hardware-enforced-stack-protection/2163340) [F] | **Intel de 12ª geração em diante, ou AMD Zen 3 em diante** |
| Isolamento, CEF e `localhost` | Sim | Sim | |
| Janela, teclado ABNT2, escala, quadros, memória e assinatura | Sim | Não | |

**A zona vermelha não justifica escolher o processador.** O shadPS4 relata [corrupção em Intel de 12ª geração](https://github.com/shadps4-emu/shadPS4/releases/tag/v.0.18.0) [F], mas ela só atinge código retomado depois de uma falha, e o nosso é compilado sem zona vermelha. **Quem justifica é a pilha protegida.** O i5-12450H, que a primeira versão pedia, a tem, e não tem AVX-512.

## 7. O que o Linux aproveita

**Do lado Android, quase tudo:** os mesmos binários ELF do ART e do framework, o mesmo loader, os shims e os testes em x86_64. No Linux o canário e as falhas já funcionam como o código espera. Falta a camada de hospedeiro: 160 erros em 19 arquivos, contra 463 em 30 [M]. São dela a janela, o cofre e a sandbox. **Separar o macOS da parte comum no `host` serve aos dois**, e pode ser feito e testado neste Mac, sem PC nenhum.

## 8. O que o dono do projeto precisa decidir ou providenciar

### Agora

| O quê | Opções e custo | Recomendo |
|---|---|---|
| **Abrir o Windows antes do fim da Primeira entrega** | O G7 o deixa fora | **Só o primeiro experimento**, que é barato e pode encerrar o assunto. O resto espera o portão P6. **Decidido em 2026-12-24:** o Windows e o Linux começam em paralelo, num PC ([onde continua](../roadmap/continuar-no-windows-e-linux.md)) |
| **Onde ele roda primeiro** | Alugada: `D4s v6` com Windows, a US$ 0,51 por hora no Brasil e US$ 0,39 nos EUA ([API de preços do Azure](https://learn.microsoft.com/en-us/rest/api/cost-management/retail-prices/azure-retail-prices), 2026-12-24). 20 horas são **cerca de US$ 10**. Recebe só o executável de teste e as bibliotecas do APK. Pede exceção ao G2 | **Alugar**, para um "não" barato. O "sim" só vale depois do PC |
| **O PC** | Windows 11, x86_64, 16 GB e pilha protegida. Com i5-12450H, [de US$ 400](https://www.ebay.com/itm/286255041100) [a 530](https://budgetbuzz.deals/product/B0G5232CXM/lp5c-mini-pc-intel-i5-12450h8c12t-440ghz-16gb-ram-512gb-ssd-b0g5232cxm/). Com Ryzen 5425U ou 6650H, [US$ 320 e US$ 420](https://www.pcworld.com/article/2999556/best-mini-pc-deals-top-picks-for-performance-gaming-and-more.html). Preços dos EUA, novembro e dezembro de 2026 | Comprar se a alugada não disser não, o mais barato que atenda. Um PC que já exista, com esse requisito, serve e dispensa a alugada |
| **O segundo computador local** | O G2 diz que o código vive só no MacBook | Liberar um PC que recebe só binários |

Máquina virtual neste Mac não serve: seria o Windows em ARM, que não prova o risco 1, e o G3 a proíbe.

### Depois do primeiro experimento

| O quê | Quando | Recomendo |
|---|---|---|
| O ADR do caminho ELF | Portão PW1 | Aceitar, se o ART iniciar neste Mac |
| O CEF num processo próprio no Windows | Portão PW1, com a W0.3 | Opção A |
| Licenças novas: a llvm-mingw e o que ela embute, o crate `windows-sys`, o pacote do CEF para Windows na exceção do G1 e, dentro dele, a `d3dcompiler_47.dll` | W0.6 | Decidir a última à parte |
| Versão mínima | Portão PW1 | Windows 11 |
| Licença do Windows, [US$ 199,99](https://www.microsoft.com/en-us/d/windows-11-pro/dg7gmgf0d8h4), se o PC não trouxer | Com o PC | Comprar o PC já com ela |
| Certificado OV, de US$ 150 a 300 por ano; ou a Store | W6 | OV |

## O que não verifiquei

- **Nada no Windows.** O que se diz dele vem de documentação, de relatos públicos ou é suposição.
- **Se o ART em ELF roda.** Ele foi compilado e ligado, e não iniciado. O `libart.so` medido junta tudo numa biblioteca só; no produto seriam várias.
- O framework gráfico em objetos, e o Skia, o ICU, a BoringSSL e o CEF nesses alvos. O AOSP e o Chromium já os compilam para x86_64.
- A troca do canário rodou só na `libsodium`; nas outras 30, só contei as leituras.
- O caminho PE foi medido com o MinGW, e não com o compilador da Microsoft. Parte dos erros é cabeçalho que falta, que se resolve com substitutos.
- Se um Runtime x86_64 roda sob o emulador do Windows em ARM.
- Se o socket criado fora do AppContainer passa pelo bloqueio, e como o CEF se comporta fora e dentro dele.
- O que o Windows faz com cada retorno desviado que tolera, e se uma máquina alugada tem a pilha protegida hoje.
- Os termos da licença da `d3dcompiler_47.dll`.
- As licenças do SDK do Windows e o que a Store aceita.
- O que os projetos citados afirmam de si.
- Preços no Brasil. O preço da licença do Windows e os do mini PC com i5 vieram do resumo de uma busca: não abri as páginas. Que os dois Ryzen citados têm a pilha protegida é de memória.
