---
status: accepted
---

# Constantes do sistema com os valores do Android no Java e tradução na fronteira com o hospedeiro

Os números de `android.system.OsConstants` (errno, `O_*`, `AF_*`, `SOL_*`/`SO_*`, `F_*`, `MAP_*`, sinais e os demais) continuam, no Java do Runtime, com os valores que o Android usa, os do Linux e do bionic. A conversão entre esses valores e os do sistema hospedeiro é feita no código nativo, na fronteira com o hospedeiro, por uma tabela só: errno sai do hospedeiro e vira o do Android; constante que o Java passa ao nativo vira a do hospedeiro. Proposto em 2026-12-18, na meta D0.5 do [Degrau 0](../roadmap/degrau-0-art-macos.md), e consolidado em 2026-12-19 com o que a implementação das metas D0.6 e D0.7 acrescentou, sem mudar a escolha. Aceito pelo dono do projeto em 2026-12-19, no fechamento do Degrau 0.

## O que o código mostra

Conferido no libcore do Android 16 (`android-16.0.0_r4`):

- `OsConstants` tem 568 campos `int`. 446 recebem no bloco `static` os valores do Linux, escritos no próprio Java; os demais, em que bionic e glibc divergem, vêm do nativo (`OsConstantsHolder`). O comentário do bloco diz que o macOS (`AF_INET6 = 30`) ficou de fora de propósito.
- Os campos são `public static final int X;` sem valor na declaração: não são constantes de compilação, e a API pública (`libcore/api/current.txt`) os publica sem valor. Código de app compilado contra o SDK lê o campo em tempo de execução, não embute o número. Embute quem escreve o número à mão e o código nativo do app, que usa os valores do bionic.
- O errno chega ao Java como número em `ErrnoException.errno`, documentado para comparação com as constantes `E*` de `OsConstants`, e em `sun.nio.fs.UnixException`, comparado com `sun.nio.fs.UnixConstants`, que no Android é cópia de `OsConstants`.
- Os pontos de passagem se concentram em dois arquivos nativos: `libcore/luni/src/main/native/libcore_io_Linux.cpp` (133 métodos nativos de `libcore.io.Linux`, por onde passam `android.system.Os`, o `IoBridge` e os sockets; 106 pontos de erro) e `libcore/ojluni/src/main/native/UnixNativeDispatcher.c` (o `java.nio.file` do ojluni; 48 pontos de erro). O resto do ojluni converte errno em exceção com texto no próprio C, com os valores do hospedeiro. A implementação achou mais pontos, listados em "Como funciona".

## Como funciona

Implementado nas metas D0.6 (commit `9e03399`) e D0.7 (commit `674daa7`):

- **Onde mora.** No crate `host` (`crates/host`), em Rust, compilado como `libhost.dylib` e exportado em C por `crates/host/include/host/constantes.h`; `libjavacore` e `libopenjdk` ligam com ela. A [arquitetura](../arquitetura.md) põe a tradução de constantes na camada de hospedeiro, o G7 barra API do sistema fora do crate `host`, e o G6 só admite `unsafe`, que a interface em C exige, em `host`, `loader` e `shims`. As nativas do libcore seguem sendo código do AOSP com patch que chama a tabela (`patches/libcore/0006` a `0008` e `0010`).
- **A tabela.** Uma lista por categoria em `crates/host/src/constantes/macos.rs`. A coluna do Android vem de `OsConstants` do Android 16 e, no que o Java não fixa, dos cabeçalhos do bionic do NDK para arm64; a do macOS vem do crate `libc` (0.2.191, MIT ou Apache-2.0), e cinco valores que ele não traz (`EAI_ADDRFAMILY`, `EAI_PROTOCOL`, `IPV6_RECVHOPOPTS`, `IPV6_RECVRTHDR`, `IPV6_RECVDSTOPTS`), dos cabeçalhos do SDK do macOS. A coluna do Android é conferida na verificação local por `scripts/teste_tabela_de_constantes.py`: das 363 constantes, 227 contra o bloco `static` de `OsConstants.java`, 134 contra os cabeçalhos do bionic do NDK para arm64 e as 2 que só o macOS tem (`ENOATTR`, `EQFULL`) contra o errno do Linux de mesmo sentido.
- **Categorias traduzidas**, cada uma inteira: errno; sinalizadores de `open`, `pipe2` e `fcntl(F_SETFL/F_GETFL)`; sinalizadores `AT_*`; comandos de `fcntl`; família de endereço; tipo de socket com `SOCK_NONBLOCK` e `SOCK_CLOEXEC`; nível e opção de `getsockopt` e `setsockopt`; `MSG_*`; eventos de `poll`; sinais; `EAI_*`, `AI_*` e `NI_*`; nomes de `sysconf` (`_SC_*`, 90 nomes, traduzidos na entrada de `Os.sysconf`).
- **Textos.** `strerror`, `strsignal` e `gai_strerror` dão o texto do hospedeiro para o número do Android, e o formato do bionic ("Unknown error 64") quando o hospedeiro não tem o número. `OsConstants.errnoName` não precisou de nada: procura o nome entre os campos, que têm os valores do Android.
- **Pontos de passagem além dos dois arquivos:** `UnixCopyFile.c` (também lança `UnixException`); a família guardada em `java.net.InetAddress`, que o Java preenche com `OsConstants.AF_INET6` e o nativo lê e escreve (`NetworkUtilities.cpp` no luni, `net_util.c` no ojluni); o valor de `SO_ERROR` (errno) e de `SO_TYPE`; as dicas de `getaddrinfo`; e o `OsConstantsHolder`, cujas constantes das categorias traduzidas passam a ter o valor do Android, lido da tabela pelo nome.
- **Sem equivalente.** Errno do macOS sem par no Linux volta como `EIO`, salvo `ENOATTR`, que volta como `ENODATA`, e `EQFULL`, como `ENOBUFS`; bit de `poll` sem equivalente é descartado, como o kernel faz; `SOCK_NONBLOCK`, `SOCK_CLOEXEC` e `O_DIRECT` falham com `EINVAL`.
- **Duas opções de socket que o macOS não tem e o libcore usa em todo socket:** `SO_DOMAIN`, consultada a cada `accept`, é respondida pela família do endereço do próprio socket; `IP_MULTICAST_ALL` desligada, pedida em todo socket de datagrama, é o comportamento fixo do macOS (ligar falha com `ENOPROTOOPT`).
- **Testes.** 16 testes na etapa Rust da verificação local: ida e volta de cada constante e da máscara inteira por categoria, o erro de cada valor sem equivalente, máscaras sem bit desconhecido, o enum do cabeçalho em C igual ao do Rust, e as constantes que passam sem tradução porque o macOS usa os mesmos valores (`S_IF*`, permissões, `R_OK` e afins, `SEEK_*`, `SHUT_*`, `FD_CLOEXEC`, `IPPROTO_*`, o modo de acesso de `open`).

## Considered Options

- **Valores do hospedeiro no Java** (`OsConstants` preenchido pelo nativo no macOS): rejeitado. A tradução de errno desaparece, mas o processo passa a ter dois mundos de números: as bibliotecas ELF dos apps, que entram no Degrau 2 pelos shims de bionic ([ADR 0004](0004-shims-de-host-em-vez-de-bionic-real.md)), usam os valores do bionic, e número que passa entre o nativo do app e o Java (errno devolvido por JNI, flag montada em C) chegaria ao Java no valor errado. Também exige mudar o bloco `static` de `OsConstants` para todo sistema.
- **Tradução em cada função nativa**, onde cada chamada é feita: rejeitado. Espalha a mesma tabela por mais de 150 funções em dois projetos, sem um lugar para testar.

## Consequences

- A tabela de tradução é código do projeto, com teste unitário de ida e volta por categoria, e serve aos três hospedeiros: no Windows ela será necessária de qualquer forma; no Linux, errno e sinalizadores do kernel são a identidade, e o que bionic e glibc definem diferente (`EAI_*`, `AI_*`, `NI_*`) segue passando por ela (pelos cabeçalhos da glibc, não conferido nesta máquina).
- A coluna do Android é a da ABI arm64. Na ABI x86_64 do Android, `O_DIRECT`, `O_DIRECTORY` e `O_NOFOLLOW` têm outros valores (conferido nos cabeçalhos do NDK r30), então um hospedeiro que rode a ABI x86_64 dos apps precisa da coluna dessa ABI.
- As nativas do libcore chamam a tabela na entrada (constantes do Java) e na saída (errno), por patch em `patches/libcore/`; o do ojluni fica sob a exceção do ojluni.
- Valor sem equivalente no hospedeiro (por exemplo `AF_NETLINK` no macOS) vira erro do hospedeiro, `EAFNOSUPPORT` ou `EINVAL`, como faria um kernel sem o recurso.
- Estruturas devolvidas ao Java (`StructStat`, `StructPollfd`, endereços de socket) entram na mesma regra quando carregam números de constante (`st_mode`, `revents`, família de endereço).
- Ficam sem tradução, por nem o conjunto DEX nem os testes do ART da D0.7 as atravessarem, e entram quando um Degrau ou os shims do Degrau 2 precisarem: `mmap`/`mprotect`/`madvise`/`msync` por `android.system.Os`, sinalizadores de `setxattr`, pedidos de `ioctl`, `RLIMIT_*`, opções e estado de `waitpid`, níveis e tipos de mensagem de controle em `sendmsg`/`recvmsg`, `IFF_*` de `getifaddrs` e `ST_*` de `statvfs`.
- Toda constante que o `OsConstantsHolder` preenche tem o valor do Android, salvo `SIGRTMIN`, que o bionic calcula em tempo de execução e o macOS não tem: vale -1, que `kill` recusa com `EINVAL`. `_SC_2_C_VERSION` e `_SC_AVPHYS_PAGES`, que o macOS não tem, falham em `sysconf` com `EINVAL`.
- Num hospedeiro em que dois nomes do Android são o mesmo valor (`_SC_PAGESIZE` e `_SC_PAGE_SIZE` no macOS), a volta pode dar qualquer um dos dois.
