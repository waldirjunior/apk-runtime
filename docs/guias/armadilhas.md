# Armadilhas: sintoma, causa e solução

Esta página junta os defeitos que mais custaram a achar neste projeto. Ela serve a quem porta código do Android ou do Linux para o macOS, ou embute o Chromium num programa que já tem muitas threads. Procure pelo sintoma.

Estado: todos os defeitos abaixo aconteceram no projeto e, salvo onde a linha diz outra coisa, estão corrigidos em `main`.

Os que mais enganaram têm algo em comum: **nada caía**. O programa seguia com um valor errado, ou falhava longe da causa.

## Para começar: as cinco perguntas

Se você está portando algo do Linux para o macOS, estas perguntas teriam achado a maior parte da página:

1. Alguém conta com memória que volta zerada depois de um `madvise`?
2. Que relógio cada espera usa, e ele para quando a máquina dorme?
3. O temporizador aceita ser atrasado pelo sistema?
4. Alguma função recebe mais de oito argumentos, ou argumentos variáveis, vindos de código compilado para outra ABI?
5. Algum número (erro, sinalizador, sinal) atravessa a fronteira sem tradução?

## Memória

| Sintoma | Causa | Solução |
|---|---|---|
| Matriz Java nova vem com o conteúdo de outra. Um app recusava uma página baixada, cerca de 1 vez em 14 | No Linux, `madvise(MADV_DONTNEED)` zera a memória devolvida. No macOS, o conteúdo fica | Remapear o trecho ([`art/0086`](../../patches/art/0086-objeto-grande-liberado-zerado-no-macos.patch), [quem mais conta com zeros](../pesquisa/memoria-que-volta-zerada.md)) |
| A memória do processo acompanha o `-Xmx`, mesmo sem uso: 1,08 GB com `-Xmx1g` | O ART zerava com `memset` tudo o que ia devolver, e cada página virava memória de verdade | `mmap` com `MAP_FIXED` ([`art/0030`](../../patches/art/0030-zerar-e-devolver-memoria-no-macos.patch)) |
| A máquina virtual não termina de iniciar e não dá erro | O alocador procura, página por página, um lugar abaixo de 4 GiB. No macOS em Apple Silicon não há | Janela de 4 GiB no alto da memória ([`art/0017`](../../patches/art/0017-janela-de-referencias-do-heap.patch), [ADR 0009](../adr/0009-janela-de-referencias-do-heap-alinhada-a-4-gib.md)) |
| A primeira coleta de lixo com um objeto grande aborta com `Invalid object` | Um mapa de bits ainda cobria os endereços de 0 a 4 GiB | Cobrir a janela ([`art/0025`](../../patches/art/0025-bitmaps-de-objetos-grandes-na-janela.patch)) |
| `msync` com o valor do Android apaga em vez de gravar | O número de `MS_SYNC` do Android é outra opção no macOS, que descarta as páginas | Traduzir ([`libcore/0087`](../../patches/libcore/0087-mmap-msync-e-madvise-do-android-no-macos.patch)) |
| Queda em 5 de 70 aberturas, num `free` de uma thread qualquer | O Chromium troca o alocador do processo inteiro ao carregar e supõe que só há uma thread | Zona provisória posta antes da segunda thread ([`zona_de_alocacao.rs`](../../crates/host/src/zona_de_alocacao.rs)) |
| Um executável é morto ao iniciar, com código 137 | Foi ligado com `__PAGEZERO` menor que 4 GiB | Não há saída: usar endereços altos ([experimento](../../evidencias/degrau-0/inventario/experimentos-do-hospedeiro.txt)) |

## Tempo e quadros

| Sintoma | Causa | Solução |
|---|---|---|
| A tela nunca é desenhada e a thread principal fica parada | Dois relógios que deviam ser um: o de parede e o monotônico | O mesmo relógio nos dois lados ([patch do libutils](../../patches/system/core/0001-relogios-do-libutils-no-macos.patch)) |
| Depois de o Mac dormir, todas as esperas vencem de uma vez | O `CLOCK_MONOTONIC` do macOS conta o sono. O do Linux não | `CLOCK_UPTIME_RAW` ([`art/0032`](../../patches/art/0032-relogios-do-art-no-macos.patch), [`libcore/0040`](../../patches/libcore/0040-relogio-monotonico-no-macos.patch)) |
| Rolagem a 55 quadros por segundo com a CPU folgada | O macOS junta temporizadores comuns e os atrasa em até meio quadro | `NOTE_CRITICAL` no `kqueue` ([`quadros.rs`](../../crates/host/src/quadros.rs)) |
| Animação de um botão entre 30 e 44 quadros por segundo | Outra thread esperava numa `condition_variable`, que sofre o mesmo atraso | Esperar pelo temporizador preciso ([patch 0066](../../patches/frameworks/base/0066-espera-precisa-no-renderthread.patch)) |
| O app gasta CPU com a janela coberta | A animação andava por um segundo relógio, que ninguém desacelerava | Um ritmo só para o processo ([patch 0065](../../patches/frameworks/base/0065-ritmo-da-janela-no-renderthread.patch)) |
| A medida de CPU parada muda de 3,1% para 0,8% sem mudança no app | A porcentagem depende da frequência do núcleo | Contar instruções ([desempenho](desempenho.md#os-erros-de-medição-que-cometemos)) |

## Convenção de chamada e números

| Sintoma | Causa | Solução |
|---|---|---|
| Queda ao medir texto, num método nativo com 14 argumentos | Na pilha, o Android dá 8 bytes a cada argumento, e a Apple dá o tamanho dele | [`art/0031`](../../patches/art/0031-argumentos-de-pilha-na-abi-da-apple.patch) |
| Uma função como `printf` lê lixo | O Android passa argumentos variáveis em registradores, e a Apple, na pilha | Entrada em assembly por função ([`variadicas/arm64.rs`](../../crates/shims/src/variadicas/arm64.rs)) |
| Todo método `@CriticalNative` recebe os argumentos deslocados | Esse tipo de método não recebe `JNIEnv`, e um dos lados não sabia | [`art/0033`](../../patches/art/0033-native-bridge-no-macos.patch) para o app, [patch 0001](../../patches/frameworks/base/0001-critical-native-no-macos.patch) para o framework |
| Criar um arquivo falha com "não existe" | O `O_CREAT` do Linux chega ao `open` do macOS com outro sentido | Uma tabela de constantes na fronteira ([ADR 0008](../adr/0008-constantes-do-sistema-com-valores-do-android.md)) |
| Vermelho e azul trocados numa imagem | O Skia usa BGRA no macOS, e o Android usa RGBA | Fixar RGBA no build ([ADR 0015](../adr/0015-camada-da-janela-e-superficie-do-runtime.md)) |
| Uma biblioteca do app cai logo no início ao ler um registrador da CPU | O sistema anunciou um recurso (`HWCAP_CPUID`) que o macOS não deixa usar | Não anunciar ([ADR 0019](../adr/0019-shims-de-bionic-em-duas-camadas.md#consequences)) |

## Sinais e processos

| Sintoma | Causa | Solução |
|---|---|---|
| O app morre ao escrever numa conexão que o servidor fechou | O `SIGPIPE` do macOS vai ao processo, e bloqueá-lo numa thread não basta | [`art/0087`](../../patches/art/0087-escrita-em-conexao-fechada-no-macos.patch) |
| A máquina virtual não termina quando um script a lança com `&` | O script deixa um sinal ignorado, e o ART esperava por ele no fim | [`art/0055`](../../patches/art/0055-sinal-ignorado-no-fim-da-vm.patch) |
| Mudar a prioridade de uma thread atinge outro programa | No macOS, `setpriority` com o id de uma thread fala de um processo com aquele número | [`art/0023`](../../patches/art/0023-niceness-de-thread-no-macos.patch) |
| Uma biblioteca inicializa duas vezes | No Linux, o processo usa uma cópia só de um símbolo. No macOS, cada biblioteca usa a dela | Ligar dinâmico, sem cópia estática ([D0.7](../roadmap/degrau-0-art-macos.md#d07)) |
| Prazo vencido mata o script e deixa o programa vivo | O prazo matava só o processo pai | Grupo de processos próprio ([testar um runtime](testar-um-runtime.md)) |

## Framework do Android

| Sintoma | Causa | Solução |
|---|---|---|
| O processo aborta ao registrar métodos nativos | O C++ e o Java do framework são de versões diferentes | A mesma versão para os dois, com teste do par ([ADR 0011](../adr/0011-par-java-jni-do-frameworks-base-do-mesmo-fonte.md)) |
| O app nunca é avisado de uma mudança de tamanho ou de tema | O framework descarta uma configuração sem número de sequência | Dar o número ([Degrau 5](../roadmap/degrau-5-orca-tela-inicial.md#o-que-mais-se-viu-no-runtime)) |
| Todo fuso horário que não é GMT é desconhecido | O Android 16 lê a base de fusos numa pasta com número de versão | Pôr a base nessa pasta ([Degrau 5](../roadmap/degrau-5-orca-tela-inicial.md#o-que-mais-se-viu-no-runtime)) |
| `svg`, `wasm` e `apk` sem tipo de arquivo | No Android, o mapa completo é instalado no arranque do processo, um passo que o Runtime pulava | Repetir o passo ([`ProcessoDoApp.kt`](../../services/src/main/kotlin/apkruntime/servicos/ProcessoDoApp.kt)) |
| `Can't overwrite value of android.graphics.Typeface.DEFAULT` | As propriedades do sistema eram lidas antes de existir | Carregá-las antes da VM ([patch do libbase](../../patches/system/libbase/0002-propriedades-do-sistema-desde-o-inicio-no-macos.patch)) |
| O texto digitado some quando o app limpa o campo ao enviar | O framework troca a conexão do campo e descarta o que chega no meio | Mandar como teclas nesse intervalo ([Degrau 1](../roadmap/degrau-1-app-kotlin-em-janela.md#correções-da-revisão)) |

## Janela e entrada

| Sintoma | Causa | Solução |
|---|---|---|
| Depois de um Ctrl+C, a cópia seguinte é ignorada | O Ctrl subiu antes do C, e a tecla ficou presa | Soltar pela posição da tecla ([`eventos.rs`](../../crates/host/src/hospedeiro/eventos.rs)) |
| Um núcleo ocupado em 31% a 41% depois da primeira tecla num campo | O AppKit tenta oferecer senhas por um processo que o sandbox barra, e repete sem parar | Preferência que desliga a oferta ([`macos.rs`](../../crates/host/src/hospedeiro/macos.rs)) |
| Ideogramas chineses em branco | A fonte do macOS guarda os contornos num formato que o Android não lê | Conferir se a fonte desenha e usar outra ([`fontes.rs`](../../crates/host/src/fontes.rs)) |
| "Primeiro quadro" anunciado com a janela vazia | O aviso do React Native sai antes de o conteúdo ser montado | Marcar pelo conteúdo, conferido por imagem ([Degrau 3](../roadmap/degrau-3-react-native.md#o-que-é-o-primeiro-quadro)) |

## Páginas e Chromium

| Sintoma | Causa | Solução |
|---|---|---|
| Quadros pela metade | A textura do CEF só vale durante a chamada | Copiar a área que mudou ([ADR 0023](../adr/0023-camada-da-pagina-atras-da-janela-do-app.md)) |
| Todos os WebViews do app param | Limite de threads: a página velha só solta as dela quando a nova entra, e a nova precisa de uma | Sem limite ([ADR 0024](../adr/0024-provider-de-android-webkit-no-runtime.md)) |
| Rolagem em dobro numa tela Retina | O CEF conta em pontos, menos a posição da rolagem, que vem em pixels | Converter e testar nas duas escalas ([Degrau 4](../roadmap/degrau-4-webview.md#descobertas)) |
| O primeiro clique ou a primeira tecla se perde | O Chromium descarta a entrada até a primeira pintura do documento | Esperar a pintura no teste ([ADR 0024](../adr/0024-provider-de-android-webkit-no-runtime.md#consequences)) |
| O app parado acorda dezenas de vezes por segundo | O modo de bomba externa do CEF não avisa de todo trabalho adiado e pede consulta periódica | Rodar o laço do próprio CEF ([ADR 0022](../adr/0022-motor-das-paginas-no-processo-do-app.md#considered-options)) |

## Isolamento, rede e instalação

| Sintoma | Causa | Solução |
|---|---|---|
| O app apaga a senha guardada | O cofre respondeu "erro", o framework traduziu para "a chave não existe", e o app apagou o valor | Lançar outra exceção quando o cofre não abre ([ADR 0030](../adr/0030-cofre-de-chaves-com-chave-mestra-no-keychain.md)) |
| O Keychain do usuário não é achado, e os testes passam | A variável `HOME` já era a do Android quando o Keychain foi procurado | Ler antes de trocar o ambiente ([relatório](../../evidencias/degrau-6/relatorio-produto.md#o-que-deu-errado)) |
| Atualizar o app faz perder as credenciais | O nome e o ícone entravam na assinatura, e o Keychain reconhece o programa por ela | Assinar só o que nunca muda ([ADR 0027](../adr/0027-lancador-fino-por-app-com-o-processo-no-runtime.md)) |
| Sem rede, o app recebe `SecurityException` e encerra | O sandbox responde `EPERM`, que o Android lê como falta de permissão | Recusar na camada da libc, com o erro certo ([ADR 0042](../adr/0042-rede-do-app-pela-libc-de-fachada-e-pelo-estado-do-mac.md)) |
| Uma conexão fica viva depois de a rede cair | O macOS não encerra conexões de um endereço que sumiu, e o Android encerra | Fechá-las a cada mudança de rede ([ADR 0042](../adr/0042-rede-do-app-pela-libc-de-fachada-e-pelo-estado-do-mac.md)) |
| O app ainda escreve numa conexão que devia ter fechado | `shutdown` dos dois sentidos falha no macOS se o outro lado já fechou o dele | Fechar cada sentido por si ([`conexoes.rs`](../../crates/host/src/rede/conexoes.rs)) |
| A leitura num socket aceito falha com `EAGAIN` | No macOS, o socket aceito herda o modo sem espera | [`libcore/0009`](../../patches/libcore/0009-socket-aceito-sem-o-nonblock-no-macos.patch) |
| Um build novo derruba os apps instalados | Eles usavam o Runtime da pasta do build | Runtime instalado à parte, uma pasta por versão ([ADR 0047](../adr/0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md)) |

## Testes que passavam e estavam errados

| Sintoma | Causa | Solução |
|---|---|---|
| Teste verde com a janela em branco | Ele lia o último quadro entregue, e não o que a janela mostrava | Fotografar a janela ([correções](../roadmap/degrau-1-app-kotlin-em-janela.md#correções-da-revisão)) |
| O sandbox parece barrar tudo | A operação falhava também sem sandbox | Um caso permitido e um negado por regra, rodados também sem ele ([`teste_sandbox.py`](../../scripts/teste_sandbox.py)) |
| Os 90 testes passam, e o compilador tem defeito | Uma rodada só. Nas quatro seguintes, um falhou | Repetir até ter uma frequência ([registro](../../evidencias/desempenho/testes-do-art.txt)) |
| Os testes de chamada nativa passam, e um método de 14 argumentos cai | Nenhum teste tinha argumentos suficientes para chegar à pilha | Programa próprio para o caso ([`apps/dex-testes`](../../apps/dex-testes/programas.json)) |
| A falha some ao tirar e repor um patch | A cópia dos arquivos preserva a data, e nada era recompilado | Refazer o build junto com os fontes ([D0.3](../roadmap/degrau-0-art-macos.md#d03)) |

## Onde ler mais

Cada guia tem a sua própria tabela, com os defeitos daquele assunto: [índice](README.md).
