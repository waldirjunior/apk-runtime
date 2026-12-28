# Continuar no Windows e no Linux, noutra máquina

Para o agente que clona este repositório num PC com Windows e Linux e nunca viu o projeto. Escrito em 2026-12-24, no Mac. **Nada daqui rodou num PC**: o que foi conferido, e como, está em [`ponto-de-partida.txt`](../../evidencias/linux/ponto-de-partida.txt).

**Estado:** Não iniciado. O dono do projeto decidiu começar os dois sistemas em paralelo com o macOS, sem esperar a Primeira entrega.

## Em um minuto

- **No Linux, comece pela [L0.1](#linux-o-primeiro-trabalho):** compilar o ART do Android em ELF. Não depende do Mac nem de combinar nada. O Linux pode ser o WSL 2, com [cuidados](#se-o-linux-for-o-wsl-2).
- **No Windows, comece pela [W0.1](#windows-o-primeiro-trabalho):** um programa de teste que responde, em oito itens, se o porte existe.
- **No `crates/host`, escreva só no arquivo do seu sistema.** Os outros são o código que o Mac usa, e a verificação dele só roda lá ([como não colidir](#como-não-colidir-com-o-mac)).
- **Leia as [decisões que faltam](#o-que-decidir-com-o-dono-do-projeto)** e leve-as ao dono do projeto. As já tomadas estão no mesmo lugar.

## O que ler, nesta ordem

Cerca de uma hora.

| | O quê | Tempo | Para quê |
|---|---|---|---|
| 1 | [`AGENTS.md`](../../AGENTS.md) | 5 min | As regras |
| 2 | [Visão geral](../guias/visao-geral.md) | 10 min | O que acontece do clique ao primeiro quadro |
| 3 | [Windows e Linux](../guias/windows-e-linux.md) | 5 min | O que serve e o que muda |
| 4 | [Estudo do Windows](../pesquisa/windows.md), seções 1, 2 e 6 | 20 min | Os mecanismos e os riscos. A seção 7 é a do Linux |
| 5 | [Proposta de Degraus](windows-proposta.md), W0 e W1 | 10 min | As metas, com a verificação de cada uma |
| 6 | [Bibliotecas nativas](../guias/bibliotecas-nativas.md) | 10 min | O loader e os shims, que as metas grandes usam |

Só quando precisar: [`guardrails.md`](../guardrails.md), o [ADR 0004](../adr/0004-shims-de-host-em-vez-de-bionic-real.md) e o [0019](../adr/0019-shims-de-bionic-em-duas-camadas.md) (shims), o [0007](../adr/0007-build-do-art-fora-do-soong.md) (build do ART) e as [armadilhas](../guias/armadilhas.md).

## O que já se sabe

1. **O caminho é o ART em ELF**, compilado para Android x86_64 com o NDK e carregado pelo nosso loader, nos dois sistemas. Ele compila e liga. Nunca iniciou.
2. **O Orca Mobile, o app que serve de alvo, traz as 31 bibliotecas em x86_64.** Não há tradução de processador a fazer.
3. **No Windows, o que pode encerrar o porte** é o ART não se sustentar no processo: falhas de memória, pilha cheia, 4 GiB baixos, memória zerada e retornos desviados. A W0.1 responde.
4. **No Linux não se conhece risco desse tamanho.** O kernel é o que o ART espera. Falta a nossa Camada de hospedeiro.

## O que o clone traz e o que não traz

| Traz | Não traz |
|---|---|
| O código, os patches, os testes e os documentos | Os fontes do Android: 0,8 GB, por `scripts/baixar-aosp` |
| A lista de pastas de inclusão do ART, que saía só do build do Mac ([`inclusoes.json`](../../evidencias/windows/inclusoes.json)) | O NDK, a llvm-mingw e o CEF do Windows e do Linux |
| Os experimentos do estudo, em [`evidencias/windows`](../../evidencias/windows/LEIA.md) | O APK do Orca Mobile, com endereço e SHA-256 em [`fontes.json`](../../fontes.json) |
| | O Runtime compilado, os jars do Java do Android e o `framework.jar`: só o build do Mac os faz hoje |
| | O histórico do git e os registros internos do repositório de trabalho |

O clone não tem link simbólico, nome com acento nem dois nomes que só mudem em maiúsculas. No Windows, clone sem converter o fim de linha, porque não há `.gitattributes`.

## O que roda num PC

**O build do Runtime só roda num Mac com Apple Silicon.** `compilacao/CMakeLists.txt` e `scripts/conferir-ferramentas` recusam outra máquina. Também não rodam:

- `./verificar`, `scripts/testar`, `scripts/integrar` e todo `scripts/compilar*`. Eles passam por `taskpolicy` e `lockf`, que são do macOS;
- `scripts/preparar-arvore`: aplica os patches numa cópia feita com `cp -c`, do APFS. Num PC, use só o `scripts/baixar-aosp`;
- `scripts/guardrails.py guardrails --cache-gradle`: pede o cache do Gradle de um build completo. Com `--sem-gradle` ele roda, sem conferir as licenças dos módulos Maven.

### Os crates

| Crate | Linux x86_64 | Windows x86_64 |
|---|---|---|
| `exemplo`, `instalacao` | Compilam e passam no WSL 2: 2 de 2 e 7 de 7 testes (`cargo clippy --all-targets` também passa) | O mesmo |
| `instalador` | Compila e roda no WSL 2. `painel::` passa (18 de 18). Pulando `com_o_app_aberto_nao_abre_de_novo_nem_remove` (trava por chamar `/usr/bin/lockf`), passam 79 e falham 21 (Lançador e credenciais do macOS) | Compila, com os testes. Vários chamam `/bin/chmod` e `/bin/ln`: conte com mais falhas |
| `host` | Compila no WSL 2 (com `fontes/aosp/frameworks/native` presente). O que falta está nos arquivos `linux.rs` e **para com o nome** quando é chamado ([ADR 0050](../adr/0050-host-em-parte-comum-e-uma-por-sistema.md)). Os testes não compilam: 17 erros em 6 arquivos | O mesmo, nos `windows.rs`. Os testes têm 78 erros em 12 arquivos |
| `shims`, `loader`, `nativo` | Compilam no WSL 2. O que depende do processador está nos `x86_64.rs` e para com o nome. Os testes dos `shims` falham ao compilar em 1 erro (`std::arch::aarch64` em `variadicas/testes.rs`). Os do `loader` compilam: na lib passam 13 e 1 para com o nome em `sistema::processo::aleatorios`; os de integração pedem o NDK no caminho do macOS. `nativo` passa (0 testes) | O mesmo |

No Linux x86_64 a coluna acima foi conferida no WSL 2 ([`l0.1-art-em-elf.txt`](../../evidencias/linux/l0.1-art-em-elf.txt)). No Windows x86_64, "compila" ainda quer dizer `cargo check` feito no Mac, sem teste rodado lá.

### Os testes em Python e as ferramentas

| O quê | Linux | Windows |
|---|---|---|
| `teste_aconfig`, `teste_avisos_de_licenca`, `teste_blueprint`, `teste_conferir_envio`, `teste_guardrails`, `teste_guias_nas_duas_linguas`, `teste_licencas_do_build`, `teste_nao_atendidos`, `teste_sysprop`, `teste_verificar` | Passam no WSL 2 (173 testes) e na integração contínua (`.github/workflows/linux.yml`). `teste_medicao_do_degrau_3` e `teste_medicao_do_degrau_5` falham no Linux ao carregar `/usr/lib/libSystem.B.dylib` | Não conferido. O `teste_guardrails` usa `/bin/bash` e deve falhar |
| Os outros `scripts/teste_*.py` | Não: pedem o Runtime compilado ou programas do macOS | Não |
| `scripts/avisos_de_licenca.py` e `scripts/guias_nas_duas_linguas.py` | Passam no WSL 2 (assim como `scripts/guardrails.py guardrails --sem-gradle`) | Devem rodar, com `python` na frente |
| `scripts/baixar-aosp` | Roda no WSL 2 (49 projetos conferidos, 2,3 GB em `fontes/`): pede `bash`, `git` e `/usr/bin/python3`; emite aviso não fatal de `LC_ALL=en_US.UTF-8` se o locale não estiver gerado | Não use. A W0.1 não precisa dos fontes |
| `ruff check` e `ruff format --check`, `cargo fmt --check` | Passam no WSL 2 (junto com `clang-format --dry-run --Werror`) | Devem rodar |
| `evidencias/windows/art_em_elf.py` | Roda no WSL 2 apontando `NDK` para `toolchains/llvm/prebuilt/linux-x86_64`: repete os números do estudo ([`l0.1-art-em-elf.txt`](../../evidencias/linux/l0.1-art-em-elf.txt)) | Não conferido |

Se algo que "deve" não rodar, anote aqui. É o primeiro resultado útil.

## Linux: o primeiro trabalho

### A hipótese, conferida

A proposta punha as duas metas maiores do W0 no Mac, sob o Rosetta: a W0.4 (loader e shims em x86_64) e a W0.5 (o ART em ELF iniciando pelo nosso loader). A pergunta era se elas rodariam direto num Linux x86_64 e seriam o começo dos dois sistemas.

**Vale para o ART. Para o loader e os shims, vale com uma condição: o `host` precisa antes da metade Linux dele.**

| | No Mac, sob o Rosetta | No Linux x86_64 |
|---|---|---|
| O código do ART e das bibliotecas do APK | Traduzido | **Direto no processador** |
| O `host`, de que o loader e os shims dependem | Falta a parte de x86_64 do macOS | **Falta o que está nos `linux.rs`.** Antes da separação eram 160 erros em 19 arquivos, e o loader e os shims usam direto 11 deles |
| A parte de processador do loader e dos shims | A fazer | A mesma |
| O canário de pilha, em `fs:0x28` | O loader troca as leituras | A glibc guarda o dela no mesmo lugar: deve servir sem troca **[suposição]** |
| O registrador `gs`, da montagem do ART | É do macOS: pede patch | **Livre.** O AOSP o ajusta com `arch_prctl` ([`thread_x86_64.cc`](https://android.googlesource.com/platform/art/+/refs/tags/android-16.0.0_r4/runtime/arch/x86_64/thread_x86_64.cc)) |
| Falhas de memória, páginas de 4 KiB, `futex` | Os do macOS | Os que o ART espera |
| Prazo | O macOS 27 é o último com o Rosetta | Nenhum |

O trabalho a mais no `host` não se perde: é o porte do Linux. **Recomendo fazer a W0.4 e a W0.5 no Linux, e não no Mac.**

**O que elas adiantam para o Windows:** o loader e os shims em x86_64, o ART em ELF ligado por inteiro e as funções da libc que faltam (180 na conta do estudo).

**O que elas não provam para o Windows:** a thread atual sem `fs` e sem `gs`, as falhas pelo tratador do Windows, a pilha cheia na própria pilha, os 4 GiB baixos por `VirtualAlloc2`, a memória zerada, a pilha protegida e a troca de convenção de chamada. Isso é da W0.1.

### As metas

| Meta | Depende de | Entrada | Resultado | O que a encerra |
|---|---|---|---|---|
| **L0.1** Pequena | Nada | O clone, os fontes e o NDK | O ART e o libcore em ELF compilados no Linux, e a lista do que roda num PC conferida | Os números do estudo se repetem: `libart` 607 de 608, libcore 81 de 81, `libart.so` ligado com os mesmos 3 símbolos faltando. Saída em `evidencias/linux/`, e a tabela acima corrigida |
| **L0.2** Média | Nada: a separação do `host` ([W1.1](windows-proposta.md#w1-o-art-no-windows)) está feita | O `host` separado e os contratos do [ADR 0050](../adr/0050-host-em-parte-comum-e-uma-por-sistema.md) | Os `linux.rs` de `sistema`, `imagem` e `constantes` com código no lugar do que falta. O resto continua a **falhar pelo nome** | Os testes de `sistema`, `imagem`, `espera` e `constantes` passam no Linux |
| **L0.3** Grande, é a W0.4 | L0.2 | As 31 bibliotecas x86_64 do APK | O loader e os shims em x86_64 | A `libsodium` do APK calcula um SHA-256 e assina, pelo loader do produto. Uma exceção C++ atravessa duas bibliotecas. Os testes de unidade do loader passam em x86_64 |
| **L0.4** Grande, é a W0.5 | L0.3, e os jars do Java vindos do Mac | O `libart.so` da L0.1 e o [`Ola.java`](../../tests/degrau-0-art-macos/vm/Ola.java) em DEX | O ART em ELF iniciado pelo nosso loader | A linha impressa e a saída 0, três vezes seguidas. A lista das funções da libc que ficaram sem atender |

**Comece pela L0.1.** A L0.2 pode andar ao mesmo tempo: procure `falta` nos `linux.rs`, e o contrato de cada função está no ADR 0050. Também falta o inventário do Linux: janela, cofre, sandbox, rede e instalação, no molde da [seção 5 do estudo](../pesquisa/windows.md#5-o-sistema-em-volta).

### O que já se sabe que vai aparecer

Lido no código, e não testado:

- **O loader recusa armazenamento por thread do ELF** (`PT_TLS`, em `crates/loader/src/elf.rs`), e o `libart.so` tem 8 bytes dele. Compile com `-femulated-tls`, como a variante `sem-fs` do `art_em_elf.py`.
- **`Thread::Current` lê a posição 7 dos espaços do bionic**, que é `fs:0x38`. Num processo com a glibc, esse endereço fica dentro do bloco de thread dela **[suposição]**. Não escreva ali: forneça outro `bionic/tls.h`, como o de [`evidencias/windows/tls`](../../evidencias/windows/tls/bionic/tls.h).
- **O `arch_prctl` do ART passa pela função `syscall`**, e a dos shims só atende uma lista curta, com os números do arm64 (`crates/shims/src/chamadas.rs`). Em x86_64 os números são outros.
- **Os shims recusam `sigaction` de `SIGSEGV` e outros cinco sinais**, para o app não tomar o que é do ART (`crates/shims/src/sinais.rs`). Em ELF, o próprio ART pede por ali. É preciso distinguir quem pede.
- **O loader pede segmentos alinhados a 16 KB.** As bibliotecas do APK e o `libart.so` do script já são.
- **Declare os shims com `extern "sysv64"`.** No Linux é o mesmo que `extern "C"`, e no Windows faz a troca de convenção.
- **Dá para testar no Linux a thread atual do Windows** **[suposição]**: com `gs` apontando para um bloco nosso, a posição própria que o Windows vai usar pode ser lida da mesma forma. Se funcionar, a L0.4 roda nas duas variantes, e o patch da montagem fica provado antes do PC com Windows.

## Windows: o primeiro trabalho

**A W0.1: o programa de teste.** Os [oito itens](../pesquisa/windows.md#o-primeiro-experimento) estão no estudo, com o que cada um mede.

| | |
|---|---|
| **Entrada** | Um PC com Windows 11 em x86_64, o NDK, a llvm-mingw, o pacote oficial do CEF para Windows e as bibliotecas x86_64 do APK. Não pede os fontes do Android nem os crates do projeto |
| **Resultado** | Uma biblioteca em ELF, compilada sem zona vermelha (`-mno-red-zone`), e dois executáveis que a carregam: um nosso e o `bootstrap.exe` do CEF. Fica em `evidencias/windows/w0.1/`, com o relatório |
| **O que a encerra** | Cada item diz sim ou não, três vezes seguidas, com o estado da pilha protegida no relatório. As 1.000 aberturas do item 3 atravessam 10 reinicializações |
| **Critério de parada** | Os itens 1 a 6 decidem se o porte existe. Se um falhar, e o [recuo da tabela de riscos](../pesquisa/windows.md#6-os-riscos-em-ordem) também, **pare e leve ao dono do projeto**. Não tente outro caminho por conta própria |

**Antes de tudo, veja o processador.** O "sim" dos itens 1, 2 e 5 só vale com a pilha protegida ligada, e ela pede Intel de 12ª geração em diante ou AMD Zen 3 em diante. Se o PC não tiver, faça os outros itens e diga isso no topo do relatório.

**A ordem dos itens:** 6, 1, 3, 4, 2, 5, 7 e 8. É uma sugestão: do mais simples ao que junta tudo, com o item 7 usando um loader mínimo como o de [`canario.c`](../../evidencias/windows/canario.c).

O PC compila e roda. A proposta previa binários feitos no Mac e levados pela rede: isso cai.

## O que instalar

**Tudo o que pede administrador precisa do ok do dono do projeto antes.** São `apt` no Linux e, conforme o pacote, o `winget` no Windows. O resto fica na pasta do usuário. Os comandos não foram testados num PC.

### Linux

Para Ubuntu ou Debian. Noutra distribuição, os mesmos programas.

```sh
sudo apt install git curl unzip python3 build-essential
curl --proto '=https' -sSf https://sh.rustup.rs | sh -s -- --default-toolchain 1.92.0

mkdir -p ~/ferramentas && cd ~/ferramentas
curl -fLO https://dl.google.com/android/repository/android-ndk-r30-linux.zip
echo "5107f898313790e449e87eee2183d9a20602dee9  android-ndk-r30-linux.zip" | sha1sum -c
unzip -q android-ndk-r30-linux.zip
```

O clone e a L0.1:

```sh
git clone https://github.com/waldirjunior/apk-runtime.git apk-runtime && cd apk-runtime
git config user.name "<nome público>"
git config user.email "<endereço noreply do GitHub>"
scripts/baixar-aosp

(cd scripts && python3 -m unittest teste_aconfig teste_avisos_de_licenca teste_blueprint \
  teste_conferir_envio teste_guardrails teste_guias_nas_duas_linguas teste_licencas_do_build \
  teste_nao_atendidos teste_sysprop teste_verificar)
cargo test --locked -p exemplo -p instalacao
cargo test --locked -p instalador -- --skip com_o_app_aberto_nao_abre_de_novo_nem_remove
```

Depois, os comandos de [Sem o build do Mac](../../evidencias/windows/LEIA.md#sem-o-build-do-mac) e estes:

```sh
libc=https://android.googlesource.com/platform/bionic/+/refs/tags/android-16.0.0_r4/libc
mkdir -p saida/windows/bionic/bionic saida/windows/bionic/async_safe
for nome in tls tls_defines macros page malloc fdtrack reserved_signals pac mte \
  android_unsafe_frame_pointer_chase; do
  curl -sSf "$libc/platform/bionic/$nome.h?format=TEXT" | base64 -d >saida/windows/bionic/bionic/$nome.h
done
curl -sSf "$libc/async_safe/include/async_safe/log.h?format=TEXT" | base64 -d \
  >saida/windows/bionic/async_safe/log.h

art=evidencias/windows/art_em_elf.py   # antes, troque a linha NDK = pela pasta do NDK do Linux:
                                       # .../android-ndk-r30/toolchains/llvm/prebuilt/linux-x86_64
python3 $art compilar elf "$(nproc)" saida/windows/elf
python3 $art ligar saida/windows/elf
python3 $art libc saida/windows/elf
```

São 688 objetos. No M4, com 2 processos e prioridade baixa, levou 8 minutos.

### Se o Linux for o WSL 2

**Nada desta seção foi testado.** O dono do projeto autorizou em 2026-12-28 o WSL 2 como máquina de desenvolvimento do Linux, para compilar e testar da L0.1 à L0.4.

**Para o produto, a regra não muda.** O Runtime no Windows é um processo do Windows: não usa WSL, emulador nem máquina virtual, nem para passar um teste da W0.1.

- **Dois clones, sem dividir a pasta.** O do Linux fica na pasta pessoal do Linux, como `~/apk-runtime`, e nunca em `/mnt/c`. O do Windows fica numa pasta do Windows, e é nele que a W0.1 compila e roda. O que um precisa do outro passa pelo git, num branch.
- **Disco e memória antes do build.** Dentro do WSL, `df -h ~`, `free -h` e `nproc`. O disco do WSL é um arquivo no disco do Windows: confira também o espaço livre lá. A memória é só uma parte da do PC, e o limite fica em `.wslconfig`, na pasta do usuário do Windows. Se ela for pouca, troque o `$(nproc)` do build por um número menor.
- **Os resultados dizem que são do WSL 2,** com a saída de `uname -r`, em `evidencias/linux/`.

**O que o WSL 2 não prova,** e fica para depois, num Linux instalado direto no PC:

- medidas de desempenho;
- a janela;
- o sandbox;
- o comportamento do Runtime num Linux de verdade, com outro kernel e sem a camada de virtualização embaixo.

### Windows

No PowerShell, para a W0.1:

```powershell
winget install --id Git.Git
winget install --id Python.Python.3.13

git clone -c core.autocrlf=false https://github.com/waldirjunior/apk-runtime.git apk-runtime
cd apk-runtime
git config user.name "<nome público>"
git config user.email "<endereço noreply do GitHub>"

mkdir $HOME\ferramentas; cd $HOME\ferramentas
curl.exe -fLO https://dl.google.com/android/repository/android-ndk-r30-windows.zip
curl.exe -fLO https://github.com/mstorsjo/llvm-mingw/releases/download/20261215/llvm-mingw-20261215-ucrt-x86_64.zip
Get-FileHash -Algorithm SHA1 android-ndk-r30-windows.zip
Get-FileHash -Algorithm SHA256 llvm-mingw-20261215-ucrt-x86_64.zip
Expand-Archive android-ndk-r30-windows.zip .
Expand-Archive llvm-mingw-20261215-ucrt-x86_64.zip .
```

| Arquivo | Resumo esperado |
|---|---|
| `android-ndk-r30-windows.zip`, 728 MB | SHA-1 `9bf167a1985fa7d4a036186b78f702eab9179408`, do índice do SDK |
| `llvm-mingw-20261215-ucrt-x86_64.zip`, 190 MB | SHA-256 `3a8a99a53ba23f48e8f9c41214e3170a97aeb1b0b7d9dd2eb4e2c514669a2797` |
| [CEF](https://cef-builds.spotifycdn.com/index.html) `cef_binary_158.0.7+g8900448+chromium-158.0.8127.108_windows64_minimal.tar.bz2`, 181 MB | SHA-1 `2b5634cb982bdac9463a161e009240fcb2601726`, do índice do CEF |
| O APK do Orca Mobile | O endereço e o SHA-256 estão em [`fontes.json`](../../fontes.json). As bibliotecas ficam em `lib/x86_64/`, dentro do zip |

O Rust só entra depois da W0.1.

## O que decidir com o dono do projeto

**Já decidido, em 2026-12-24:**

- **O repositório do GitHub é o oficial**, com as duas máquinas nele. O trabalho do PC vai num branch e volta por um pull request para `main`. A verificação do macOS roda num Mac sobre o branch, e só com ela verde o pull request é mesclado, com a autoria de quem fez. Ninguém envia direto para `main`.
- **A separação do `host` (W1.1)** foi feita no Mac. O PC escreve a parte do Linux e a do Windows.
- **O PC do projeto** tem um Intel de 12ª geração ou mais novo, com a pilha protegida: a W0.1 pode responder tudo.

**Falta decidir.** Leve de uma vez, com a recomendação.

| | Decisão | Recomendo |
|---|---|---|
| 1 | **Instalar com administrador** o que está acima | Autorizar a lista, uma vez |
| 2 | **Usar a llvm-mingw e o CEF do Windows nos testes** | Autorizar só para testar. Redistribuir é outra decisão, na W0.6 |
| 3 | **O processador**, só para quem usa outro PC, sem a pilha protegida | Fazer o resto da W0.1 e decidir com o resultado |
| 4 | **Os jars do Java do Android para a L0.4** | O dono do projeto copia do pacote compilado no Mac: não dependem do sistema. Não vão para o repositório |

A 4 vem antes da L0.4. Nenhuma impede a L0.1 nem de escrever a W0.1.

## Como não colidir com o Mac

| Lado | Escreve em | ADRs | Patches |
|---|---|---|---|
| **Windows** | `evidencias/windows/`, `docs/roadmap/windows-*.md` e os arquivos `windows.rs` do `host` | 0051 a 0059 | 0100 a 0119 |
| **Linux** | `evidencias/linux/`, `docs/roadmap/linux-*.md` e os arquivos `linux.rs` do `host` | 0060 a 0069 | 0120 a 0139 |
| **Mac** | Todo o resto | Até 0050 | Até 0099 |

1. **`crates/loader` e `crates/shims`:** a parte de x86_64 vai nos arquivos `x86_64.rs`, ao lado dos `arm64.rs`. O loader recusa ELF que não é de arm64: tirar essa recusa pede conferir antes a [lista do ADR 0050](../adr/0050-host-em-parte-comum-e-uma-por-sistema.md#o-processador). Mudar o resto é combinado antes.
2. **O `host`:** cada área tem a parte comum num arquivo e um por sistema (`fila.rs`, com `fila/macos.rs`, `fila/linux.rs` e `fila/windows.rs`). O `posix.rs`, onde existe, é do macOS e do Linux: se o Linux precisar de outra coisa, a função sai dele para os dois arquivos, e isso é combinado antes. O [ADR 0050](../adr/0050-host-em-parte-comum-e-uma-por-sistema.md) diz o que cada função promete.
3. **`patches/`:** o build do Mac aplica **todos** os patches da pasta. Um patch do Windows ou do Linux só entra ali se não mudar nada no arm64 do macOS. O das leituras de `gs` serve: mexe só na montagem x86_64.
4. **Arquivos de todos** (`Cargo.lock`, `fontes.json`, `THIRD_PARTY.md`, `compilacao/CMakeLists.txt`): mudança mínima, em bloco próprio, dita no pull request.
5. **Um assunto por pull request**, com a saída do que rodou no PC e a frase "a verificação do macOS não rodou", que sai quando ela rodar num Mac.
6. **Traga o `main` para o seu branch antes de cada meta** e antes de pedir a revisão.
7. **Os documentos de governança** (`guardrails.md`, `qualidade.md`, `plano.md`, o [roadmap](README.md)) são do Mac. Proponha a mudança e espere.

## Para colar no agente da outra máquina

```text
Você vai continuar o porte do APK Runtime para Windows e Linux neste PC. O Linux dele pode ser o WSL 2. O projeto roda apps Android como apps nativos do computador, com o ART e o framework reais do Android, sem emulador e sem máquina virtual. Hoje ele só funciona no Mac, e nada tinha rodado num PC quando o documento abaixo foi escrito.

Antes de tudo: se você já fez alguma coisa neste projeto, envie num branch, do jeito que está, e abra um pull request que diga o que rodou e o que não rodou. Confira antes que nada tem senha, nome, e-mail ou caminho da pasta pessoal. Depois traga o main para o seu branch e siga os passos.

1. Leia o AGENTS.md, na raiz do clone. As regras dele valem o tempo todo.
2. Leia docs/roadmap/continuar-no-windows-e-linux.md inteiro e siga a ordem de leitura de lá.
3. Diga em que sistema está, e se o Linux é o WSL 2 ou está instalado direto no PC. Diga também qual é o processador, se ele tem a pilha protegida (Intel de 12ª geração em diante, ou AMD Zen 3 em diante) e quanto disco e memória há livres. No WSL 2, siga a seção "Se o Linux for o WSL 2".
4. Mostre a lista do que precisa instalar com administrador e espere o meu ok.
5. Me apresente a tabela "O que decidir com o dono do projeto", com o que você acha de cada linha. Não espere as respostas para começar o que não depende delas.
6. Comece: no Linux, pela meta L0.1; no Windows, pela W0.1. Se estiver no Linux, faça a L0.1 primeiro.

Em crates/host, crates/loader e crates/shims, escreva só nos arquivos linux.rs, windows.rs e x86_64.rs. O resto, só depois de combinarmos. O WSL 2 serve só para compilar e testar o Linux, da L0.1 à L0.4. No Windows, o Runtime é um processo do Windows: não use WSL, emulador nem máquina virtual, nem para passar um teste da W0.1. Trabalhe num branch e abra um pull request; nunca envie direto para main. Pare nos critérios de parada e me chame.

Ao terminar cada meta, diga o que fez, o que achou, o que falta e o que não conferiu, com a saída guardada em evidencias/linux ou evidencias/windows. Se o documento estiver errado em algum ponto, corrija-o: ele foi escrito num Mac.
```
