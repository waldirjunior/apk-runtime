# Quem conta com memória zerada depois de um `madvise`

2026-12-23, no commit 5089e9f. No Linux, `madvise(MADV_DONTNEED)` em memória anônima a devolve ao sistema, e a leitura seguinte vê zeros. No macOS não há garantia nenhuma, e na prática o conteúdo fica. O ART contava com os zeros no espaço de objetos grandes, e quase toda matriz de 12 KB ou mais nascia com o conteúdo de outra já coletada ([patch 0086](../../patches/art/0086-objeto-grande-liberado-zerado-no-macos.patch)).

A busca foi por `madvise`, `MADV_*`, `posix_madvise`, `ZeroMemory` e `ZeroAndReleaseMemory` em toda a árvore do AOSP que o Runtime compila, sem os testes. A frente Shims conferiu os shims e as 31 bibliotecas do Orca Mobile.

## Contam com zeros

| Onde | O que garante no macOS | Teste |
|---|---|---|
| ART, objeto grande coletado (`FreeListSpace::Free`) | `art/0086` | `teste_vm_art.test_matriz_nova_vem_zerada`, de 13 KB a 2 MB |
| ART, páginas livres do RosAlloc (construtor e `ReleasePageRange`) | `art/0030` | O mesmo, com 100 e 3.000 bytes |
| ART, heap que encolhe e cresce de novo (`RosAlloc::Trim` e `MallocSpace::MoreCore`) | O `RosAlloc::FreePages` já zerou por escrita a página que ficou livre | O mesmo, com `VMRuntime.trimHeap` |
| ART, tabela de cartões, bitmaps, pilhas de objetos e arenas (`ZeroMemory`) | `art/0030` | `libartbase_no_macos`, em `teste_compilacao_art`: o trecho pedido e só ele |
| `android.system.Os.madvise`, chamado pelo app | `libcore/0087` | `teste_vm_art.test_memoria_mapeada_com_os_numeros_do_android` |
| `madvise` das bibliotecas do APK | O shim, que chama a mesma função da camada de hospedeiro | `descarte_zera_a_memoria_anonima`, no crate `shims` |

## Usam `madvise` e não contam com zeros

| Onde | Por quê |
|---|---|
| ART, tabelas de referências do JNI (`IndirectReferenceTable::Trim`, `LocalReferenceTable::Trim`) | Só devolvem o que está acima do topo, e a entrada é escrita antes de ser lida |
| ART, `DlMallocSpace` | A alocação zera por escrita |
| ART, `RosAllocSpace::Clear` | O RosAlloc novo zera ao nascer |
| ART, proteção da pilha (`Thread::InstallImplicitProtection`) | Devolve páginas abaixo do topo, que ninguém lê antes de escrever |
| ART, `MADV_WILLNEED` dos arquivos, ICU, libziparchive, `FileMap`, `MappedByteBuffer.load` | São dicas de leitura sobre arquivo mapeado |
| BoringSSL | Testa `MADV_WIPEONFORK`, que o macOS recusa, e usa o outro caminho |

hwui, Skia, minikin, androidfw e SQLite não usam `madvise`.

## Não rodam no Runtime

Contam com zeros e ficam como no AOSP: os coletores com cópia (`MarkCompact`, `RegionSpace`, `BumpPointerSpace`), a compactação do zygote e a imagem de app. O Runtime usa marcação e varredura, sem zygote. A compactação de emergência do ART, que copia o heap quando falta memória, também não roda: `Heap::SupportHomogeneousSpaceCompactAndCollectorTransitions` só a aceita com o coletor `CMS`. **Trocar de coletor exige rever esta lista.**

## O JIT, revisto em 2026-12-28

Leitura de `compiler/`, `runtime/jit` e das arenas que o compilador usa, antes de o JIT vir ligado por padrão. Nada precisou mudar.

| Onde | Conta com zeros? | O que garante no macOS |
|---|---|---|
| Arenas do compilador (`MemMapArena::Release`, que o `TrimMaps` chama depois de compilar) | Sim | `ZeroMemory`, com o `art/0030`. A arena reaproveitada sem passar por ali é zerada por escrita (`Arena::Reset`) |
| Perfil de cada método (`ProfilingInfo`) | Sim | O construtor zera por escrita |
| Código, mapas de pilha e tabela de raízes (`JitMemoryRegion`) | Não | São gravados inteiros antes de alguém os ler |
| Bitmap da coleta de código (`CodeCacheBitmap`) | Sim | `ZeroMemory`, com o `art/0030` |
| `madvise` sobre os arquivos DEX, depois de compilar um perfil (`JitDoneCompilingProfileTask`) | Não | Não roda: ele pergunta antes ao `/proc/self/pagemap`, que o macOS não tem |

## O que apareceu no caminho

`Os.mmap` e `Os.msync` também passavam ao macOS os números do Android. O mapa anônimo falhava com `EBADF`, e `MS_SYNC` virava `MS_KILLPAGES`, que descarta as páginas em vez de gravá-las. O patch `libcore/0087` traduz os três.

## O custo do patch 0086

`evidencias/degrau-6/custo-da-matriz-zerada.txt`, com os pacotes de antes e de depois alternados na mesma máquina, com outras frentes trabalhando:

| Medida | Antes | Depois |
|---|---|---|
| Alocar 4 GB em matrizes de 100 KB, com 184 coletas | 296 ms | 277 ms |
| Tempo dentro dessas coletas | 65 ms | 89 ms |
| Coletar 60 MB mortos | 1,3 ms | 1,6 ms |
| Memória do processo depois dessa coleta | 94 MB | 28 MB |
| Pausa do GC na abertura do Orca Mobile | 4,7 ms | 4,5 ms |
| Abertura do Orca Mobile até a tela inicial parada | 2,43 s | 2,56 s |

São medianas: 4 execuções nas quatro primeiras linhas e 7 nas duas últimas. A diferença na abertura fica dentro da variação entre execuções (2,36 a 2,93 s antes, 2,43 a 2,72 s depois).
