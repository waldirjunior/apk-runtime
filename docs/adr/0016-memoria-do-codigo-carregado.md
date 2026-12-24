---
status: accepted
---

# O código das bibliotecas do APK em uma reserva MAP_JIT, com `allow-jit` como única exceção do hardened runtime

O loader (`crates/loader`) monta cada biblioteca do APK numa reserva de memória `MAP_JIT` só, do tamanho da imagem, no endereço que o kernel escolhe; os segmentos de dados entram por cima dela com `MAP_FIXED`. O hardened runtime precisa de uma exceção só para isso, `com.apple.security.cs.allow-jit`, e é ela que vai para a notarização. Aceito pelo dono do projeto em 2026-12-23, no fechamento do Degrau 2.

## O que o experimento mostrou

Fatos conferidos neste MacBook (M4, macOS 26.7.4), com um programa em C assinado com `codesign -s - --options runtime`:

| Operação | Sem exceção | `allow-jit` | `allow-jit` e `allow-unsigned-executable-memory` |
|---|---|---|---|
| `mmap` com `MAP_JIT`, sem endereço | recusa (`EINVAL`) | aceita, e o código executa | igual |
| `mmap` com `MAP_JIT` e `MAP_FIXED` | recusa | recusa (`EINVAL`) | recusa |
| `mmap` de dados com `MAP_FIXED` por cima de `MAP_JIT` | não se aplica | aceita | igual |
| `mprotect` numa página `MAP_JIT` | não se aplica | recusa (`EACCES`) | recusa |
| `mmap` executável do arquivo da biblioteca | recusa (`EPERM`) | recusa | recusa |

A segunda exceção não acrescentou nada, e fica fora. O teste `crates/loader/tests/hardened_runtime.rs` repete a prova com o carregador de verdade: assinado com as permissões do pacote, o programa carrega uma `.so` do NDK com relocação e a executa; assinado sem elas, falha ao reservar a memória.

## Como funciona

- `crates/host/src/imagem.rs` é a única parte que conhece o sistema: a reserva, a troca de um trecho por dados ou por páginas sem acesso, a proteção para leitura, a gravação de código e os bytes aleatórios. Windows e Linux são outra implementação da mesma interface.
- Escrever e executar nunca valem ao mesmo tempo. A permissão de escrita do `MAP_JIT` é por thread no Apple Silicon e só fica aberta durante a cópia do código; os dados nunca são executáveis.
- As instruções são adaptadas antes da cópia, com o código ainda num vetor comum. Hoje a adaptação é uma: o canário de pilha. O NDK o lê por `mrs xN, tpidr_el0`, registrador que no macOS é do kernel, e a leitura vira um `adrp` da página que o loader põe no fim da imagem, só para leitura, com o canário na posição que o bionic usa.
- Biblioteca alinhada a menos de 16 KB, com relocação no código, com segmento gravável e executável, com armazenamento por thread do ELF ou com relocação fora das que o Orca Mobile usa é recusada com o motivo.
- `compilacao/pacote/permissoes.plist` tem as permissões do pacote. A segunda delas, `disable-library-validation`, é só da assinatura local: com assinatura ad hoc, o executável e as bibliotecas do pacote não têm equipe em comum para o sistema conferir. Com o certificado do produto ela sai.

## Considered Options

- **Reserva `MAP_JIT` única com dados por cima (escolhida).** A reserva é uma chamada só: nenhuma outra thread ocupa um pedaço dela no meio.
- **Reserva sem acesso, com um buraco aberto para o `MAP_JIT` no endereço de dica:** também funciona, mas entre abrir o buraco e ocupá-lo outra thread pode ficar com ele.
- **`mprotect` de memória comum para executável**, com `allow-unsigned-executable-memory`: recusada. É a exceção que a Apple pede para evitar, e não é preciso.
- **Executar direto do arquivo mapeado:** o macOS não executa página de arquivo sem assinatura da Apple.

## Consequences

- O código das bibliotecas é memória privada do processo, que o sistema não descarta nem relê do arquivo. As 31 bibliotecas do Orca Mobile somam 29 MB. O custo entra na medição do Degrau 3.
- O canário é do processo, e não da thread. No bionic todas as threads recebem o mesmo valor, e a proteção é a mesma.
- Código que leia `tpidr_el0` para outra coisa veria a página do canário, só para leitura. As 19.330 leituras das 30 bibliotecas do Orca Mobile que o fazem são todas do canário.
