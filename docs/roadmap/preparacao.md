# Preparação

**Estado:** Concluído em 2026-12-18, com a conferência manual do dono do projeto pendente · **Prazo:** 1 a 2 semanas · **Critério de parada:** 4 semanas

## Objetivo

O MacBook pronto para o Degrau 0: repositório git local, ferramentas instaladas dentro do orçamento de disco, verificação local funcionando, e a origem do framework Android decidida.

## Depende de

Nada. Tudo acontece neste MacBook, sem serviço externo.

## Ponto de partida

Lido em 2026-12-18:

| Item | Estado |
|---|---|
| Máquina | MacBook M4, 10 núcleos, 16 GB de RAM, 110 GB livres |
| Compilador C e C++ | Apple clang 21, pelas Command Line Tools. Xcode completo não está instalado |
| Rust | rustc e cargo 1.92 |
| Java | OpenJDK 17 |
| Node | 26 |
| Android SDK | `~/Library/Android/sdk` com build-tools, platforms e platform-tools. Sem NDK |
| Ausentes | CMake, Ninja, Gradle, NDK |
| Android CLI com o apksim | Instalado (cerca de 1,1 GB). Serve de comparação e de referência de comportamento |

## O que a pesquisa de origem do framework mostrou

Relatório em [`pesquisa/origem-do-framework-e-build-do-art-no-macos.md`](../pesquisa/origem-do-framework-e-build-do-art-no-macos.md). Resumo do que pesa nas metas P.5, P.6 e P.8:

| Origem | O que traz | Uso |
|---|---|---|
| `android-all` do Robolectric para o Android 16, no Maven Central (cerca de 194 MiB) | Classes do framework real, compiladas do fonte do AOSP, em `.class`; o POM declara Apache-2.0 | Candidata principal para o framework: precisa de conversão para DEX. Conteúdo interno ainda não conferido |
| Imagem de sistema do SDK, variante AOSP, API 36 arm64 (cerca de 773 MiB) | `framework.jar` em DEX; os módulos ficam em pacotes APEX | A licença do SDK limita o uso a desenvolver apps e proíbe redistribuir. Serve no máximo de referência local |
| Prebuilts do AOSP (`prebuilts/sdk/36`, módulo do ART) | Só stubs, e binários só para Linux | Não servem |
| layoutlib | Framework com os métodos nativos trocados por substitutos | Não serve para executar app |

- Não existe pacote público com `core-oj` e `core-libart` em DEX fora da imagem do SDK. O caminho sem restrição de licença é compilar o libcore do fonte com `javac` e converter para DEX, o que não depende do sistema de build do AOSP. Isso ainda é inferência, não foi testado.
- Para o produto, a regra que sai da pesquisa é: nada extraído do SDK é redistribuído; só o que for compilado do fonte do AOSP.
- Os fontes do ART podem ser clonados projeto a projeto no ramo `android16-qpr2-release`.

## Metas

| Meta | Resultado | Verificação |
|---|---|---|
| P.1 | Repositório git local na pasta do projeto, sem remoto, com o layout de [`arquitetura.md`](../arquitetura.md) e as pastas de fontes baixados, ferramentas e saída de build fora do versionamento | `git remote` não lista nada; `git status` limpo depois de um build de teste |
| P.2 | Ferramentas que faltam instaladas: CMake, Ninja, NDK, Gradle. Lista com versão, local e tamanho registrada neste arquivo | Cada uma responde com a versão esperada; a tabela está preenchida |
| P.3 | Verificação local: um comando único roda formatação, lint, testes unitários, as verificações de [`guardrails.md`](../guardrails.md) e os testes de integração dos Degraus concluídos | Uma mudança de teste que viola cada regra automática é barrada; a lista do que barra cada regra fica neste arquivo |
| P.4 | Gancho de commit do git roda a parte rápida da verificação local | Um commit com erro de lint, segredo ou arquivo de licença proibida é recusado |
| P.5 | Origem do `framework.jar` e do boot classpath do Android 16 decidida, depois de abrir o `android-all` e conferir o que ele contém e se converte para DEX | ADR com a escolha, a licença de cada peça e o que isso permite redistribuir; os arquivos estão em `fontes/` com SHA-256 registrado |
| P.6 | Fontes do ART e das dependências dele baixados na versão do Android 16, só os projetos necessários, fixados por tag | Lista de projetos, tag e tamanho neste arquivo; um script reproduz a pasta do zero |
| P.7 | Limites de uso da máquina aplicados aos builds e aos testes | Um build de teste respeita o limite de núcleos; o relatório de disco da verificação local mostra o total do projeto abaixo do teto |
| P.8 | Decisão sobre licenças de dados e do libcore | Registrada em [`guardrails.md`](../guardrails.md), seção G1 |

P.1 vem primeiro. P.2, P.3 e P.4 andam juntas. P.5 e P.6 dependem da pesquisa de origem do framework.

## Estado das metas

| Meta | Estado | Evidência |
|---|---|---|
| P.1 | Concluída | `git remote -v` vazio; build de teste em `saida/` deixa `git status` limpo (ver "Descobertas", P.1) |
| P.2 | Concluída | Tabela "Ferramentas instaladas"; cada ferramenta respondeu com a versão da tabela |
| P.3 | Concluída | `evidencias/verificacao-local.log` (verde); `evidencias/preparacao/violacoes/resumo.txt`: 28 casos (22 da verificação local, 2 dos scripts de download, 4 de commit), todos barrados |
| P.4 | Concluída | `evidencias/preparacao/violacoes/p4-*.log`: commits com erro de formatação, segredo e arquivo de licença proibida recusados |
| P.5 | Concluída | [ADR 0006](../adr/0006-origem-do-framework.md) aceito pelo dono do projeto em 2026-12-18; `evidencias/preparacao/android-all/` (conteúdo e conversão com `d8`); SHA-256 em `fontes.json` |
| P.6 | Concluída | Tabela "Projetos baixados"; `fontes/aosp/` apagada e refeita pelo script com os mesmos 26 commits; casos `g2-aosp-commit`, `g1-aosp-sem-registro` e `g2-aosp-download` barrados |
| P.7 | Concluída, com ressalva sobre picos da JVM | `evidencias/preparacao/limite-de-nucleos.txt`; relatório de disco e processos residuais em `evidencias/verificacao-local.log`; casos `g3-*` barrados |
| P.8 | Concluída | Decisões do dono do projeto em 2026-12-18, registradas em [`guardrails.md`](../guardrails.md), seção G1, e no [ADR 0002](../adr/0002-zero-gpl-no-runtime.md) |

Verificação local completa em árvore limpa no commit `e047747`: verde, em [`evidencias/preparacao/verificacao-arvore-limpa.log`](../../evidencias/preparacao/verificacao-arvore-limpa.log). O portão P1 foi decidido pelo dono do projeto em 2026-12-18: o framework vem do pacote do Robolectric, a biblioteca Java do Android entra como exceção à regra de zero GPL, a licença Unicode-3.0 é aceita, só a Roboto vai embutida, e o limite de 6 núcleos vale para a média. A verificação local passou a aplicar duas dessas decisões (Unicode-3.0 aceita; patches do `ojluni` em `patches/libcore/`) na meta D0.0 do [Degrau 0](degrau-0-art-macos.md).

## Fora do escopo

- Qualquer código do Runtime.
- Compilar o ART (Degrau 0).
- Assinatura com Developer ID e notarização (Degrau 6).
- Qualquer serviço externo: hospedagem de código, integração contínua, máquina remota.

## Testes unitários

Um teste de exemplo por linguagem, só para provar que a verificação local executa testes de Rust, Kotlin e C++. São removidos quando o primeiro teste real da linguagem entrar.

## Validação

- **Automática:** a verificação local termina verde em uma árvore limpa, e vermelha para cada violação de teste de P.3.
- **Manual:**
  1. Rodar a verificação local. Esperado: verde, com o relatório de disco e a lista de ferramentas.
  2. Abrir o Monitor de Atividade durante um build de teste. Esperado: a máquina continua utilizável; o build não ocupa todos os núcleos.
  3. Conferir `git remote -v`. Esperado: vazio.
  4. Apagar as pastas de saída e de fontes baixados e rodar o script de P.6. Esperado: a pasta volta ao mesmo estado.

## Guardrails do Degrau

- Nada sai desta máquina: sem remoto no git, sem envio de código a serviço externo.
- Tudo que é baixado fica em pastas do projeto fora do versionamento, apagáveis de uma vez. As ferramentas instaladas fora da pasta do projeto são só as listadas em P.2.
- Nenhuma instalação pede privilégio de administrador sem o dono do projeto autorizar aquela instalação.
- Teto de disco do projeto, somando fontes, ferramentas próprias e saída de build: 40 GB.
- Nenhuma árvore completa do AOSP é baixada. Só os projetos listados em P.6.

## Definição de concluído

Além da lista comum em [`qualidade.md`](../qualidade.md):

- [x] P.1 a P.8 concluídas.
- [x] Tabela de ferramentas e tabela de projetos baixados preenchidas neste arquivo.
- [x] Portão P1 decidido: origem do framework e licenças.

## Riscos e saída

| Risco | Saída |
|---|---|
| Nenhuma origem pré-compilada do framework pode ser redistribuída em produto | Desenvolver com a origem disponível e registrar que a distribuição exigirá um build do AOSP feito uma vez em máquina Linux. Não bloqueia a Primeira entrega neste MacBook |
| As Command Line Tools não bastam para compilar o que o projeto precisa | Instalar o Xcode completo (cerca de 15 GB), com ok do dono do projeto |
| Os fontes necessários ao ART passam do teto de disco | Clone raso por tag; se ainda assim passar, rever o teto com o dono do projeto |

## Descobertas

### P.1

- O layout de [`arquitetura.md`](../arquitetura.md) foi adotado sem mudança: `crates/`, `services/`, `glue/`, `patches/`, `third_party/`, `apps/`, `tests/`, `evidencias/` e `docs/` versionadas; `fontes/` e `saida/` fora do versionamento pelo `.gitignore`. Cada pasta versionada tem um `README.md` curto com a regra que vale para ela. `THIRD_PARTY.md` na raiz recebe as entradas de `third_party/`.
- Build de teste: um programa C compilado com o clang das Command Line Tools em `saida/teste-p1/`. Depois dele, `git status` só mostra `saida/` como ignorada. Refeito em P.3 com `scripts/compilar`, que compila Rust, Kotlin e C++: mesmo resultado.
- Em P.3 o `.gitignore` passou a ancorar `/fontes/` e `/saida/` na raiz (ver P.3).

### P.3

Comando: `./verificar` na raiz. Roda, nesta ordem, e para na primeira falha: lista de ferramentas com versão; formatação e lint (rustfmt e Clippy com `-D warnings`, ktlint, clang-format, ShellCheck e shfmt, Ruff); testes unitários (`scripts/testar`: Rust, Kotlin com TestNG, C++ com CTest e os testes de `scripts/guardrails.py`); guardrails automáticos (`scripts/guardrails.py` e Gitleaks); testes de integração dos Degraus com estado Concluído (`tests/<degrau>/integracao.sh`); relatório de disco; processos residuais. A saída vai para `evidencias/verificacao-local.log`, com o caminho do projeto trocado por `<raiz>` e a pasta pessoal por `~`; o cabeçalho registra o commit e se a árvore estava limpa. `./verificar --rapida` roda só formatação, lint, guardrails, disco e processos; `--indice` confere o conteúdo do índice do git em vez da árvore de trabalho; `--saida` escolhe o arquivo de saída.

O que barra cada regra marcada como **Automática** em [`guardrails.md`](../guardrails.md), e o caso de violação que prova (`tests/preparacao/violacoes.sh`, saídas em `evidencias/preparacao/violacoes/`):

| Regra | O que barra | Caso de violação |
|---|---|---|
| G1 licenças das dependências | `guardrails.py`: lê a licença SPDX de cada crate de terceiros pelo `cargo metadata` e a de cada módulo Maven dos classpaths de compilação, execução e teste pelo POM no cache do Gradle, a partir de `services/gradle.lockfile`; avalia `OR`, `AND` e `WITH` contra a lista de G1, que inclui `Unicode-3.0` desde D0.0. Várias licenças num POM contam como alternativas, como manda a convenção do Maven. Licença não reconhecida barra | `g1-licenca-rust` (crate GPL-3.0), `g1-licenca-gradle` (JUnit 4, EPL-1.0); passa: `d0-unicode-rust` (crate `(MIT OR Apache-2.0) AND Unicode-3.0`) |
| G1 `third_party/` com entrada em `THIRD_PARTY.md` | `guardrails.py`: cada subpasta precisa de linha com tipo, origem, commit e licença; tipo `código` exige licença da lista; linha sem pasta também barra | `g1-third-party` |
| G1 dados embarcados com licença registrada | `guardrails.py`: fonte, certificado, dado do ICU ou de fuso horário (por extensão e nome) fora de `third_party/` barra; dentro, vale a entrada em `THIRD_PARTY.md` | `g1-dados` |
| G1 binário em `fontes/` com registro | `guardrails.py`: todo arquivo em `fontes/` fora de `fontes/aosp/` e dos repositórios git registrados precisa de entrada em `fontes.json` com origem, SHA-256, licença e redistribuição, e o SHA-256 é recalculado; todo projeto em `fontes/aosp/` precisa estar registrado e no commit registrado; desde D0.2, cada repositório da seção `repositorios` (caminho, origem, commit, licença e uso) precisa estar no commit registrado | `g1-fontes-sem-registro`, `g1-fontes-sha`, `g2-repositorio-commit` |
| G1 sem código GPL (arquivo de licença) | `guardrails.py`: texto da GPL, LGPL ou AGPL, `SPDX-License-Identifier` GPL ou `MODULE_LICENSE_*GPL` em qualquer arquivo fora de `docs/`. Exceção do portão P1, desde D0.0: um `.patch` em `patches/libcore/` passa se todo texto de GPL estiver no diff de arquivo sob `ojluni/` (caminhos `a/ojluni/` e `b/ojluni/`, ou `/dev/null` em arquivo novo ou apagado) e for o cabeçalho do OpenJDK: só menções à GPL versão 2, sem SPDX nem `MODULE_LICENSE`, com a designação da Classpath Exception no próprio diff ou, se o contexto mostra só parte do cabeçalho, no arquivo original em `fontes/aosp/libcore/`. Texto de GPL no cabeçalho do patch, diff que remove a designação e qualquer outro arquivo continuam barrados | `g1-arquivo-de-licenca`, `d0-ojluni-fora-de-patch`, `d0-patch-libcore-fora-do-ojluni`, `d0-patch-ojluni-em-outro-projeto`, `d0-patch-ojluni-sem-classpath`; passa: `d0-patch-ojluni` |
| G2 só o remoto do projeto | `guardrails.py`: no clone de quem mantém o projeto, todo remoto precisa ter o endereço do repositório oficial | `g2-remoto` |
| G2 download conferido | `scripts/baixar-binarios` confere o SHA-256 de cada binário de `fontes.json` e apaga o que diverge; `scripts/baixar-aosp` confere o commit de cada projeto e apaga o que não chega a ele; desde D0.2, `scripts/baixar-repositorios` faz o mesmo para os repositórios git fora do AOSP (o `art-darwin`); a regra de `fontes/` reconfere a cada verificação | `g2-download-sha`, `g2-aosp-download`, `g2-aosp-commit`, `g1-aosp-sem-registro`, `g2-repositorio-download`, `g2-repositorio-commit` |
| G3 6 núcleos e prioridade baixa | `scripts/lib/ambiente.sh` define `limitado` (`nice -n 10` e `taskpolicy -c utility`) e as variáveis de paralelismo; `guardrails.py` barra chamada de `cargo`, `gradle`, `cmake`, `ctest`, `ninja`, `make`, `d8`, `javac`, `java`, `kotlinc`, `clang` ou `xcodebuild` em script de shell que não passe por `limitado` | `g3-sem-limitado` |
| G3 nenhum processo residual | Toda execução exporta uma marca única no ambiente; ao fim, `guardrails.py processos` acusa o processo vivo que tem a marca (inclusive o que se soltou do pai, como o daemon do Gradle) ou que está no grupo de processos do verificador e começou depois dele, e dá até 10 s para encerrarem | `g3-daemon-gradle`, `g3-processo-solto` |
| G3 projeto abaixo de 40 GB | `guardrails.py disco`: `du` de cada item da raiz, com total e teto | `g3-disco` (41 clones APFS de um arquivo de 1 GB: o `du` conta cada clone inteiro, sem ocupar 41 GB) |
| G4 nenhum APK versionado | `guardrails.py`: extensão `.apk`, `.aab`, `.apks` ou `.xapk`, ou zip com `AndroidManifest.xml` e DEX, com qualquer nome | `g4-apk` (APK disfarçado de `.zip`) |
| G4 apps compilados do fonte | `guardrails.py`: binário (APK, DEX, JAR, AAR, classe, biblioteca nativa, objeto) versionado em `apps/` barra | `g4-binario-em-apps` |
| G4 APK do Orca Mobile com SHA-256 fixado | A mesma regra de `fontes/`: o APK entra em `fontes/` com entrada em `fontes.json`. Ainda não há APK baixado | Coberto por `g1-fontes-sem-registro` |
| G5 nenhum segredo | Gitleaks sobre os arquivos (cópia da árvore ou do índice) e, na completa, sobre o histórico do git, com `--redact` | `g5-segredo` (chave RSA gerada na hora) |
| G6 `unsafe` só em `host`, `loader` e `shims` | `Cargo.toml` da raiz com `unsafe_code = "forbid"` nos lints do workspace; `guardrails.py` barra crate fora dessas três sem `[lints] workspace = true`; o compilador barra `unsafe` nos demais | `g6-crate-sem-forbid`, `g6-unsafe` |
| G7 API do sistema só na camada de hospedeiro | `guardrails.py`: crate fora de `host` que dependa de crate de API do sistema (`libc`, `nix`, `objc2*`, `windows*`, `core-foundation*` e outros) ou que tenha bloco `extern "..." { }`, `#[link]` ou `std::os::{unix,macos,linux,windows,fd}` | `g7-api-do-sistema` |
| G8 desempenho sem piora acima de 10% | Não implementada: vale a partir do Degrau 3 e depende do script de medição, que ainda não existe | |
| G9 sem marcador de trabalho inacabado | `guardrails.py`: os marcadores usuais de pendência e as macros `todo!` e `unimplemented!` em qualquer arquivo fora de `docs/`, `evidencias/`, `third_party/` e Markdown. Desde D0.2b (decisão do portão P2), num `.patch` em `patches/` contam só as linhas acrescentadas e o texto fora dos trechos; contexto, removidas e o cabeçalho `@@` são código original | `g9-marcador`, `d0-marcador-acrescentado-patch`, `d0-marcador-fora-de-patch`; passa: `d0-marcador-contexto-patch` |
| G9 commit só com verificação verde | Gancho de commit (P.4); `guardrails.py` barra se `core.hooksPath` não for `.githooks` ou se o gancho não for executável; e a regra de remoto | `g9-gancho-desativado`; casos de commit em P.4 |

Descobertas:

- O `.gitignore` original tinha `fontes/` e `saida/` sem âncora, o que ignorava qualquer pasta com esses nomes em qualquer nível. Um recurso em `services/src/main/resources/fontes/` ficaria fora do git e fora das verificações sem aviso; o caso `g1-dados` mostrou isso. Agora são `/fontes/` e `/saida/`.
- O JUnit é EPL (4 é EPL-1.0, 5 é EPL-2.0), fora da lista de G1. O teste de exemplo de Kotlin usa TestNG, que é Apache-2.0, com as dependências dele (JCommander, SLF4J, jQuery em WebJar) todas permissivas.
- O macOS não tem afinidade de CPU. O limite de 6 núcleos é aplicado pelo paralelismo de cada ferramenta (`CARGO_BUILD_JOBS`, `CMAKE_BUILD_PARALLEL_LEVEL`, workers do Gradle, threads do `d8`, `-XX:ActiveProcessorCount=6` em toda JVM) e a prioridade por `nice` e pela classe de QoS `utility`. A medição está em P.7.
- O Gradle sobe um daemon de uso único quando os argumentos de JVM do projeto diferem dos do cliente; ele encerra no fim do build. A verificação de processos espera até 10 s antes de acusar.
- O macOS não deixa ler o ambiente de binários da plataforma (`/bin/sleep`, `/usr/bin/tee`); a marca no ambiente só pega JVMs e ferramentas do Homebrew e do Rust. O caso `g3-processo-solto` mostrou isso, e a regra passou a considerar também o grupo de processos com a hora de início. Fica de fora um processo que troque de grupo e cujo ambiente não se possa ler.
- O único bash disponível sem instalar nada é o 3.2 do macOS; os scripts são escritos para ele.
- Um arquivo versionado apagado da árvore sem `git rm` quebrava a cópia usada pela varredura de segredos. Achado ao rodar a suíte em P.4 e corrigido com `arquivos_da_arvore` em `scripts/lib/ambiente.sh`, que lista só os arquivos que existem.
- No modo `--indice`, o conteúdo conferido é o do índice, mas os scripts que conferem são os da árvore de trabalho.
- Tudo o que build e verificação geram vai para `saida/`: alvo do Cargo, `CARGO_HOME`, `GRADLE_USER_HOME`, build do Gradle e do Kotlin, build do CMake, cache do Ruff. Um build completo deixa `git status` limpo.

### P.4

- `.githooks/pre-commit` roda `./verificar --rapida --indice`: formatação, lint, guardrails (com segredos), disco e processos, sobre o conteúdo do índice. O índice é copiado para `saida/verificacao/indice/` com `git checkout-index` e conferido lá; assim o que se confere é exatamente o que vai para o commit, mesmo com parte das mudanças fora do índice. O caso `p4-commit-so-no-indice` prova isso: o arquivo de licença proibida só no índice, apagado da árvore, ainda recusa o commit.
- O gancho é ativado com `git config core.hooksPath .githooks`, que é configuração local e não vai no commit. Num clone novo é preciso rodar esse comando uma vez; enquanto não rodar, a verificação local falha com a instrução (regra "G9 gancho de commit ativo").
- O gancho leva cerca de 15 s neste repositório, quase todo no Clippy, que recompila os crates do projeto a partir da cópia do índice.
- Casos de commit recusado: `p4-commit-lint` (formatação Rust), `p4-commit-segredo` (chave RSA gerada na hora), `p4-commit-licenca` (`COPYING` com texto da GPL), `p4-commit-so-no-indice`. Em todos o commit não é criado.

### P.5

- Artefato: `org.robolectric:android-all:16-robolectric-13921718-2`, a versão 16 mais nova no Maven Central. Em `fontes/maven/org.robolectric/`: o jar (203.450.935 bytes, SHA-256 `ead18e465e8a4c2b93a59d7d7a68c1830f3cd8f1b6bcdfd96f45d658ba979ce3`) e o POM (SHA-256 `2206d4a1e45d0d5bdd9ac130596f35c09387829865a2eda1b1d56041bb7c9236`). Os dois SHA-256 batem com os `.sha256` publicados pelo Maven Central. `scripts/baixar-binarios` baixa o que está em `fontes.json` e confere.
- Conteúdo (`evidencias/preparacao/android-all/conteudo.txt`): não traz `java.*` do OpenJDK nem nada do `libcore/ojluni` (`core-oj` ausente); traz parte do `core-libart` (`libcore.*`, `dalvik.*` e 26 classes `java.*` próprias do Android), ICU4J com dados, Conscrypt, OkHttp, o `services.jar` e `libandroid_runtime` nativa para Linux, Windows e macOS (inclusive arm64). Não é a variante instrumentada. É o Android 16 do lançamento (`BLR2.250402.052`), não o QPR2 dos fontes do ART.
- Conversão (`evidencias/preparacao/android-all/d8.txt`): a amostra de 1.599 classes e o jar inteiro convertem para DEX com o `d8` do SDK, sem erro nem aviso. O jar inteiro vira 11 DEX em 76 s.
- Recomendação no [ADR 0006](../adr/0006-origem-do-framework.md), com status `proposed`: framework do `android-all` para desenvolver; boot classpath compilado do fonte do QPR2; nada do pacote redistribuído até decisão. A decisão do portão P1 é do dono do projeto.
- O `d8` usou em média 6,6 núcleos (8 min 39 s de CPU em 1 min 19 s): as 6 threads de trabalho mais as de JIT e de coleta de lixo da JVM. Tratado em P.7.

### P.6

- A lista saiu dos `Android.bp` do ART, do libcore, do libnativehelper e do libbase no próprio ramo, olhando o que vale para hospedeiro (`host`, `linux`, `not_windows`, `darwin`) e para o boot classpath. São os 17 projetos da pesquisa mais `system/unwinding`, `system/libprocinfo`, `external/fmtlib`, `external/lzma`, `external/dlmalloc`, `external/cpu_features`, `external/okhttp`, `external/bouncycastle` e `external/apache-xml`.
- Ficaram de fora, com o motivo: `bionic` (cabeçalhos e `libasync_safe` só no alvo Android), `external/libcap` (só em Linux), `packages/modules/StatsD`, `frameworks/libs/modules-utils` e `system/core` (só no alvo Android). As bibliotecas de flags do `aconfig` (`libaconfig_storage_read_api_cc`, `art-aconfig-flags-lib`, `libcore-aconfig-flags-native-lib`) que o `libartbase` usa em Linux vêm de `platform/build` e de código gerado; gerar ou substituir isso fica para o inventário de D0.2, sem baixar `platform/build` agora.
- `scripts/baixar-aosp --registrar` grava commit e tag em `fontes.json` na primeira vez; sem a opção, o script só aceita o commit registrado. Se o ramo andar, busca o commit registrado direto no servidor.
- Reprodução (validação manual 4): `fontes/aosp/` apagada e refeita em 1 min 49 s, com os mesmos 26 commits e árvores limpas. Os tamanhos do `.git` variam até 10% entre clones porque a compressão do pacote muda; o conteúdo é o mesmo.
- `external/vixl` (430 MB) e `external/icu` (525 MB) são a metade do total; no `vixl` o peso são os traços de teste.

### P.7

- Limites em `scripts/lib/ambiente.sh`: `limitado` roda o comando com `nice -n 10` e `taskpolicy -c utility`; paralelismo de 6 para Cargo, CMake, CTest, Ninja e `make`; ferramentas JVM com `NUCLEOS_MAX - 2` = 4 threads de trabalho (workers do Gradle, `--thread-count` do `d8`) e `-XX:ActiveProcessorCount=6`. A verificação local barra script que chame ferramenta de build sem `limitado` (`g3-sem-limitado`), falha acima de 40 GB (`g3-disco`) e falha se sobrar processo (`g3-daemon-gradle`, `g3-processo-solto`).
- Build de teste (`tests/preparacao/limite-de-nucleos.sh`, `evidencias/preparacao/limite-de-nucleos.txt`): duas cargas, uma por vez, amostradas a cada segundo pela árvore de processos.
  - C++ com CMake e Ninja, 48 unidades de tradução pesadas: média de 5,5 núcleos pelo tempo de CPU, pico amostrado de 600%, no máximo 6 compiladores ao mesmo tempo, tudo com nice 10.
  - `d8` no `android-all` inteiro: média de 5,6 núcleos, mas picos amostrados de até 7 núcleos. Com 6 threads de trabalho a média era 6,4 núcleos; com 4, cai para 5,6 sem aumentar o tempo (70 s contra 71 s). Com JIT e coleta de lixo reduzidos por flag da JVM a média cai para 3,9, mas o tempo sobe 70%; não adotado.
- Ressalva: numa JVM, as threads de JIT e de coleta de lixo rodam junto com as de trabalho e não há como travá-las num teto de núcleos no macOS. A média fica abaixo de 6, mas rajadas curtas chegam a 7. Travar em 6 também nos picos pediria 3 threads de trabalho, ao custo de tempo; fica para o dono do projeto decidir se a regra G3 vale para a média ou para o pico.
- O `ninja` dispara cada compilador em grupo de processos próprio, e o clang da Apple roda o `-cc1` como processo filho. Por isso a medição segue a árvore de processos, e a regra de processos residuais passou a acusar também os descendentes de um processo marcado.
- Validação manual 2 (Monitor de Atividade durante um build) é do dono do projeto; a medição automática acima é o que dá para afirmar daqui.
- Uso de disco do projeto: 2,4 GB (`fontes/` 2,0 GB, `saida/` 0,4 GB), contra o teto de 40 GB.

### Fatos novos para P.8

Não são decisão; registrados para o dono do projeto decidir P.8.

- A regra "arquivo de licença proibida" barra qualquer arquivo versionado fora de `docs/` com texto da GPL. Um patch em `patches/` que toque arquivo do `libcore/ojluni` traz o cabeçalho GPLv2 com Classpath Exception no contexto do diff e será barrado. Se P.8 aceitar o libcore sem modificação, ainda é preciso decidir se patches no ojluni são permitidos e, se forem, como a regra os trata.
- Crates Rust muito comuns declaram `Unicode-3.0` junto da licença principal (por exemplo, `unicode-ident`, dependência de `proc-macro2`, que quase todo crate com macro usa). Pela lista atual de G1, a varredura barra esses crates. A decisão sobre dados do ICU, que também são `Unicode-3.0`, decide isso junto.
- O `android-all` não traz o `core-oj`. O boot classpath vai ter de ser compilado do `libcore` (com o `ojluni` GPLv2 com Classpath Exception) de qualquer forma; não existe caminho por pacote pronto que evite essa peça. Os dados do ICU (6.487 arquivos) vêm dentro do `android-all`.
- O JUnit, padrão de teste em Java e Kotlin, é EPL e fica fora da lista mesmo como dependência só de teste; a verificação trata classpath de teste como dependência.

## Ferramentas instaladas

Instaladas em 2026-12-18, sem privilégio de administrador. As quatro de P.2 foram autorizadas pelo dono do projeto; as demais são as que a verificação local usa. `Cellar` é `/opt/homebrew/Cellar`.

| Ferramenta | Versão | Local | Tamanho |
|---|---|---|---|
| CMake | 4.5.1 | Homebrew, `Cellar/cmake/4.5.1` | 81 MB |
| Ninja | 1.13.2 | Homebrew, `Cellar/ninja/1.13.2` | 0,4 MB |
| Gradle | 9.9.4 | Homebrew, `Cellar/gradle/9.9.4` | 209 MB |
| NDK do Android | r30 (30.0.16248370) | `~/Library/Android/sdk/ndk/30.0.16248370`, pela CLI `android sdk install` | 2,9 GB |
| OpenJDK, dependência do Gradle e do ktlint | 27.0.1.1 | Homebrew, `Cellar/openjdk/27.0.1.1` | 374 MB |
| icu4c@79, brotli, gradle-completion, dependências novas do Gradle | 79.1, 1.2.1, 9.8.0 | Homebrew, `Cellar/` | 87 MB |
| ShellCheck, lint de shell | 0.12.0 | Homebrew, `Cellar/shellcheck/0.12.0` | 70 MB |
| shfmt, formatação de shell | 3.15.0 | Homebrew, `Cellar/shfmt/3.15.0` | 3,4 MB |
| ktlint, formatação e lint de Kotlin | 2.0.0 | Homebrew, `Cellar/ktlint/2.0.0` | 94 MB |
| clang-format, formatação de C++ | 23.1.7 | Homebrew, `Cellar/clang-format/23.1.7` | 3,6 MB |
| Ruff, formatação e lint de Python | 0.17.7 | Homebrew, `Cellar/ruff/0.17.7` | 27 MB |
| Gitleaks, varredura de segredos | 8.30.1 | Homebrew, `Cellar/gitleaks/8.30.1`; já estava instalado | 15 MB |
| Python, para as verificações de guardrails | 3.9.6 | `/usr/bin/python3`, das Command Line Tools; já estava instalado | |

Efeito colateral: ao instalar o Gradle, o Homebrew atualizou 16 dependências que já existiam, mesmo com `HOMEBREW_NO_INSTALL_UPGRADE=1`: cairo 1.18.6, fontconfig 2.18.4, freetype 2.15.0, glib 2.90.2, harfbuzz 15.2.0, jpeg-turbo 3.2.1, libpng 1.6.59, libunistring 1.5, libx11 1.8.14, libxrender 0.9.13, little-cms2 2.20, lz4 1.11.1, pcre2 10.49, xorgproto 2026.1, xz 5.8.5 e zstd 1.6.0, somando 105 MB. As versões anteriores continuam no `Cellar` até um `brew cleanup`. As instalações seguintes usaram `--ignore-dependencies`, porque as dependências delas já existiam.

A varredura de licenças das dependências é própria (`scripts/guardrails.py`): lê as licenças declaradas pelo Cargo e pelos POMs do Maven, sem ferramenta extra. A verificação local roda com `PATH` fixo (`/opt/homebrew/bin` antes de tudo), para não pegar outra cópia de uma ferramenta, como o Ruff 0.15 do pyenv.

## Projetos baixados

Clone raso do ramo `android16-qpr2-release` em `fontes/aosp/`, por `scripts/baixar-aosp`, que confere o commit registrado em `fontes.json`. Todos os ramos estavam, em 2026-12-18, no commit da tag `android-16.0.0_r4` (BP4A.251205.006). Tamanho medido com `du`, incluindo o `.git` raso.

| Projeto | Tag | Commit | Tamanho | Para quê |
|---|---|---|---|---|
| `art` | `android-16.0.0_r4` | `1690c6912a79` | 124,9 MB | o ART |
| `libcore` | `android-16.0.0_r4` | `1c599b67bcd3` | 134,6 MB | biblioteca de classes Java e nativos do libcore (boot classpath) |
| `libnativehelper` | `android-16.0.0_r4` | `2d584ec2da2c` | 0,7 MB | JNI |
| `system/libbase` | `android-16.0.0_r4` | `bdf0f4db82fa` | 1,0 MB | base de C++ usada pelo ART |
| `system/logging` | `android-16.0.0_r4` | `58dac317ea08` | 3,1 MB | liblog |
| `system/libziparchive` | `android-16.0.0_r4` | `94db64a81930` | 7,5 MB | leitura de zip e APK |
| `system/unwinding` | `android-16.0.0_r4` | `dca355ef5ab1` | 114,1 MB | libunwindstack, pilha nativa do runtime |
| `system/libprocinfo` | `android-16.0.0_r4` | `f29c3352895e` | 0,4 MB | dependência do libunwindstack |
| `external/fmtlib` | `android-16.0.0_r4` | `d50695f04854` | 4,0 MB | dependência do libbase |
| `external/zlib` | `android-16.0.0_r4` | `a6f47e8bd7c1` | 3,4 MB | libz |
| `external/lz4` | `android-16.0.0_r4` | `2fe12748754b` | 2,7 MB | compressão no ART |
| `external/zstd` | `android-16.0.0_r4` | `996b72e71cca` | 12,8 MB | compressão (libziparchive) |
| `external/lzma` | `android-16.0.0_r4` | `1ce995691b4d` | 15,6 MB | minidebuginfo (libelffile) |
| `external/tinyxml2` | `android-16.0.0_r4` | `5f2c372c6213` | 4,4 MB | libartbase |
| `external/dlmalloc` | `android-16.0.0_r4` | `01a95ac67e50` | 0,4 MB | espaço de alocação do runtime |
| `external/cpu_features` | `android-16.0.0_r4` | `76df2471cbea` | 1,1 MB | detecção de CPU no libart |
| `external/vixl` | `android-16.0.0_r4` | `c55682a8f057` | 430,5 MB | assembler e disassembler arm64 do compilador do ART |
| `external/googletest` | `android-16.0.0_r4` | `cbeab5d01811` | 5,5 MB | testes do ART (D0.7) |
| `external/icu` | `android-16.0.0_r4` | `042af546d67c` | 524,6 MB | ICU4C e ICU4J do libcore |
| `external/fdlibm` | `android-16.0.0_r4` | `34840811850a` | 0,8 MB | StrictMath do libcore |
| `external/expat` | `android-16.0.0_r4` | `79dde19a8fe1` | 139,4 MB | XML nativo do libcore |
| `external/boringssl` | `android-16.0.0_r4` | `1e3b72798183` | 171,6 MB | criptografia do Conscrypt |
| `external/conscrypt` | `android-16.0.0_r4` | `771401e90ac8` | 52,6 MB | TLS e criptografia (boot classpath) |
| `external/okhttp` | `android-16.0.0_r4` | `e3d37d381375` | 6,3 MB | HTTP do boot classpath |
| `external/bouncycastle` | `android-16.0.0_r4` | `448496fc508b` | 26,3 MB | criptografia do boot classpath |
| `external/apache-xml` | `android-16.0.0_r4` | `35bfcabed8bb` | 47,4 MB | XSLT e XPath do boot classpath |
| `build/release` | `android-16.0.0_r4` | `099813309179` | 59 MB | valores das flags do `aconfig` na configuração de release; acrescentado em D0.3 |
| `system/core` | `android-16.0.0_r4` | `e9d1fa3705d7` | 20 MB | cabeçalhos de `libcutils` e `libutils` que o `liblog` de hospedeiro inclui; acrescentado em D0.3 |
| `frameworks/libs/modules-utils` | `android-16.0.0_r4` | `e945bbce0ccb` | 1,7 MB | anotações `android.annotation` que o libcore usa ao compilar; acrescentado em D0.3b |
| `tools/platform-compat` | `android-16.0.0_r4` | `4ab77c670ae1` | 0,7 MB | anotações `android.compat.annotation` do libcore e do ICU; fora de `platform/` no servidor (campo `url` em `fontes.json`); acrescentado em D0.3b |
| `external/musl` | `android-16.0.0_r4` | `685ca1143a42` | 14 MB | `elf.h` (MIT) do `libelffile` e do `libunwindstack`, que o macOS não tem; acrescentado em D0.4 |
| **Total** | | | 1,88 GB | |

## Registro de conclusão

| Campo | Valor |
|---|---|
| Data | 2026-12-18 |
| Commit | `019d389` (última mudança de código da preparação) |
| Saída da verificação local | [`evidencias/preparacao/verificacao-arvore-limpa.log`](../../evidencias/preparacao/verificacao-arvore-limpa.log), verde; refeita em 2026-12-18 no mesmo commit, verde |
| Uso de disco do projeto | 2,2 GB de 40 GB |
| Decisão do portão P1 | ADR 0006 aceito; `libcore/ojluni` aceito como exceção, com patches; Unicode-3.0 aceita, só a Roboto embarcada, fontes e certificados do macOS; limite de núcleos pela média |
| Conferência do dono do projeto | Portão P1 respondido por ele em 2026-12-18. O roteiro manual da seção "Validação" não foi executado por ele |
