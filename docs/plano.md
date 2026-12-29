# Plano: Runtime nativo por app, Primeira entrega com o Orca Mobile no macOS

Confirmado pelo dono do projeto em 2026-12-18 e ajustado no mesmo dia para desenvolvimento todo local (ver a seção "Mudança de direção" em `decisoes.md`). Vocabulário em [`GLOSSARY.md`](../GLOSSARY.md), decisões de arquitetura em [`adr/`](adr/), respostas das três rodadas em `decisoes.md`. O detalhamento de cada Degrau, com metas, testes, guardrails e definição de concluído, está em [`roadmap/`](roadmap/README.md).

## 1. Objetivo

O APK do Orca Mobile (`android-v0.0.78`) roda no MacBook como app nativo: abre, pareia com o Orca desktop colando o código, abre uma sessão de terminal, aceita digitação e redimensionamento de janela. Sem máquina virtual, sem imagem do Android, sem emulador. Áudio e notificações push ficam fora.

## 2. Premissas e como cada uma é cobrada

| Premissa | Critério no plano |
|---|---|
| Não deixar o MacBook lento | Orçamento medido a partir do Degrau 3 (seção 5). Com o app fechado, nenhum processo do Runtime fica vivo. O desenvolvimento também obedece: builds com núcleos limitados e prioridade baixa, um trabalho pesado por vez, teto de 40 GB de disco. |
| Instalação isolada, com Atualização manual | Uma Instalação por app, com APK e dados separados; atualização por um APK novo fornecido pelo usuário (seção 6). |
| Evolução para Windows e Linux | Tudo que depende do sistema fica atrás de uma camada de hospedeiro, e uma verificação automática barra chamada ao sistema fora dela. Serviços falsos, loader e shims são escritos sem depender do macOS. |
| Primeiro APK é o Orca | O Orca Mobile é o App âncora e o último app da Escada. Nenhum outro app define escopo. |

## 3. Arquitetura

| Peça | De onde vem | Feito em |
|---|---|---|
| Execução do Java | ART do Android 16 portado para macOS arm64, a partir de `tiann/art-darwin` | C++ (AOSP) |
| Framework | `framework.jar` e libcore reais do Android 16, de pacote pré-compilado cuja origem é decidida na preparação | sem alteração, salvo a fila de mensagens, que sai da montagem sem o rastreamento ([registro](../patches/frameworks/rastreamento-fora-da-fila-de-mensagens.md)) |
| Serviços de sistema | Serviços falsos no mesmo processo, no lugar do `system_server` | Java/Kotlin |
| Bibliotecas nativas do APK | Loader ELF próprio + shims de bionic/NDK sobre a libc do hospedeiro + arquivos de fachada em `/system/lib64`, a partir de `aglose/apksim` | Rust |
| Desenho | Código de desenho do framework com Skia em CPU, apresentado em janela nativa | C++ (cola) + Rust |
| WebView | Provider próprio de `android.webkit` sobre o CEF, composto por GPU | Java/Kotlin + Rust |
| Camada de hospedeiro | Janela, entrada, área de transferência, cofre de credenciais, sandbox, memória executável | Rust |
| Lançador e Instalação | App fino por APK + comando de instalar e atualizar | Rust |

O projeto é aberto, sob a MPL-2.0, e sem intenção de venda ([ADR 0048](adr/0048-projeto-aberto-sob-a-mpl.md)). Código de terceiros: só Apache-2.0, BSD e MIT. Nenhum código de ATL, WineDroid, Waydroid, Anzu ou `bionic_translation`.

## 4. Escada

Uma trilha só, em sequência, toda neste MacBook. Cada Degrau tem prazo de 3 a 4 semanas e para se passar do dobro; o Degrau 0 foi revisto para 12 semanas no portão P2.

| Degrau | App | Pronto quando |
|---|---|---|
| Preparação | nenhum | Git local, ferramentas, verificação local e origem do framework Android decididos. |
| 0 | Um conjunto DEX de teste | O ART do Android 16, compilado para macOS arm64, executa o conjunto em interpretador. |
| B | App Kotlin mínimo, sem janela | O `framework.jar` sobe sobre o ART do macOS, os serviços falsos registram e o app executa `Application.onCreate` e o ciclo de vida da Activity. |
| 1 | App Kotlin mínimo | Instalado por comando, abre em janela nativa do macOS, desenha com Skia em CPU, responde a clique, teclado e redimensionamento. |
| 2 | App com biblioteca JNI carregada pelo SoLoader | A biblioteca carrega pelo loader ELF com os shims e a fachada de `/system/lib64`. Teste de App Sandbox feito e resultado registrado. |
| 3 | Template React Native 0.88 New Architecture | Primeira tela, toque e digitação. Medições da seção 5 feitas. Decisão de seguir ou parar. |
| 4 (pode andar junto com 2 e 3) | App mínimo de WebView | Página servida por interceptação de `https`, com `addWebMessageListener` e `addDocumentStartJavaScript`, composta por GPU na janela. |
| 5 | Orca Mobile | Chega à tela inicial: módulos Expo, inicialização do Firebase, `expo-secure-store` sobre o Keychain. |
| 6 | Orca Mobile | Pareia por colar, conecta, abre terminal, digita e redimensiona. Atualização manual funcionando. Sandbox ligado. Lançador assinado. |

Estimativa de calendário: 7 a 10 meses (eram 5 a 8 antes do inventário do porte do ART). É estimativa, não compromisso; o Degrau 0 decide a primeira metade.

Um Degrau só é dado por concluído com a verificação local verde (testes unitários, teste de integração com log e captura de tela) e, depois, a conferência do dono do projeto.

## 5. Orçamento de desempenho

Metas medidas neste MacBook M4 de 16 GB a partir do Degrau 3. Os números são meus e partem de uma única medição pública do apksim (cerca de 0,5 GB com um app aberto); ainda não há medição própria.

| Medida | Meta | Se não bater |
|---|---|---|
| Memória, somando o app e os auxiliares do CEF, com um terminal aberto | até 700 MB | Vira trabalho obrigatório antes do Degrau 5 |
| CPU com o app aberto e parado na tela inicial, com a janela à vista, somando os processos do app | até 25 milhões de instruções por segundo | Idem |
| Abertura a frio até a primeira tela | até 3 s | Imagem de boot AOT vira Degrau próprio antes do Degrau 5 |
| Fluidez em rolagem e animação | 60 quadros por segundo | Achar de onde vêm os quadros que faltam. O plano era Skia sobre Metal, e a [medição](pesquisa/desempenho-do-java.md#os-quadros-que-faltam) mostrou que o desenho não é o gargalo |
| Processos com o app fechado | zero | Não entrega |

**Por que instruções, e não porcentagem.** A meta era ficar abaixo de 1% de um núcleo, e o dono do projeto a trocou em 2026-12-24, no portão P4. A porcentagem mede a frequência do processador tanto quanto o app: com a máquina quieta, o macOS o põe num núcleo devagar, e o mesmo trabalho aparece como mais CPU. O Orca Mobile parado deu de 0,8% a 3,1% [com as mesmas instruções](medicoes/degrau-5.md#cpu-parado), que entre rodadas iguais variam menos de 1%. O número veio do [estudo do P4](pesquisa/desempenho-do-java.md#a-meta-de-cpu-parada): o app fazia 37,8 milhões por segundo, e com o nterp faz 16,9 milhões. O Degrau 4 foi medido pela regra antiga e a atingiu.

## 6. Instalação e Atualização manual

- **Instalar:** um comando recebe o caminho de um APK baixado pelo usuário, confere a assinatura, cria a Instalação (APK, bibliotecas e dados em pasta própria do app) e gera o Lançador. O Runtime não distribui nem embute APK. Para um app já instalado, e só depois de um pedido da pessoa, o Instalador baixa a versão nova do endereço que ela ligou ao app, e só a usa com a assinatura do instalado ([ADR 0049](adr/0049-instalador-para-baixar-com-janela-e-origem-de-versoes.md#a-mudança-nas-regras)).
- **Atualizar:** o mesmo comando com um APK novo. Vale a regra do Android: mesmo pacote, mesma assinatura, versão igual ou maior. Os dados são preservados e o APK anterior fica guardado para voltar atrás.
- **Remover:** apaga a Instalação, o Lançador e as credenciais do app no Keychain.
- **Isolamento:** cada app roda em processo próprio, sob sandbox, e só enxerga a própria Instalação.

## 7. Riscos

| Risco | Onde aparece | Saída |
|---|---|---|
| Portar o ART do Android 16 para macOS não fecha no prazo | Degrau 0 | HotSpot com tradução de DEX, com revisão da regra de zero GPL |
| O `framework.jar` não sobe sobre o ART de host; só o apksim, fechado, mostra que é possível | Degrau B | Replanejar com o que o Degrau mostrar |
| Sem máquina Linux, o framework não é compilado do fonte, e o pacote pré-compilado pode não ser redistribuível | Preparação | Desenvolver com ele; para distribuir o produto, um build do AOSP feito uma vez em máquina Linux |
| Sem ART de Linux para comparar, defeitos do porte são mais difíceis de isolar | Degraus 0 e B | Saída esperada fixada por especificação; o ART do apksim como segunda opinião |
| React Native New Architecture sem nenhuma evidência pública neste tipo de runtime; o apksim quebra antes | Degrau 3 | Decisão explícita de seguir ou parar |
| Cola entre `android.webkit` e o CEF nunca foi publicada | Degrau 4 | Replanejar; o WebView do Chromium para Android volta a ser opção |
| App Sandbox incompatível com o loader de ELF | Degrau 2 | Perfil de sandbox próprio aplicado na inicialização |
| Interpretador puro lento demais | Degrau 3 | Imagem de boot AOT antes do Degrau 5 |

## 8. Antes do Degrau 0

A [preparação](roadmap/preparacao.md): git local sem remoto, ferramentas que faltam, verificação local, limites de uso da máquina, e a decisão sobre de onde vem o framework Android, já que a plataforma não é compilada neste MacBook.

## 9. Depois da Primeira entrega

- Pipeline Skia sobre Metal e imagem de boot AOT, se não tiverem entrado antes. O nterp e o JIT entram já, pelo portão P4.
- Windows: três projetos dizem ter o ART carregado ou rodando ali, e nenhum serve de base, por licença ou por regra do projeto. O [estudo](pesquisa/windows.md) propõe carregar o ART de Android para `x86_64`, em ELF, pelo nosso loader, e adaptar a camada de hospedeiro. As bibliotecas `x86_64` do APK usam convenção de chamada diferente da do Windows. O primeiro teste espera a Primeira entrega. Apps só com bibliotecas ARM64 dependem da tradução ARM64 para x86_64, que continua sem opção limpa.
- Linux: o ART de hospedeiro já existe no AOSP; o trabalho novo é a camada de hospedeiro e os shims sobre glibc.
