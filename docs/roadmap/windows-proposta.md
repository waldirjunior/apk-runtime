# Proposta: Degraus do Windows

**Estado:** Proposta de 2026-12-24, revista no mesmo dia, para decisão do dono do projeto. Nada começou. · **Ordem:** em paralelo com o macOS, num PC com Windows e Linux, por decisão do dono do projeto no mesmo dia. Quem começa lá lê [continuar no Windows e no Linux](continuar-no-windows-e-linux.md)

O porquê de cada escolha está no [estudo](../pesquisa/windows.md). O formato e as regras são os do [roadmap](README.md), e a definição de concluído é a comum, em [`qualidade.md`](../qualidade.md).

## Objetivo

O Orca Mobile oficial, sem mudança, roda num PC com Windows 11 em x86_64 como app nativo: instala, abre em janela, pareia com o Orca desktop, abre um terminal e aceita digitação, dentro de um AppContainer, instalado sem administrador e assinado. Sem máquina virtual, sem imagem do Android, sem emulador.

## A sequência

```
W0 ─▶ PW1 ─▶ W1 ─▶ W2 ─▶ W3 ─▶ W4 ─▶ W6 ─▶ PW3
                          └──▶ W5 ───┘
```

| Degrau | App | Metas | Pronto quando |
|---|---|---|---|
| W0 | Um programa de teste | 7 | Os mecanismos do Windows que o ART pede estão provados, o lugar do CEF está escolhido, e o ART em ELF inicia num Linux x86_64 |
| W1 | O conjunto DEX do Degrau 0 | 7 | O ART roda no Windows com o interpretador e com o nterp |
| W2 | `hello-kotlin`, sem janela | 4 | O framework sobe, e a Activity chega ao `onResume` |
| W3 | `hello-kotlin` | 8 | Janela, toque, teclado com acento e redimensionamento, num app instalado |
| W4 | `hello-jni` e `rn-template` | 5 | As bibliotecas do APK e o React Native, com as medições |
| W5 | `hello-webview` | 5 | O CEF num processo próprio, com a página na janela do app isolado |
| W6 | Orca Mobile | 8 | Pareia, abre o terminal, instala, atualiza e remove, assinado |

São 44 metas. O roadmap do macOS tem 79, e boa parte delas não se repete: os serviços falsos, o framework e os testes já existem. Não dou prazo: o W0 é que diz o tamanho do W1. **As duas metas maiores do W0 são a W0.4 e a W0.5:** elas adiantam parte do W1, e não são sondas.

## Portões

| Portão | Quando | O que se decide |
|---|---|---|
| PW0 | Antes do W0 | **Decidido em 2026-12-24:** começar em paralelo, num PC do dono do projeto. A máquina alugada deixa de ser precisa. Falta o que está em [O que decidir](continuar-no-windows-e-linux.md#o-que-decidir-com-o-dono-do-projeto) |
| PW1 | Fim do W0 | Seguir, seguir só com o interpretador, ou parar. Os ADRs do caminho ELF e do CEF num processo próprio. A `d3dcompiler_47.dll` |
| PW2 | Fim do W4 | As medições: seguir ou otimizar antes do W6. O JIT |
| PW3 | Fim do W6 | Aceite e distribuição |

## W0: as provas

A ordem é do mais barato para o mais caro, e cada uma pode encerrar o assunto.

| Meta | Tamanho | Resultado | Verificação |
|---|---|---|---|
| W0.1 | Pequena | **O programa de teste**: os [oito itens](../pesquisa/windows.md#o-primeiro-experimento), por um executável nosso e pelo `bootstrap.exe` do CEF | Cada item diz sim ou não, três vezes seguidas, com o estado da pilha protegida no relatório. As 1.000 aberturas atravessam 10 reinicializações |
| W0.2 | Pequena | **O isolamento sem o CEF**: os mesmos itens dentro de um AppContainer, com janela, rede local e o socket para o próprio PC entregue pelo acompanhante, numa conta sem administrador | Tabela do que passa, do que é negado e do que pede administrador |
| W0.3 | Média | **O lugar do CEF**: o exemplo oficial fora do AppContainer, com a página mostrada na janela de um processo isolado, e o mesmo exemplo inteiro dentro dele | O que funciona em cada caso, com a sandbox da página conferida |
| W0.4 | **Grande** | **O loader e os shims em x86_64, no Linux do PC**, depois da W1.1: relocações, as compactas também, canário, convenção de chamada, saltos e contexto | A `libsodium` e a exceção C++ do APK passam pelo loader do produto. Os testes de unidade do loader em x86_64 |
| W0.5 | **Grande** | **O ART em ELF iniciado no Linux do PC**, com os jars do Java vindos do Mac: a thread atual fora do `fs` e do `gs` do sistema, e das 180 funções da libc, as que o `Ola.java` pede | A linha impressa e a saída 0. A lista das funções que ficaram sem atender |
| W0.6 | Média | As ferramentas: binários de Windows feitos no PC com a llvm-mingw, o exemplo do CEF pela interface C, e as licenças levantadas, com a `d3dcompiler_47.dll` à parte | Build repetível, e a lista de licenças para o dono do projeto |
| W0.7 | Pequena | A verificação no PC: um comando que roda lá o que não depende do macOS, e guarda a saída | O comando falha se um teste falhar, nos dois sistemas |

**Ordem:** W0.1 primeiro, sozinha. Depois W0.2, W0.3 e W0.6. A W0.4 e a W0.5 andam no Linux ao mesmo tempo, nessa ordem, e não esperam a W0.1: são também o começo do porte do Linux.

**Por que no Linux, e não neste Mac.** Lá o código x86_64 roda sem o Rosetta, e o registrador `gs` está livre, como o AOSP espera. O preço é o `host`: para Linux ele dá 160 erros em 19 arquivos, contra 6 em 1 para x86_64 no Mac ([medida](../../evidencias/linux/ponto-de-partida.txt)). O loader e os shims usam 11 desses arquivos. Por isso a W1.1 vem antes da W0.4. O que se faz ali é o porte do Linux, e não se perde. **O que as duas não provam para o Windows** está em [a hipótese, conferida](continuar-no-windows-e-linux.md#a-hipótese-conferida).

**Onde roda a W0.1.** No PC. **Só um PC com a pilha protegida dá o "sim"** ([que máquina responde o quê](../pesquisa/windows.md#que-máquina-responde-o-quê)).

**Critério de parada.** O porte para no PW1 se falhar, com o recuo da [tabela de riscos](../pesquisa/windows.md#6-os-riscos-em-ordem) falhando também, qualquer um destes:

1. retomar uma falha de memória;
2. tratar a pilha cheia na própria pilha;
3. ter o heap nos 4 GiB baixos em todas as 1.000 aberturas, ao longo das 10 reinicializações;
4. receber zerada a memória devolvida;
5. desviar retornos com a pilha protegida ligada;
6. achar a thread atual sem o `fs`.

## W1: o ART no Windows

| Meta | Resultado | Verificação |
|---|---|---|
| W1.1 | O `host` separado em parte comum e uma implementação por sistema, sem mudar o macOS | A verificação completa do macOS, igual; o `cargo check` do Windows sem erro na parte comum |
| W1.2 | Memória, com o `madvise` que zera, espera, threads, tempo e falhas no Windows | Os testes de `sistema`, `imagem` e `espera`, e o da matriz que nasce zerada, no PC |
| W1.3 | Arquivos e a tabela de descritores: arquivo, pipe, socket, evento, `poll` e `epoll` | Os testes da fachada e da fila de mensagens, no PC |
| W1.4 | O resto dos shims em x86_64, depois da W0.4: as variádicas, os números de `syscall` e as funções da libc que a W0.5 deixou, menos as de processo filho, que falham com o erro do Android | A conformidade dos shims inteira, em x86_64 |
| W1.5 | O que a W0.5 provou, no build do produto e no PC: o ART e o libcore em ELF, com o coletor de hoje (`MS`) | O `Ola.java`, no PC, por executável com e sem a pilha protegida |
| W1.6 | O conjunto DEX e o subconjunto do ART, no `switch` | As mesmas saídas do Degrau 0: 9 programas, 28 gtests e 90 run-tests |
| W1.7 | O mesmo com o nterp, e uma opção para voltar ao `switch` | As mesmas listas, nos dois modos |

W1.1 vem primeiro de todas, antes da W0.4: serve aos dois sistemas. Mexe no código que o Mac usa, e por isso é feita no Mac, onde a verificação completa roda, e combinada antes ([como não colidir](continuar-no-windows-e-linux.md#como-não-colidir-com-o-mac)). W1.2, W1.3 e W1.4 andam em paralelo. Os 90 run-tests lançam exceções de sobra: rodam com a pilha protegida ligada.

## W2: o framework sem janela

| Meta | Resultado | Verificação |
|---|---|---|
| W2.1 | O framework nativo em ELF: `libandroid_runtime`, `libhwui`, Skia em CPU e o que eles ligam | Build completo e a lista de símbolos sem falta |
| W2.2 | O pacote do Runtime para Windows, com os mesmos arquivos Java do macOS | O resumo de cada DEX igual ao do pacote do macOS |
| W2.3 | O `hello-kotlin` chega ao `onResume` sem janela | Os marcadores do Degrau B, no PC. A memória do processo entra em `docs/medicoes/`: é o primeiro sinal contra o orçamento |
| W2.4 | Relatório de queda próprio, com a pilha do Java e a do ELF | Uma queda provocada em cada camada, com os nomes certos |

## W3: a janela

| Meta | Resultado | Verificação |
|---|---|---|
| W3.1 | Janela, buffers e escala por monitor | A captura do `hello-kotlin`, em 100% e em 150% |
| W3.2 | Ritmo dos quadros, e a janela coberta ou minimizada | 60 quadros por segundo na animação do botão |
| W3.3 | Mouse, rolagem, tecla e texto: ABNT2, tecla morta, AltGr e emoji | O roteiro de texto do macOS, com as teclas do Windows |
| W3.4 | Área de transferência, tema, idioma, fuso e fontes de reserva | Um caso por serviço |
| W3.5 | Instalador e Lançador: o atalho por app e uma pasta por versão do Runtime | Numa conta sem administrador: instalar, abrir pelo menu Iniciar, atualizar, voltar e remover |
| W3.6 | O AppContainer e o Job Object | Um caso permitido e um negado por regra. Nenhum processo depois de fechar, o acompanhante incluído |
| W3.7 | O acompanhante, fora do isolamento: o socket para o próprio PC e o navegador | Um caso permitido e um negado por regra. Conectar sem ele é barrado pelo kernel. **Nada pede administrador** |
| W3.8 | O cofre com a DPAPI, aberto pelo Lançador antes do isolamento | O teste do cofre; outro app do Runtime não lê a chave |

W3.1 vem primeiro. Depois, W3.2 a W3.4 andam em paralelo com W3.5 a W3.8.

## W4: bibliotecas e React Native

| Meta | Resultado | Verificação |
|---|---|---|
| W4.1 | O `hello-jni` e o `rn-template` gerados também para `x86_64`: hoje os dois saem só para `arm64-v8a`. O `hello-jni` pelo SoLoader, sem a ponte JNI | Os marcadores do Degrau 2, e os do macOS sem mudança |
| W4.2 | As 31 bibliotecas do Orca Mobile em x86_64, com o `JNI_OnLoad` | O teste de hoje, no PC. A instrução `syscall` da biblioteca de QR tratada |
| W4.3 | O Instalador escolhe a ABI pela máquina e recusa app só com ARM64, com o motivo | Um APK de cada caso |
| W4.4 | O `rn-template` inteiro | O roteiro do Degrau 3 |
| W4.5 | Medições: memória, abertura, CPU parada e quadros | `docs/medicoes/`, contra o orçamento do plano. Entrada do PW2 |

## W5: o WebView

| Meta | Resultado | Verificação |
|---|---|---|
| W5.1 | O motor num processo próprio, fora do AppContainer, criado pelo acompanhante, com um protocolo fechado com o app | O teste da página, no PC. O motor recusa o que não é do protocolo |
| W5.2 | A textura da página na janela do app, entre processos, atrás das Views | A captura do `hello-webview` |
| W5.3 | A sandbox do Chromium nas páginas | O teste da sandbox: a página não lê arquivo nem abre conexão |
| W5.4 | Teclado, rolagem, seleção e área de transferência na página | O roteiro do Degrau 4 |
| W5.5 | Memória e quadros com um processo a mais | As medidas do Degrau 4, contra o orçamento |

Vale para a opção A do [estudo](../pesquisa/windows.md#o-cef-e-o-appcontainer). Se a W0.3 escolher outra, este Degrau é refeito. Pode começar quando a W3.1 terminar.

## W6: o Orca Mobile

| Meta | Resultado | Verificação |
|---|---|---|
| W6.1 | Rede: TLS com as raízes do Windows, WebSocket, queda e volta | O `hello-rede` e o teste da rede |
| W6.2 | O Orca desktop alcançado no mesmo PC, pelo acompanhante, e na rede local | Pareamento pelo `localhost`, pelo endereço de rede do próprio PC e por outra máquina |
| W6.3 | A tela inicial do Orca Mobile | O roteiro do Degrau 5 |
| W6.4 | Pareamento, terminal, digitação e redimensionamento | O roteiro do Degrau 6 |
| W6.5 | Diagnóstico para suporte: log e relatório de queda, sem dado do usuário | Queda provocada; revisão do que o relatório leva |
| W6.6 | Instalador do Runtime e do Lançador, assinados, com os arquivos ELF conferidos antes de carregar | Um arquivo trocado é recusado. Instala num PC limpo |
| W6.7 | Atualização e remoção completas | O teste do Instalador |
| W6.8 | Medições finais | O orçamento do plano, e as mesmas medidas do macOS |

## O que pode começar antes

O dono do projeto abriu os dois sistemas em 2026-12-24, sem esperar o portão P6. O G7 continua a valer no que diz: Windows e Linux não fazem parte da Primeira entrega.

- **Já, sem combinar nada:** a W0.1, no Windows, e a L0.1, no Linux.
- **Assim que combinada:** a W1.1, com as outras frentes paradas nesses arquivos.
- **Depois da W1.1:** a parte Linux do `host`, a W0.4 e a W0.5.
- **O resto do Windows espera o "sim" da W0.1.**

## Frentes em paralelo

| Frente | Metas | Depende de |
|---|---|---|
| Sistema | W0.1, W0.2, W1.1 a W1.3, W3.5 a W3.8, W6.1 e W6.2 | PC |
| ART e loader | W0.4, W0.5, W1.4 a W1.7, W2, W4 | W1.1; a partir da W1.4, também W0.1 e W1.2 |
| Janela e páginas | W0.3, W0.6, W3.1 a W3.4, W5 | W0.1; depois, W2.3 |

O PC compila e testa o que é dele, um trabalho pesado por vez, como o Mac. Os arquivos Java e DEX continuam a sair do build do Mac.

## Fora do escopo

- Tradução de ARM64, e apps só com ARM64 em x86_64.
- Runtime nativo para Windows em ARM.
- JIT e AOT antes do PW2.
- O desenho pela placa de vídeo, a não ser que a W4.5 peça.
- Áudio, câmera, leitura de QR e notificações push, como na Primeira entrega.
- Windows 10.

## Guardrails dos Degraus

- Nada é copiado dos projetos da lista do G1, nem dos citados no estudo. A origem de cada ideia é declarada.
- **O macOS não regride:** a verificação completa dele roda em toda meta.
- O PC trabalha num branch e abre um pull request. Ele só entra em `main` depois da verificação completa num Mac.
- Nenhuma chamada ao Windows fora do `host` e do motor das páginas. A verificação do G7 passa a ver também `glue/`, programa executado e nome de arquivo do sistema.
- Um pedido de memória baixa que não cabe falha com mensagem, e nunca sobe dos 4 GiB.
- Nada da instalação nem do uso pede administrador.
- Todo teste do ART diz no relatório se a pilha protegida estava ligada.

## Riscos e saída

Os riscos, em ordem e com o experimento de cada um, estão no [estudo](../pesquisa/windows.md#6-os-riscos-em-ordem).

## O Linux depois

| O Linux aproveita | O que falta |
|---|---|
| Os binários ELF do ART e do framework, o loader, os shims e os testes em x86_64 | A thread atual volta ao `gs` do AOSP: é uma opção do build |
| A W1.1 | A implementação do Linux: `epoll`, `futex` e memória, quase diretos |
| O contrato da janela, do cofre e do Lançador | Wayland e X11, Secret Service, e a sandbox com namespaces e seccomp |
| O motor das páginas | O pacote `linux64` do CEF |

Seriam por volta de 15 metas, sem um risco que possa matar o porte. Estimativa, sem inventário.
