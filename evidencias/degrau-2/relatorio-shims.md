# Relatório da frente Shims, Degrau 2

Data: 2026-12-23. `main` em `f2a417d`.

Todos os 338 símbolos que o Orca Mobile exige de `libc`, `libm`, `liblog`, `libandroid` e `libjnigraphics` existem em `crates/shims`, com a ABI do Android. A cobertura é de 100%, contando a referência fraca e os dois símbolos que só o `hello-jni` pede (`setbuf` e `__read_chk`). O `hello-jni` passa nas 13 capacidades, compilado com as opções padrão do NDK.

**Verificação completa: verde**, no commit `e2e5d8d` ([`passagem-2-verificacao-local.log`](passagem-2-verificacao-local.log)): 283 testes de scripts, os de Rust, C++ e Kotlin, os 71 casos da conformidade e a integração dos 3 Degraus concluídos. O teste do `hello-jni` não faz parte dela, porque o Degrau 2 não está concluído; rodei-o à parte, no mesmo código, sem janela e com a janela de teste.

## Metas e commits

| Meta | Resultado | Commit |
|---|---|---|
| D2.0 | A lista de símbolos do APK, por script | `6fa869a` |
| D2.4 | `libc` e `libm`, com teste por função; a conformidade com uma biblioteca do NDK, 71 casos | `1c750f3`, `e5a4d33`, `5e3cbc6` |
| D2.5, as funções variádicas da libc | A `va_list` do Android e a entrada variádica | `da0c612` |
| D2.6, `liblog`, `libandroid` e `libjnigraphics` | Log, assets e bitmaps pela cola; `ANativeWindow` falha com o nome no log | `1c750f3`, `9fdd242`, `4337faf` |
| D2.7 | Cinco números de `syscall`, com a tabela no arquivo do Degrau | `2be60cf`, `1c750f3` |

## O que mais entrou, a pedido do coordenador

- **Cores (`8881b3e`):** o Skia e a janela passaram de BGRA para RGBA. O vermelho e o azul saíam trocados no que uma biblioteca escrevia num `Bitmap` e no que o Java copiava dele. A resposta ao usuário mudou no máximo 4,8% ([medição](cores-em-rgba-medicao.txt); limite de 10%). A medição é do código de antes do rebase sobre o Degrau 3; não a repeti depois.
- **Cmd (`e8f70b2`):** soltar o Cmd não vira mais clique de uma tecla que desceu sem ele. A regra respeita os atalhos Cmd+A, C, V e X do Degrau 3, que o app recebe como Ctrl, e não solta mais um Shift que continua apertado.
- **`SurfaceView` (`e2a4221`, `e2e5d8d`):** um app que usa um não morre mais. A área fica vazia, com o erro no log.
- **Testes intermitentes do crate `shims` (`a1aacfa`):** três corrigidos.
- **"Paste" cortado:** a causa está em duas contas do framework do Android 16. Registrado, sem correção.

## Decisões

- **[ADR 0019](../../docs/adr/0019-shims-de-bionic-em-duas-camadas.md), proposto, à espera de aceitação:** as primitivas ficam no `host`, e o comportamento do Android, nos shims.
- **ADRs 0014 e 0015:** correções de fato já autorizadas pelo coordenador.
- **Funções `_chk`:** só `__read_chk` por enquanto. A `libc` do NDK na API 24 tem 41 dessas; as outras 31 que faltam entram quando um app pedir, com teste e caso de conformidade.

## Limites que os próximos Degraus precisam saber

- `popen` falha: o Runtime não executa processo filho.
- `sigaction` recusa os sinais que o ART trata (4, 5, 6, 7, 8 e 11).
- As funções de `ANativeWindow` falham, com o nome no log. As marcas de `ATrace` não fazem nada.
- `pthread_setname_np` só troca o nome da própria thread.
- O que o app registra com `atexit` roda no `exit` do processo do Runtime.
- `chdir("/")` é recusado pela fachada (ADR 0012); no Android funciona.
- `syscall`, `ioctl`, `prctl` e `fcntl` fora do que o Orca Mobile usa falham, com uma linha no log.

## O que não foi verificado

- **Nenhum valor esperado foi medido num Android.** Eles vêm do código do bionic e da documentação.
- **`SurfaceView` no Orca Mobile:** o DEX cita a classe e traz o CameraX, que pode usá-la. Se o app chega a criar um é pergunta do Degrau 5.
- **Leituras que a fachada recusa:** as bibliotecas citam `/proc/cpuinfo`, `/proc/self/statm`, `/proc/self/smaps`, `/proc/self/fd/1` e `2`, e `/sys/devices/system/cpu/*`. Não conferi o que cada uma faz quando a leitura falha.
- **O antivírus como causa do teste da data de acesso:** o mecanismo foi reproduzido; o processo que lia o arquivo não foi identificado.

## Propostas para arquivos do coordenador

- **`scripts/guardrails.py`:** o tipo `cpp` não inclui `.c`. As fontes em C da conformidade e do loader ficam sem conferência de formato.
- **ADR 0012:** registrar `chdir("/")` como diferença conhecida ou aceitá-lo.
- **`docs/roadmap/degrau-2-biblioteca-nativa.md`:** a parte dos shims está escrita. Não declarei o Degrau concluído.
- **`docs/roadmap/degrau-1-app-kotlin-em-janela.md`:** mudei uma linha da tabela de nativos, que um teste confere: `SurfaceControl` ganhou `nativeSetWindowCrop`, e os que falham de propósito passaram de 113 para 112.
