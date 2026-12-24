---
status: proposed
---

# O `host` tem uma parte comum e uma implementação por sistema

Cada área do `crates/host` passa a ter um arquivo comum, com a interface e a lógica, e um arquivo por sistema, com as chamadas a ele. O que um sistema ainda não tem compila e falha com o nome da função quando é chamado. O comportamento no macOS não muda. É a W1.1 da [proposta do Windows](../roadmap/windows-proposta.md#w1-o-art-no-windows), e a parte do Linux depende dela.

Hoje o `cargo check` do `host` dá 160 erros em 19 arquivos para `x86_64-unknown-linux-gnu` e 463 em 30 para `x86_64-pc-windows-gnullvm` (medido em `d597bb9`, com o Rust 1.92.0).

Neste ponto do projeto, parte das áreas já está separada. O `scripts/conferir-outros-sistemas` e os arquivos por processador (`arm64.rs`, `x86_64.rs`), descritos abaixo, entram nos próximos commits.

## As regras

1. **Os arquivos.** O molde é o de `rede.rs` com `rede/macos.rs`. `area.rs` tem os tipos públicos, a lógica e os testes. `area/macos.rs`, `area/linux.rs` e `area/windows.rs` têm as mesmas funções, com as mesmas assinaturas. `area.rs` declara o do sistema como `do_sistema`, com `path`, e assim o `rustfmt` do Mac formata os três. Só `area.rs` é visto de fora.
2. **O que é igual no macOS e no Linux** fica em `area/posix.rs`, que o Windows não compila. Só entra ali o que a documentação do POSIX ou os testes garantem igual nos dois. Onde o número ou o formato muda, a função fica no arquivo de cada sistema, mesmo que compile nos dois: o `ru_maxrss` é em bytes no macOS e em KB no Linux.
3. **A interface não tem tipo da `libc`.** Os números de erro, sinal, relógio e opção são os do Android. A exceção é o que já é a libc por definição: `exportacoes_da_libc`, `exportacoes_da_rede` e o `Fluxo` (`FILE*`), um ponteiro que ninguém fora do `host` abre.
4. **Descritor é um número do Android** (`i32`), válido em `sistema::arquivos`, em `fila` e nos shims. Quem é dono de um usa `descritores::Descritor`, que fecha no fim. No macOS e no Linux é o `OwnedFd`. No Windows, o número é o de uma tabela do `host` (W1.3), e nunca um `HANDLE`.
5. **O que falta falha com o nome**, por um lugar só, o módulo `falta`:
   - a função cujo erro leva texto (`io::Result`, `Result<_, String>`) devolve o erro `sandbox::aplicar: não existe no Windows nesta versão do Runtime`;
   - a que só tem errno, ou não tem erro, entra em pânico com o mesmo texto. Numa função chamada por C, o pânico encerra o processo, com a mensagem no log. Um `ENOSYS` chegaria ao app sem dizer quem faltou, e um zero seria sucesso falso;
   - a exportação para C que não faz sentido num sistema não existe nele, e quem a pede não liga.
6. **Nenhum ramo `not(macos)` finge.** Três fazem isso hoje e passam a falhar: `aviso::mostrar_e_esperar` não mostra nada, `navegador::sem_sinal` diz que protegeu do `SIGPIPE`, e as fontes de reserva respondem que não há nenhuma.

## Os contratos

"Por sistema" é o que cada `macos.rs`, `linux.rs` e `windows.rs` tem de entregar. O resto da área é comum.

### `sistema`: o que os shims e o loader usam

| Área | Por sistema | O que promete |
|---|---|---|
| `sistema.rs` | `errno`, `definir_errno` | O erro da última chamada **desta thread**, com o número do sistema. A parte comum o traduz para o do Android. Ler não o apaga |
| `memoria` | alocar, realocar, liberar; `mapear`, `desmapear`, `proteger`, `travar`, `aconselhar`; `descartar`, `regiao`, `ler` | Bloco alinhado a 16 bytes. Com `fixo`, `mapear` troca o que há na faixa. Sem ele, o sistema escolhe uma livre, e o endereço é só um palpite. **Memória anônima descartada volta zerada.** `ler` de endereço inválido devolve `EFAULT`, sem derrubar o processo. A página é a do sistema, e não os 16 KB do macOS |
| `espera` | `esperar`, `acordar`, `acordar_todas` | A comparação e o começo da espera são um passo só: um `acordar` entre os dois não se perde. O prazo é relativo e não corre com o computador dormindo. Pode acordar sem motivo, e quem chama confere |
| `threads` | criar, esperar o fim, destacar, `pilha`, nome, `sinalizar`, chaves, `ao_bifurcar` | `pilha` devolve a base e o tamanho reais da thread, também na principal. A chave é menor que `CHAVES`, e o destrutor dela roda no fim da thread. O nome aceita ao menos os 15 bytes do Android |
| `sinais` | `tratar`, `mudar_mascara`, `levantar` | A máscara é um inteiro de 64 bits com os números do Android. `Recebido` é uma cópia dos registradores da thread interrompida: mudá-la não muda a volta. Hoje ela tem a forma do arm64, e a de x86_64 é da L0.3 |
| `processo` | número, usuário, fim, limites, consumo, `aleatorios`, `cpu_tem`, prioridade, `enviar_sinal` | `aleatorios` vem do gerador do sistema e não falha. `terminar_ja` não roda nada do `atexit`. `cpu_tem` só diz sim ao que confirmou |
| `tempo` | `relogio`, `dormir`, `monotonico_ns` | O relógio monotônico **para** com o computador dormindo, e o `BOOTTIME` não. `dormir` interrompida diz quanto faltou |
| `arquivos`, `fluxos` | todas as que recebem descritor ou caminho | O caminho é o do Android, traduzido pela fachada, que é comum. `Estado`, `Volume` e `Entrada` são do Android. Apagar e renomear funcionam com o arquivo aberto |
| `direto` | a lista de funções | Só entra a função com a mesma ABI e o mesmo resultado do bionic. A que não está na lista faz a biblioteca do app não carregar, com o nome dela |

### Eventos e imagem

| Área | Por sistema | O que promete |
|---|---|---|
| `fila` | `Fila` inteira | Um descritor observado pronto aparece em toda espera, até ser lido. `acordar` de outra thread encerra a espera em curso ou a próxima, e vários antes dela contam como um. Prazo 0 não espera, e -1 espera sem fim. `esperar_o_quadro` não tem a folga dos temporizadores comuns: o teste pede menos de 1 ms de atraso. `observar_fim` de um processo que já terminou é erro |
| `quadros` | `Temporizador`: `novo`, `descritor`, `armar(espera_ns, preciso)`, `consumir` | O descritor fica pronto uma vez por `armar`. Armar de novo troca o prazo. O ritmo, as batidas e a janela coberta são comuns |
| `descritores` | `Descritor`, `numero`, `duplicar`, `fechar` | O dono fecha uma vez, no fim. A cópia não passa para outro programa |
| `entrada` | `par` | Dois canais que preservam o limite de cada mensagem e não passam para outro programa |
| `imagem` | `reservar`, `trocar`, `proteger`, `gravar_codigo`, `soltar` | A reserva é contínua e em múltiplos de 16 KB, também onde a página é de 4 KB. Nenhuma página fica gravável e executável para a mesma thread. `proteger` recusa um trecho de código. Depois de `gravar_codigo`, o processador vê o código novo |
| `constantes` | `tabelas`, `niveis`, `opcoes_fixas`, `opcao_sem_equivalente`, os textos de erro | O número sem par no sistema é recusado, e nunca passado adiante como está |

### Libc de fachada e rede

| Área | Por sistema | O que promete |
|---|---|---|
| `exportacoes_da_libc` | macOS e Linux: `posix.rs`, com atributos estendidos e ambiente em cada um. **Windows: não existe** | A tradução do caminho, a recusa e o dono são comuns e ficam em `fachada`. As funções em C só servem às imagens que ligam `glue/libc/repasse.c`. No Windows, quem chega ao `host` é o loader, pelos shims |
| `exportacoes_da_rede` | A mesma divisão | `rede::Regras` decide, e é comum. A recusa tem o erro do Android |
| `rede` | `acompanhar`, `enderecos`, `todos_os_enderecos`, `interface_local` | `acompanhar` chama uma vez logo no começo, com ou sem rede, e a cada mudança. Se não consegue acompanhar, falha: não diz que não há rede |
| `rede/conexoes` | `sockets`, `identidade`, `endereco_local`, `desligar` | A identidade é a do socket, e não a do número, que é reutilizado. Quem espera nele acorda |

### Abertura do app e integração

| Área | Por sistema | O que promete |
|---|---|---|
| `lancamento` | a entrada padrão, o arquivo da biblioteca, o ambiente do motor das páginas | **A ordem é comum**: travar a Instalação, certificados, cofre, idioma, acompanhante, ambiente e, por último, o sandbox |
| `sandbox` | `aplicar` | Vale até o fim do processo e para os filhos. **Se falha, o app não abre**, em sistema nenhum |
| `cofre` | `criar`, `ler` | A chave fica no cofre do usuário. Se falha, o app abre, e quem usa o cofre recebe o motivo |
| `certificados` | `ler` a confiança do sistema | Quem não responde não abre o app: a lista vazia seria "não confio em ninguém" |
| `acompanhante`, `aviso`, `navegador` | criar e observar o processo, mostrar, abrir o endereço, ler o endereço | O acompanhante termina com o app. O endereço recusado diz por quê |
| `biblioteca` | `funcao`, `arquivo_de` | A biblioteca do hospedeiro fica carregada até o fim. O erro tem o texto do carregador do sistema |
| `fuso`, `idioma`, `fontes` | `Regras`, `acompanhar`; o programa das preferências; `fonte_do_sistema`, `fonte_de_nome` | A zona tem o nome do IANA. "Não há fonte" só depois de procurar |
| `hospedeiro` | a `Implementacao`, que já é uma por sistema | Sem mudança |

## O processador

Fora do arm64, os shims e o loader param em instruções e tipos do arm64: `variadicas`, `saltos`, `matematica` e `numeros` nos shims, e `libdl`, `jni` e `trampolim` no loader. Cada um ganha `arm64.rs`, com o código de hoje, e `x86_64.rs`, que falha com o nome. Escrever o de x86_64 é da L0.3.

**Compilar em x86_64 não quer dizer que está certo.** Há arm64 em números e formatos que o compilador aceita: a tabela de `chamadas.rs`, a `va_list`, o `stat`, as opções de `open` e o `ucontext_t`. O que impede um sucesso falso é o loader, que só aceita ELF de arm64 e recusa os outros com o número da máquina (`crates/loader/src/elf.rs`). Essa recusa fica até a L0.3 conferir essa lista.

## A conferência

`scripts/conferir-outros-sistemas` roda o `cargo check` do `host`, dos `shims`, do `loader` e do `nativo` nos dois alvos, com 2 núcleos, e entra na verificação rápida. Ela não compila os testes nem executa nada: diz que o Mac não quebrou a compilação dos outros, e só isso.

O rustc precisa da biblioteca padrão de cada alvo, 56 MB em dois arquivos de `static.rust-lang.org`. Eles entram no `fontes.json` com o SHA-256, e o script monta a pasta em `saida/`. Nada muda no Rust instalado, e nada disso vai para o produto.

## A ordem

Quatro mudanças, em commits próprios. A 1 e a 2 vão numa integração só, e as outras se juntam à de outra frente que estiver pronta: a fila da verificação completa é o que mais atrasa.

1. `falta`, `sistema` (menos arquivos e fluxos), `imagem` e `constantes`.
2. `descritores`, `fila`, `quadros`, `entrada` e `fuso`.
3. `arquivos`, `fluxos`, a libc de fachada e a rede, depois de entrar em `main` a mudança pendente das variáveis de ambiente.
4. A abertura do app, os shims, o loader e a conferência. `lib.rs`, `hospedeiro/paginas.rs` e `exportacoes_dos_quadros.rs` têm mudança pendente em outra frente: só recebem o necessário, depois dela.

Mover e mudar não vão no mesmo commit: o que só muda de arquivo pode ser conferido com `git diff --color-moved`.

## Considered Options

- **Um arquivo por sistema, com `posix.rs` onde há o que dividir (escolhida).**
- **Um arquivo por sistema, sem `posix.rs`:** recusada. O Linux nasceria com uma cópia de quase todo o `arquivos.rs` e da libc de fachada, e cada correção teria de ser feita duas vezes.
- **`#[cfg]` dentro das funções:** recusada. É o que há hoje em 16 arquivos, e foi assim que três ramos passaram a fingir sucesso.
- **Uma `trait` por área:** recusada. Só há uma implementação por processo, e a janela, que tem duas, já usa uma.
- **Um crate por sistema:** recusada. A parte comum e a do sistema se chamam nos dois sentidos, e a G7 já é conferida pelo caminho `crates/host`.
- **Uma biblioteca que abstrai o sistema:** recusada. Ela promete o seu próprio comportamento, e o que os shims precisam é o do bionic.

## Consequences

- Função nova de sistema no `host` entra nos três arquivos, nem que seja falhando com o nome.
- Procurar `falta` em `linux.rs` e `windows.rs` dá a lista do que falta em cada um.
- Os testes do `host` ainda não compilam nos outros alvos: 187 erros no Linux e 576 no Windows, contando os de fora dos testes. Cada área os acerta quando ganha a sua implementação.
- O histórico das linhas movidas se lê com `git log --follow` e `git blame -C`.
