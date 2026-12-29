# Arquitetura

Descreve o desenho-alvo da Primeira entrega. O que ainda é hipótese está marcado como tal; cada Degrau do [roadmap](roadmap/README.md) confirma ou corrige um pedaço.

## Visão geral

```
Lançador (.app, um por APK)
   └─ inicia ─▶ processo do app (um por Instalação)
                 ├─ camada de hospedeiro ........ janela, entrada, credenciais, sandbox, memória executável
                 ├─ ART ......................... executa o DEX do framework e do app
                 ├─ framework.jar + libcore ..... código real do AOSP
                 ├─ serviços falsos ............. respondem no lugar do system_server, no mesmo processo
                 ├─ loader ELF + shims .......... carregam as .so do APK sobre a libc do hospedeiro
                 ├─ desenho ..................... hierarquia de Views → Skia em CPU → janela
                 └─ provider de WebView ......... android.webkit → CEF
                                                   └─ processos auxiliares do CEF (página e armazenamento)
```

Não existe kernel Linux, `system_server`, `zygote`, binder entre processos nem imagem de sistema. Fora do processo do app rodam só processos pequenos do Runtime: o que abre endereços no navegador e vigia o Runtime ([ADR 0031](adr/0031-endereco-da-web-aberto-fora-do-sandbox.md)), o que lê o idioma do Mac ([ADR 0041](adr/0041-fuso-idioma-e-hora-pelo-hospedeiro.md)) e, quando o app usa WebView, os dois auxiliares do CEF ([ADR 0022](adr/0022-motor-das-paginas-no-processo-do-app.md)).

## Peças

| Peça | Responsabilidade | Origem | Linguagem |
|---|---|---|---|
| ART | Executar DEX; JNI; coleta de lixo | AOSP `android16-qpr2-release` + patches a partir de `tiann/art-darwin` | C++ |
| Framework | API Android vista pelo app | `framework.jar` e libcore reais do Android 16, de pacote pré-compilado ([ADR 0006](adr/0006-origem-do-framework.md)), com uma alteração: a fila de mensagens sai sem o rastreamento ([registro](../patches/frameworks/rastreamento-fora-da-fila-de-mensagens.md)) | Java |
| Serviços falsos | Atender às chamadas que iriam para o `system_server` (atividades, pacotes, janelas, display, entrada, área de transferência, conectividade, cofre de chaves) | Código próprio; Ravenwood, layoutlib e Robolectric como referência de leitura | Java/Kotlin |
| Loader ELF | Mapear as `.so` arm64 do APK, resolver símbolos e relocações, registrar tabelas de exceção | Código próprio a partir de `aglose/apksim/native` | Rust |
| Shims | Implementar `libc`, `libm`, `libdl`, `liblog`, `libandroid` e `libjnigraphics` sobre o hospedeiro, com tradução de ABI | Idem | Rust |
| Fachada de sistema | Mostrar ao app o layout de arquivos do Android (`/system/lib64`, `/system/fonts`, `/data/data/<pacote>`), mapeado para a Instalação | Código próprio | Rust |
| Desenho | Renderizar a hierarquia de Views em um buffer e apresentá-lo | `libhwui` de host do AOSP (pipeline Skia em CPU) + cola própria | C++ e Rust |
| Provider de WebView | Implementar `android.webkit` delegando ao CEF | Código próprio + CEF | Java/Kotlin e Rust |
| Camada de hospedeiro | Tudo que depende do sistema operacional | Código próprio | Rust |
| Instalador | Criar, atualizar e remover Instalações; gerar o Lançador | Código próprio | Rust |
| Lançador | App nativo fino, com a identidade do app, que carrega o processo do app do Runtime com uma Instalação ([ADR 0027](adr/0027-lancador-fino-por-app-com-o-processo-no-runtime.md)) | Código próprio | C |
| Abrir no navegador | Processo pequeno do Runtime, fora do sandbox do app, que abre no navegador do Mac os endereços http e https que o app pede ([ADR 0031](adr/0031-endereco-da-web-aberto-fora-do-sandbox.md)) | Código próprio | Rust |

## Camada de hospedeiro

É a única parte que conhece o sistema operacional. O resto do Runtime fala com ela por uma interface, com três implementações previstas: macOS (Primeira entrega), Windows e Linux (depois), mais uma implementação sem janela usada só nos testes.

| Capacidade | macOS |
|---|---|
| Janela e superfície | AppKit, camada com buffer compartilhado |
| Sincronismo de quadros | Temporizador preciso, no período da tela |
| Entrada | Mouse e trackpad viram toque e rolagem; teclado vira tecla e texto |
| Área de transferência | Pasteboard |
| Cofre de credenciais | Keychain |
| Rede | Saída pela libc, com o monitor de rede do sistema dizendo se há por onde ([ADR 0042](adr/0042-rede-do-app-pela-libc-de-fachada-e-pelo-estado-do-mac.md)) |
| Autoridades certificadoras | A confiança do macOS, lida antes do sandbox ([ADR 0043](adr/0043-autoridades-certificadoras-do-macos.md)) |
| Sandbox | Perfil próprio, aplicado antes do código do app ([ADR 0029](adr/0029-sandbox-por-perfil-proprio-na-inicializacao.md)) |
| Memória executável | Regiões `MAP_JIT` com alternância de escrita e execução |
| Diretórios | Pasta da Instalação e pasta de dados do app |

Regra: nenhum módulo fora da camada de hospedeiro chama API do sistema operacional diretamente. É isso que mantém aberta a evolução para Windows e Linux.

## Tradução de ABI

As `.so` do APK foram compiladas para Android arm64. No macOS arm64 a arquitetura é a mesma, mas a ABI não. Os pontos conhecidos, todos tratados nos shims e na ponte JNI:

- **Funções variádicas:** no macOS os argumentos variáveis vão para a pilha; no Android vão primeiro para registradores. Afeta a família `printf`, `open`, `fcntl`, `ioctl`, `syscall` e as funções variádicas do `JNIEnv`.
- **Argumentos na pilha:** o macOS empacota pelo alinhamento natural; o Android usa posições de 8 bytes. Afeta funções com mais de oito argumentos.
- **Tamanho e layout de tipos:** `pthread_mutex_t`, `pthread_cond_t`, `struct stat`, `struct dirent`, `sigaction` e outros diferem. O shim nunca entrega memória dimensionada pelo bionic a uma função do hospedeiro.
- **Constantes:** valores de `errno`, flags de `open` e `mmap`, números de sinal.
- **Chamadas de sistema:** código que faz chamada direta ao kernel Linux não funciona. As bibliotecas do Orca Mobile só chegam ao kernel pela libc; a função `syscall` da libc é importada por 27 delas e os números usados ainda precisam ser levantados.
- **Tamanho de página:** o macOS arm64 usa páginas de 16 KB. As bibliotecas do Orca Mobile são alinhadas a 16 KB.

## Instalação

Uma pasta por app, criada pelo Instalador a partir de um APK que o usuário fornece:

```
<raiz das Instalações>/<pacote>/
   base.apk          APK em uso
   anterior.apk      APK da versão anterior, para voltar atrás
   lib/arm64/        bibliotecas nativas extraídas
   dados/            o que o app enxerga como /data/data/<pacote>
   dados-de-aparelho/  o que o app enxerga como /data/user_de/0/<pacote>
   cofre/            nome, regras e sal das chaves do app, sem segredo (ADR 0030)
   chave-mestra-criada  arquivo vazio: o Lançador já pôs no Keychain a chave do cofre
   instalacao.json   pacote, uid, rótulo, versão, data, impressão digital da assinatura e onde está o Lançador
   certificados/     as autoridades certificadoras do macOS que o app reconhece, refeitas quando mudam (ADR 0043)
   origem.json       de que endereço do GitHub sai a versão nova, se o app foi ligado a um
   em-uso            arquivo vazio que o processo do app mantém travado enquanto roda
   fechando          arquivo vazio que ele trava também, quando começa a fechar (ADR 0046)
   temporaria/       pastas temporárias da execução aberta pelo Lançador, esvaziadas a cada abertura
   troca/            só durante uma atualização: o que ela muda, já valendo (ADR 0028)
```

O Runtime é instalado uma vez e contém ART, framework, shims, CEF e a fachada de sistema, compartilhados só para leitura entre as Instalações. Cada versão tem a sua pasta (ADR 0047):

```
<raiz dos Runtimes>/
   <versão>/         um Runtime inteiro, que não muda depois de instalado
   atual             link para a versão em vigor, o caminho que os Lançadores abrem
   anterior          o nome da versão que estava em vigor antes, para voltar atrás
   troca             só durante uma troca: a versão que sai e a que entra
```

Atualização manual troca `base.apk` e `lib/`, e não toca em `dados/`.

## Layout do repositório

Proposta, a confirmar na [preparação](roadmap/preparacao.md). O repositório oficial é o do GitHub:

```
apk-runtime/
   crates/         Rust: host, loader, shims, nativo, fachada, instalador, lançador, cli
   services/       Java/Kotlin: serviços falsos, provider de WebView
   glue/           C++: cola com ART e libhwui
   compilacao/     build do ART e das dependências do AOSP para o hospedeiro (ADR 0007)
   patches/        patches sobre o AOSP, um assunto por arquivo, com o motivo
   third_party/    código importado, com origem, commit e licença
   apps/           apps de teste da Escada, compilados a partir do fonte
   tests/          teste de integração de cada Degrau
   evidencias/     saída da verificação local por Degrau
   docs/           esta documentação
   fontes/         baixados; fora do versionamento
   saida/          resultado de build; fora do versionamento
```

Duas pastas ficam fora do versionamento: `fontes/` (projetos do AOSP necessários ao ART, o framework pré-compilado, o CEF e os APKs baixados) e `saida/` (resultado de build). `evidencias/` é versionada e só guarda o que não tem dado pessoal. Nenhuma árvore completa do AOSP é baixada: só os projetos que o ART precisa, por tag do Android 16.

## Hipóteses do plano, e o que aconteceu

| Hipótese | Degrau | Resultado |
|---|---|---|
| O ART do Android 16 compila e roda no macOS arm64 | 0 | Provada |
| O ART e as dependências dele compilam fora do build da plataforma, neste MacBook | 0 | Provada |
| O `framework.jar` real sobe sobre o ART de host com serviços falsos próprios | B | Provada |
| O `libhwui` de host do AOSP desenha para uma janela viva, e não só para uma imagem | 1 | Provada |
| Loader e shims carregam as bibliotecas do React Native | 2 e 3 | Provada |
| React Native New Architecture funciona sobre isso | 3 | Provada com o template 0.88 e com o Orca Mobile |
| `android.webkit` pode ser atendido pelo CEF | 4 | Provada para o que o `react-native-webview` e o Orca Mobile pedem |
| App Sandbox convive com o loader ELF | 2 | Provada, e a escolha foi o perfil próprio (ADR 0029) |
