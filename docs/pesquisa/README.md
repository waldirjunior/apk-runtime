# Pesquisa

Relatórios que sustentam o plano. São registros da data em que foram feitos; quando um Degrau corrige algo, a correção vai para o arquivo do Degrau, e o relatório ganha uma nota apontando para lá.

| Arquivo | Data | Conteúdo |
|---|---|---|
| [`arquitetura-alvo-e-evidencias.md`](arquitetura-alvo-e-evidencias.md) | 2026-12-17 e 18 | A arquitetura de runtime nativo por app, a evidência de que funciona (apksim, Gesher, Aether) e a Sonda resumida |
| [`fontes-publicas.md`](fontes-publicas.md) | 2026-12-17 | O que existe publicado para cada peça: ART para macOS, código de desenho de hospedeiro, loaders, CEF; licenças |
| [`sonda-apksim-orca-mobile.md`](sonda-apksim-orca-mobile.md) | 2026-12-17 | A Sonda: o Orca Mobile numa ferramenta existente, até onde foi e o que ensinou |
| [`orca-mobile-superficie-android.md`](orca-mobile-superficie-android.md) | 2026-12-17 | Resumo do que o Orca Mobile exige do Android |
| [`orca-mobile-superficie-android-completo.md`](orca-mobile-superficie-android-completo.md) | 2026-12-17 | Levantamento completo, em inglês: bibliotecas, símbolos importados, WebView, pareamento, inicialização |
| [`origem-do-framework-e-build-do-art-no-macos.md`](origem-do-framework-e-build-do-art-no-macos.md) | 2026-12-18 | De onde tirar o framework e o boot classpath sem compilar a plataforma, licenças do boot classpath, e como compilar o ART fora do build do AOSP no macOS |
| [`inventario-art-darwin.md`](inventario-art-darwin.md) | 2026-12-18 | Meta D0.2: as mudanças de `art-darwin` classificadas contra o Android 16, o que falta para o ART iniciar no macOS arm64, Command Line Tools ou Xcode, o subconjunto de testes de D0.7, a estimativa até D0.7 e a recomendação para o portão P2 |
| [`inventario-degrau-b.md`](inventario-degrau-b.md) | 2026-12-19 | Depois da meta B.1: métodos nativos que o caminho até `onResume` pede e o que a biblioteca de runtime de hospedeiro do AOSP cobre no macOS, primeira lista de serviços falsos, como compilar o APK do Degrau, o que se aproveita de Ravenwood, layoutlib e Robolectric, e a estimativa de B.2 a B.8 |
| [`inventario-degrau-1.md`](inventario-degrau-1.md) | 2026-12-19 | Antes do código do Degrau 1: o caminho do `relayout` com superfície até o primeiro quadro, o que o `libhwui` e o `libhostgraphics` de hospedeiro entregam para janela viva, o que cada meta pede de nativo, serviço falso e camada de hospedeiro, as cinco direções do início conferidas e a estimativa por meta |
| [`sandbox-no-macos.md`](sandbox-no-macos.md) | 2026-12-22 | Meta D2.9: App Sandbox contra perfil próprio, comparados por experimento com o `hello-kotlin`, o Keychain e o CEF, e a recomendação para o portão P3 |
| [`webview-cef.md`](webview-cef.md) | 2026-12-22 | Meta D4.1: as APIs de WebView que o `react-native-webview` 14.0.1 e o `orca-mobile-web-shell` chamam, como o AndroidX chega ao provider, e o inventário de licenças do pacote do CEF com as opções para redistribuir |
| [`memoria-que-volta-zerada.md`](memoria-que-volta-zerada.md) | 2026-12-23 | Quem, no que o Runtime compila, conta com memória zerada depois de um `madvise`, o que a garante no macOS e o teste de cada caso; o custo do patch `art/0086` |
| [`desempenho-do-java.md`](desempenho-do-java.md) | 2026-12-24 | Estudo para o portão P4: para onde vai a CPU do Java interpretado, um protótipo do nterp e do JIT do ART no macOS medido contra o de hoje, o que o AOT pede, Skia sobre Metal, as batidas espaçadas e a recomendação |
| [`windows.md`](windows.md) | 2026-12-24 | Estudo do porte para o Windows: o que já serve, o ART em ELF contra código nativo do Windows, as bibliotecas x86_64 do APK, isolamento, assinatura, riscos e o primeiro experimento. A proposta de Degraus está em [`roadmap/windows-proposta.md`](../roadmap/windows-proposta.md) |
| [`instalador-para-baixar.md`](instalador-para-baixar.md) | 2026-12-28 | O que sustenta o ADR 0049: os APKs que o Instalador aceita sem poder, a quarentena do macOS, a identidade do Lançador com e sem conta da Apple, as interfaces comparadas, as licenças do binário e o tamanho do download |
| [`licencas-do-pacote-resumo.md`](licencas-do-pacote-resumo.md) | 2026-12-29 | Para o dono do projeto, em uma página: o que pode ir no download, o que saiu, as dúvidas e o que recomendo em cada uma |
| [`licencas-do-pacote.md`](licencas-do-pacote.md) | 2026-12-29 | Meta DI.11: a origem e a licença de cada pacote do framework e de cada peça do pacote do macOS, o que se provou e o que é leitura, os avisos e os fontes que vão na página do binário |
| [`traducao-arm64-x86_64-windows.md`](traducao-arm64-x86_64-windows.md) | 2026-12-17 | Opções de tradução de ARM64 para x86_64 e suas licenças. Vale para a fase Windows |

## Caminhos descartados

Antes deste desenho, o projeto avaliou uma máquina virtual pequena com o Android e a tradução de APIs. O dono do projeto descartou a máquina virtual: o Runtime não usa uma ([ADR 0001](../adr/0001-framework-android-real-no-processo.md)).

## O que ainda não foi verificado

- Quando as bibliotecas nativas de macOS do layoutlib saíram do ramo principal do AOSP.
- Em qual versão exata o CEF passou a entregar textura compartilhada no macOS.
- O estado de manutenção de `aglose/apksim`.
- Os números de `syscall` usados pelas bibliotecas do Orca Mobile.
- O conteúdo interno do `android-all` do Robolectric para o Android 16, e se ele converte para DEX sem perda.
- Se o `art-darwin` compila só com as Command Line Tools. O [inventário](inventario-art-darwin.md) mostra que o alvo macOS dele só usa o que as Command Line Tools têm; o build dele não foi feito, porque depende de arquivos privados.
- Se o libcore compila do fonte fora do sistema de build do AOSP.
