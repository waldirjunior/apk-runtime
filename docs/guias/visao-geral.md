# Visão geral: do clique no ícone ao primeiro quadro

Este guia responde como um app Android abre num Mac sem emulador, sem máquina virtual e sem o Android instalado. Ele segue uma abertura do começo ao fim e apresenta cada peça no momento em que ela entra.

Estado: no macOS com Apple Silicon, o Orca Mobile oficial, sem modificação, instala, abre, pareia com o programa de desktop dele e usa um terminal; o projeto ainda não tem uma versão para distribuir.

## O problema

Um APK, o pacote de um app Android, traz código para uma máquina que não é a sua. Ele tem três tipos de conteúdo:

- **DEX**, o bytecode em que o Java e o Kotlin são compilados.
- **Bibliotecas nativas**, código C e C++ já compilado, em arquivos `.so`.
- **Recursos**: textos, imagens e telas.

Para rodar, ele conta com um Android inteiro em volta: o kernel do Linux, a máquina virtual que executa o DEX, a biblioteca de classes `android.*`, dezenas de serviços do sistema em outros processos e pastas como `/system/fonts`.

Há três caminhos conhecidos para dar isso a ele num computador:

| Caminho | O que é | Por que não foi o escolhido |
|---|---|---|
| Máquina virtual ou emulador | Um Android completo rodando dentro do computador | Custo fixo de memória e de abertura, e o app deixa de ser um processo do Mac |
| Reescrever a API do Android | Uma biblioteca própria que imita `android.*` | Só funciona o que foi reescrito |
| **Rodar o código real do Android num processo comum** | A máquina virtual e o framework do AOSP, o código aberto do Android, com o que está em volta trocado | É o que o projeto faz ([ADR 0001](../adr/0001-framework-android-real-no-processo.md)) |

O app roda num processo do macOS, com dois auxiliares pequenos ao lado. O que o Android teria em outros processos fica dentro dele ou é respondido pelo próprio Mac.

## As peças

```mermaid
flowchart TB
    L["Lançador: o .app do Mac, um por app"]
    subgraph P["Processo do app"]
        APP["Código do app: DEX e bibliotecas .so"]
        FW["Framework real do Android"]
        ART["ART: a máquina virtual"]
        SF["Serviços falsos"]
        LD["Loader ELF e shims"]
        HOST["Camada de hospedeiro"]
    end
    MAC["macOS: janela, rede, Keychain, sandbox"]
    CEF["Processos auxiliares do CEF, só com WebView"]
    AUX["Dois auxiliares fora do sandbox: links e ajustes do Mac"]
    L --> P
    L -.-> AUX
    APP --> FW
    APP --> LD
    FW --> ART
    FW --> SF
    SF --> HOST
    LD --> HOST
    ART --> HOST
    HOST --> MAC
    P -.-> CEF
```

| Peça | O que faz | Guia |
|---|---|---|
| **Lançador** | O app do Mac, com o nome e o ícone do app Android | [Instalar e abrir](instalar-e-abrir.md) |
| **ART** | Executa o DEX. É a máquina virtual do Android 16, portada para o macOS | [ART no macOS](art-no-macos.md) |
| **Framework** | As classes `android.*` reais, vindas do AOSP já compiladas ([ADR 0006](../adr/0006-origem-do-framework.md)) | [Framework sem o sistema](framework-sem-o-sistema.md) |
| **Serviços falsos** | Respondem no lugar dos serviços do sistema, dentro do processo | [Framework sem o sistema](framework-sem-o-sistema.md) |
| **Loader e shims** | Carregam as `.so` do app e traduzem as funções que elas chamam | [Bibliotecas nativas](bibliotecas-nativas.md) |
| **Camada de hospedeiro** | A única parte que fala com o macOS | [Janela e quadros](janela-e-quadros.md) |
| **Motor de páginas** | O CEF, que é o Chromium como biblioteca, atende o `WebView` | [WebView sobre CEF](webview-sobre-cef.md) |

O conjunto que serve a todos os apps se chama **Runtime** e é instalado uma vez. A cópia de um app, com os dados dele, se chama **Instalação** ([glossário](../../GLOSSARY.md)).

## A abertura, passo a passo

O exemplo é o Orca Mobile, um app público feito com React Native. O projeto o escolheu como **App âncora**: o app cujo funcionamento define a primeira entrega.

### 1. O clique abre o Lançador

O ícone na pasta de aplicativos é um pacote `.app` comum. O executável dele é pequeno e quase não faz nada: lê onde estão o Runtime e a Instalação, carrega uma biblioteca do Runtime e entrega o processo a ela ([`lancador.c`](../../glue/processo/lancador.c)).

O processo que você abriu **vira** o processo do app. Só nascem ao lado dele dois auxiliares pequenos, no passo seguinte. Por isso o Dock mostra o nome certo, e o Keychain, o cofre de senhas do Mac, reconhece cada app separadamente ([ADR 0027](../adr/0027-lancador-fino-por-app-com-o-processo-no-runtime.md)).

### 2. O processo prepara o terreno e se fecha

Antes de qualquer código do Android, a abertura faz o que só dá para fazer do lado de fora ([`lancamento.rs`](../../crates/host/src/lancamento.rs)):

1. Trava a Instalação, para não abrir o mesmo app duas vezes.
2. Conclui uma atualização interrompida, se houver.
3. Lê as autoridades certificadoras em que o Mac confia.
4. Lê no Keychain a chave que protege as credenciais do app.
5. Cria dois processos pequenos que ficam fora do sandbox: um lê o idioma e os ajustes do Mac ([`idioma.rs`](../../crates/host/src/idioma.rs)), e o outro abre links no navegador ([`acompanhante.rs`](../../crates/host/src/acompanhante.rs)). A janela de teste não os cria, e as medições de memória não os contam.
6. Troca as variáveis de ambiente pelas do Android.
7. Aplica o **sandbox**, a regra do macOS que limita o que o processo alcança.

Do passo 7 em diante, o processo não lê a pasta do usuário nem os outros apps, e não há como desfazer. A ordem importa: quase tudo da lista seria negado depois ([isolamento e segredos](isolamento-e-segredos.md)).

### 3. A thread principal fica com o Mac, e a VM ganha outra

O macOS só aceita janela e teclado na thread principal do processo. A abertura entrega essa thread ao laço de eventos da janela e cria a máquina virtual em outra, que vira a thread de interface do Android ([`processo_do_app.cpp`](../../glue/processo/processo_do_app.cpp)). Assim a janela responde mesmo com o Java ocupado.

### 4. O ART sobe

O ART começa a executar DEX. Ele guarda referências a objetos em 32 bits e espera os objetos nos primeiros 4 GiB da memória, uma faixa que o macOS em Apple Silicon não deixa usar. O porte os põe numa janela de 4 GiB no alto da memória ([ART no macOS](art-no-macos.md#os-objetos-ficam-numa-janela-de-4-gib-no-alto-da-memória)).

Desse ponto em diante, o código do Android vê só caminhos do Android. Quando ele abre `/system/fonts/Roboto-Regular.ttf`, a **Fachada de sistema** traduz o caminho para uma pasta do Runtime ([ADR 0012](../adr/0012-caminhos-do-android-no-processo-inteiro.md)).

### 5. O framework acredita que está num aparelho

O Runtime registra os Serviços falsos, lê o APK com o leitor do próprio Android e chama `ActivityThread.main`, o mesmo ponto de partida de qualquer app num celular ([`ProcessoDoApp.kt`](../../services/src/main/kotlin/apkruntime/servicos/ProcessoDoApp.kt)).

O framework pergunta: que app é este? Que tela existe? Há rede? Um Serviço falso responde a cada pergunta que o app precisa fazer. O que não é atendido falha com o nome do serviço e do método, em vez de fingir que deu certo; as poucas chamadas aceitas sem efeito são decididas uma a uma. É essa regra que torna possível avançar app a app.

### 6. O app carrega o código nativo dele

O React Native pede as bibliotecas `.so`. O carregador do macOS não abre esse formato. O loader do Runtime as põe na memória, corrige os endereços e liga cada função a um **shim**, que tem o comportamento da libc do Android e faz o trabalho pelo macOS ([bibliotecas nativas](bibliotecas-nativas.md)).

As instruções rodam direto no processador, sem tradução, porque o Mac e o celular são arm64. O que muda são as convenções: onde vão os argumentos, quanto vale cada constante, qual o tamanho de cada estrutura.

### 7. A tela é desenhada

O framework monta a tela e o Skia, a biblioteca de desenho do Android, a pinta na CPU, direto num bloco de memória que a janela do Mac mostra sem cópia ([janela e quadros](janela-e-quadros.md)). A janela aparece com o primeiro quadro.

O Orca Mobile chega à tela inicial completa em 1,34 s, com os arquivos já na memória ([medida](../pesquisa/desempenho-do-java.md#comparação)). Um app Kotlin mínimo mostra o primeiro quadro em 0,77 s ([medida](../medicoes/degrau-1.md)).

### 8. Quando há uma página, entra o Chromium

O terminal do Orca Mobile é uma página web dentro do app. No primeiro `WebView`, o motor de páginas sobe no mesmo processo, com dois auxiliares do lado de fora. A página fica numa camada atrás da janela do app, que abre um recorte para ela ([WebView sobre CEF](webview-sobre-cef.md)).

### 9. Fechar encerra tudo

O botão de fechar vira o fim normal de uma Activity, e o app salva o que tem de salvar. A janela some na hora. O processo sai depois de o motor de páginas gravar o que elas guardaram. Nenhum processo do Runtime continua vivo depois ([Degrau 1](../roadmap/degrau-1-app-kotlin-em-janela.md#d110-fechar-a-janela-encerra-o-processo)).

## As três ideias que sustentam o resto

**Trocar o que está em volta, e não o framework.** Quase todo o código que o app chama é o do Android. As mudanças são patches pequenos, um assunto por arquivo, com o motivo no cabeçalho ([`patches/`](../../patches/README.md)).

**Traduzir na fronteira, num lugar só.** Caminhos, números de erro, constantes e relógios têm valor do Android em todo o processo, e viram os do Mac no último passo. Quando a tradução ficou espalhada, sempre faltou um ponto.

**Falhar pelo nome.** Função que não existe, serviço que não é atendido e símbolo que falta param com o nome do que faltou. Uma função vazia que devolve zero esconderia o defeito até longe da causa.

## O que não funciona

- Câmera, microfone, áudio e notificações: a permissão é negada.
- Apps que dependem do Google Play Services recebem a resposta de que ele não está instalado.
- Vídeo e jogos: não há a API gráfica nativa do Android (OpenGL ES, Vulkan).
- Um app com uma segunda Activity própria: abrir a segunda falha com o nome do que falta.
- Levar um app em React Native para um monitor de outra escala com ele aberto: os textos mudam de tamanho e alguns ícones saem cortados. Feche o app e abra de novo no monitor em que ele vai ficar ([medidas do Degrau 6](../medicoes/degrau-6.md)).
- APK de origem desconhecida: o isolamento não foi feito para conter um app malicioso.
- Windows e Linux: há um estudo, e nada rodou ([Windows e Linux](windows-e-linux.md)).

## Armadilhas

A [página de armadilhas](armadilhas.md) junta os defeitos que mais custaram a achar, de todos os assuntos.

## Números medidos

Num MacBook com Apple M4. Os detalhes e as condições estão em [desempenho](desempenho.md).

| O que | Valor | Onde foi medido |
|---|---|---|
| Orca Mobile até a tela inicial, arquivos na memória | 1,34 s | [Estudo](../pesquisa/desempenho-do-java.md#comparação), 2026-12-24 |
| Memória do Orca Mobile com um terminal aberto, todos os processos | 451 MB | [Degrau 6](../medicoes/degrau-6.md), 2026-12-23 |
| Rolagem | 60,0 quadros por segundo | [Estudo](../pesquisa/desempenho-do-java.md#comparação), 2026-12-24 |
| Tamanho do Runtime em disco | 480 MB, dos quais 280 MB são o CEF | [Degrau 4](../medicoes/degrau-4.md), 2026-12-23 |

## Sem resposta ainda

- **Quantos apps rodariam.** O projeto testou os apps que ele mesmo escreveu, o template do React Native e um app público. Cada app novo pede coisas novas.
- **Quanto varia a abertura a frio**, logo depois de ligar o Mac. Há uma medida só, de [2,26 s](../medicoes/primeira-entrega.md#a-abertura-a-frio).
- **Outra versão do macOS.** Tudo foi testado no macOS 26.
- **A distribuição.** Nada foi publicado. O download para Mac será por uma linha no Terminal, sem conta da Apple ([o que falta](instalar-e-abrir.md#o-que-falta-para-distribuir)), e há licenças a confirmar ([licenças](licencas.md)).

## Onde ler mais

- [Índice dos guias](README.md).
- [Arquitetura](../arquitetura.md), as peças e as fronteiras entre elas.
- [Glossário](../../GLOSSARY.md), os termos usados aqui.
- [Roadmap](../roadmap/README.md), a ordem em que tudo foi feito.
