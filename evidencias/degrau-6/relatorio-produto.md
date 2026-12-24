# Frente Produto: relatório

## Metas e commits

| Meta | Estado | Commit |
|---|---|---|
| Parte 1: `preparar-arvore`, trava de trabalho pesado, `integrar` | em `main`, verificação completa verde | `76916ab`, `8d6c55d`, evidência em `8f52487` |
| D2.9: App Sandbox e perfil próprio comparados, portão P3 | completa: `hello-kotlin`, `hello-jni` (12 capacidades), `rn-template` e CEF | `4f9c6fe`, `5038a96` |
| D6.7: Atualização manual | feita, com as bibliotecas nativas na troca; falta o pareamento (D6.3) | `84f9344` |
| D6.8: sandbox ligado | feita com o `hello-kotlin`, o `hello-jni` e o `rn-template`; falta com o WebView no app | `84f9344` |
| D6.9: Lançador | feita com o `hello-kotlin`; falta ver o do Orca no Finder e no Dock | `84f9344`, `f12a1b5` |
| D6.11: remoção completa | feita | `84f9344` |
| D5.5: cofre de chaves do Android | serviço `keystore2` sobre o Keychain, com as chamadas do `expo-secure-store`; falta ver o módulo no Orca Mobile | `52305b7`, `79504fb`, `ad14f48`; ajustes da frente Rede em `17c9fc2` e `2ed44da` |
| `preparar-arvore` clona as caches do Gradle e do npm | feito | `7821c89` |
| A verificação percebe que o Mac dormiu | feita e testada com sono simulado; falta um sono de verdade | commit anterior ao deste relatório |
| Patch `art/0055` e árvore do AOSP por projeto | feitos, e provados no build do ART | `51b32c1` |

Última verificação completa em `main`: a de `2ed44da`, verde, com 323 testes de scripts e 3 Degraus ([log](pilha-unica-verificacao-local.log)). Ela não inclui a detecção do sono, que entra na integração seguinte.

## Árvore nova do zero

- `scripts/preparar-arvore`: 178 s numa árvore vazia; 93 s para refazer com um projeto mudado.
- Disco: 69,5 GB livres antes e 44,5 GB depois da primeira verificação inteira, com as outras frentes também gravando. Na minha árvore: 3,7 GB do ART, 0,6 GB do cargo, 0,3 GB do Gradle, 0,2 GB do pacote e 2,3 GB de `fontes/`, que é clone e quase não ocupa a mais.
- Verificação completa com tudo por compilar: 88 min de relógio, uns 30 deles esperando a trava. Com o build pronto: 5 min (259 testes de scripts em 151 s).

## Decisões tomadas

- **Lançador fino em C** (ADR 0027, proposto): só o executável e um `Info.plist` constante entram na assinatura. Nome, ícone e caminhos ficam em recursos postos depois, e a identidade não muda na atualização, então a credencial do app continua legível.
- **Troca atômica** (ADR 0028, proposto): a atualização vale a partir de um único `rename`. Se o processo cair antes dele, vale a versão antiga; se cair depois, a próxima abertura conclui a troca.
- **Perfil próprio de sandbox** (ADR 0029, aceito pelo dono do projeto no portão P3).
- **Keychain:** sob o perfil, o chaveiro de login só funciona com o arquivo inteiro exposto. O Lançador lê a chave mestra antes do perfil, e o app nunca chama o Keychain. Num chaveiro de teste, ler a chave leva de 1 a 3 ms, e criá-la, uma vez por Instalação, uns 170 ms.
- **Cofre de chaves** (ADR 0030, proposto): chave mestra por Instalação no Keychain, lida pelo Lançador antes do sandbox; as do app são derivadas dela no processo, e nenhum segredo vai para o disco. O Keychain trancado vira erro com motivo, e não falta de chave, porque o `expo-secure-store` apaga o valor de uma chave que falta.
- **Árvore de fontes do AOSP por projeto:** trocar um patch refaz só o que depende dele. Na primeira vez no build de verdade, quatro patches novos em três projetos deram 130 passos do Ninja, e não o ART inteiro.
- **`executar-art` sem a trava pesada:** uma VM não passa de 2 núcleos, e a espera pela trava vencia o prazo dos testes.
- **Exceção à libc de fachada no Lançador** (ADR 0027, decidida pelo coordenador): ele importa só `dlopen` e `dlerror` da libc do sistema, para carregar a `libhost`. O teste falha com qualquer desvio, e o ADR 0012 não mudou.
- **Fotos dos roteiros dos Degraus 1 e 3 nos dados do app:** em vez de abrir uma pasta a mais no sandbox para os testes.
- **Patch `art/0055`:** a VM não terminava com o SIGQUIT ignorado, que todo programa iniciado com `&` num script herda. O `instalar` ficava preso no desenho do ícone.

## O que deu errado

- **Uma verificação da base falhou por corrida em um teste do Degrau 1** (`test_thread_de_interface_parada`): o pedido de fechar chegava antes de a thread parar. O Degrau 1 corrigiu na árvore dele.
- **Outra falhou por erro meu:** lancei a fila com `nohup … &`, o SIGQUIT chegou ignorado e as VMs não terminaram. Foram 30 min perdidos, com `main` intacto. O patch `art/0055` corrige a causa.

- **Duas verificações da Parte 3 não chegaram ao fim ou falharam:** uma foi morta às 21h50 de 22/12, junto com tudo o que rodava. A outra reprovou o `teste_libc_de_fachada`, com razão, e levou à exceção acima.

- **A primeira versão do cofre tinha sete defeitos, achados na revisão do coordenador.** O pior: a pasta HOME já estava trocada quando o Lançador procurava o Keychain, e o do usuário não seria achado. Os testes não viam, porque usam um chaveiro por caminho. Os sete foram corrigidos, e o teste novo falha se a ordem voltar.

- **O chaveiro dos meus testes trancava em 5 minutos, ou com o Mac dormindo,** e o comando seguinte do `security` abriria um diálogo. A frente Rede corrigiu em `2ed44da`: ele nasce sem tranca, e um chaveiro trancado faz o teste falhar antes do comando.

- **Possível diálogo na tela, às 9h34 de 23/12:** um `security show-keychain-info` meu, de diagnóstico, com um chaveiro de teste trancado, pode ter mostrado um pedido de senha por uns 2 segundos. O log do macOS não registra nenhum. O comando não está em nenhum teste.

- **O Mac dormiu no meio de uma verificação,** das 15h07 às 15h26 de 23/12, e as falhas não diziam se eram reais. Agora ela diz quanto ele dormiu e o que estava rodando, e repete uma vez o teste que atravessou o sono.

## Não verificado

- Abrir o Lançador pelo Finder, pelo Dock ou por `open`: tomaria o foco. Os testes chamam o executável.
- O cofre com o chaveiro do usuário, e o aviso na tela quando o Keychain recusa a chave. Os testes usam um chaveiro próprio, para não abrir diálogo; essa prova fica para a conferência do coordenador.
- O `expo-secure-store` no Orca Mobile aberto pelo Lançador: os testes fazem as mesmas chamadas, a partir de um programa nosso.
- A repetição depois de um sono de verdade. No `cargo` a medida é por executável de testes, e no Gradle, do comando inteiro: ali a repetição não prova que o teste atravessou o sono.
- Developer ID e notarização (portão P5).
- As bibliotecas nativas próprias do Orca Mobile sob o sandbox: rodaram as do `hello-jni` e as 11 do `rn-template`. A troca de bibliotecas na atualização tem teste do Instalador, sem abrir o app.
- Outra versão do macOS. Os testes passaram em 26.7.4 e em 26.7.5.

## O que a próxima etapa precisa saber

- **Dono do projeto:** ADRs 0027, 0028 e 0030 esperam aceite. O perfil do ADR 0029, já aceito, passou a deixar escrever também em `cofre/`; o texto dele não mudou, e o registro está no 0030.
- **`apk-runtime executar` abre o app sob o sandbox**, pelo mesmo caminho do Lançador. O `executar` do pacote, dos testes, continua sem sandbox. Uma opção nova da VM precisa entrar nos dois; um teste do `host` compara.
- **Cofre só com o Lançador:** `apk-runtime executar` abre pelo Lançador da Instalação, quando ela tem um. Pelo `executar` do pacote, o app abre sem cofre, e usá-lo lança erro com o motivo.
- **Antes da primeira distribuição:** se uma versão do Runtime mudar o programa do Lançador, ou só o recompilar com outras ferramentas, o Keychain deixa de entregar a chave mestra, e as credenciais do app ficam ilegíveis. Falta a migração (ADRs 0027 e 0030).
- **`docs/guardrails.md`, G3, "Um trabalho pesado por vez":** pode passar de Revisão para Automática. Texto: "`limitado` e cada etapa do `./verificar` tomam a trava `trabalho-pesado.trava`, comum às árvores; `scripts/teste_trava.py` confere".
- **Teto de disco (G3):** é por árvore e conta clones inteiros. Com cinco árvores, não limita o total da máquina.
- O Spotlight indexa cada árvore nova; excluir `saida/` e `fontes/` dele é ajuste da máquina, e não fiz.
