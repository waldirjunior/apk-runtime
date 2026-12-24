# Runtime nativo por app: APK isolado sem o Android inteiro

Data: 2026-12-17. Diretriz do dono do projeto: não é o caminho mais fácil nem "o mais leve"; é o de melhor performance, maior liberdade de evolução e empacotável como produto. Visão: um APK rodando isolado, sem o sistema Android completo. Ordem: macOS, Windows, Linux. Primeira entrega: Orca Mobile no MacBook.

## 1. A arquitetura que atende

Nem micro-VM AOSP (Caminho 2) nem reimplementação do framework (ATL/WineDroid). É uma terceira via, já demonstrada em dezembro de 2026:

**Framework Android real + ART compilado para o host, em um único processo por app.**

| Camada | O que é | Origem / licença |
|---|---|---|
| Runtime | ART compilado para o host (Mach-O arm64, PE x64, ELF) com JIT | AOSP, Apache-2.0 |
| Framework | `framework.jar` e libcore reais, sem reescrever APIs | AOSP, Apache-2.0 |
| Serviços de sistema | Fakes dentro do processo no lugar do `system_server` (Activity, Package, Window, Input...) | Código próprio |
| Código nativo do APK | Loader que mapeia os `.so` ELF do APK e os liga a shims de bionic e das libs do NDK sobre a libc do host | Código próprio (`bionic_translation` do ATL é MIT e serve de referência no Linux) |
| Gráficos | HWUI/Skia -> GLES -> ANGLE -> Metal (macOS), Direct3D 11 (Windows), GL/Vulkan (Linux) | Skia e ANGLE, BSD |
| WebView | Chromium Android carregado pelo mesmo loader, ou ponte para o WebView do host | Chromium, BSD |
| Casca de produto | Um processo e uma janela nativa por APK, empacotado como `.app` / `.exe` / AppImage, com sandbox do SO | Código próprio |

Por que atende aos três critérios:
- **Performance:** CPU nativa, sem hipervisor, sem segundo kernel, GPU do host direto via ANGLE.
- **Liberdade de evoluir:** todas as camadas são nossas ou Apache/BSD; nenhuma dependência de imagem AOSP, de VMM ou de GPL.
- **Produto:** cada APK vira um app nativo assinável e notarizável; nada roda quando o app está fechado.

## 2. Evidência de que funciona

- **apksim / droidsim (Google):** embutido no Android CLI (build 1.1.17205650, 12/dez/2026), reconhecido por um PM do Android no X, sem documentação oficial. Framework AOSP `android-17.0.0_r1` (API 37) real sobre ART de host, cerca de 53 serviços fake escritos à mão e 210 com retorno padrão, loader de `.so` arm64 com shims de bionic/NDK, ANGLE sobre Metal, Chromium 145 como WebView. Hosts: macOS arm64 e Linux x86_64. Medição de terceiro em um Mac, execução única: ~0,5 GB residente contra 4,1 GB do emulador; ~0,95 s até o primeiro frame contra ~10 s de boot por snapshot. Flutter release carregou e renderizou. Faltam `libvulkan`, Play Services, permissões em runtime, câmera. React Native não foi testado.
- **Gesher (Windows):** ART portado para Windows com JIT, framework real, serviços no processo, loader ELF + bionic sobre Win32, tradução ARM64->x64 própria, HWUI/Skia -> ANGLE -> D3D11. Licença proprietária. Declara compatibilidade parcial e isolamento ainda desligado por padrão.
- **Aether (macOS):** Apache-2.0, experimental. Sub-abordagem diferente: bionic original + compatibilidade de syscalls Linux, ART só em interpretador. Roda quatro APKs de teste; nenhum app de terceiros validado.

apksim e Gesher são fechados e não servem de base; provam a arquitetura. Os blocos que eles usam são todos Apache/BSD.

## 3. Correção ao que eu disse antes

Classifiquei o caminho sem VM como inviável porque só avaliei ATL e WineDroid, que reimplementam o framework. A abordagem de framework real muda essa conclusão: a superfície de API vem pronta do AOSP e o trabalho próprio se concentra nos serviços fake, no loader e nos shims.

## 4. Riscos reais

1. **Porte do ART para Darwin e Windows.** Não há build de host oficial para macOS arm64 nem Windows. JIT em Apple Silicon exige `MAP_JIT` e o entitlement `com.apple.security.cs.allow-jit` (compatível com notarização).
2. **ABI bionic sobre Darwin.** TLS em slots fixos, registrador x18, funções variádicas, páginas de 16 KiB. Aether mede custo de adaptação de TLS entre ~2 ns e ~12,5 ns por leitura conforme a técnica.
3. **React Native New Architecture.** Hermes, JSI, Fabric, Reanimated 4, Worklets e libsodium sobre shims de bionic: sem evidência pública em nenhum dos três projetos. É o risco número um do Orca Mobile.
4. **WebView com WebGL.** O xterm do Orca Mobile depende disso. No apksim o WebView renderiza, com relato de páginas em branco sem rasterização por GPU.
5. **Isolamento.** Processo com sandbox do SO (App Sandbox, AppContainer, bubblewrap), mais fraco que VM.
6. **Windows x86_64 com APK só ARM64.** O problema do tradutor continua; não afeta o Orca Mobile.
7. **Manutenção.** Cada versão do Android muda framework e serviços; os fakes precisam acompanhar.
8. **Esforço.** Projeto de sistemas de vários trimestres. Gesher tem 3.710 commits e ainda declara compatibilidade parcial.

## 5. Decisões de arquitetura recomendadas

- **Bionic:** shims das libs sobre a libc do host (como apksim e Gesher), não bionic original com tradução de syscalls (como Aether). Sem camada de syscall, melhor desempenho, duas implementações comprovando.
- **WebView:** começar com Chromium Android pelo loader (máxima compatibilidade com o `orca-mobile-web-shell`); avaliar ponte para WKWebView/WebView2 depois, para reduzir os ~226 MB.
- **Build:** a árvore AOSP só compila em Linux. O plano desta data era compilar numa máquina Linux; o projeto acabou por compilar tudo no Mac ([ADR 0007](../adr/0007-build-do-art-fora-do-soong.md)).

## 6. Roteiro

- **Fase 0, sonda (dias, zero código):** abrir o `app-release.apk` do Orca Mobile no apksim e registrar onde quebra: carga das `.so` do RN, Hermes, Fabric, WebView com xterm WebGL, `expo-secure-store`. O resultado vira a lista de requisitos do runtime próprio.
- **Fase 1, macOS arm64:** ART de host + framework + fakes + loader até o primeiro frame do Orca Mobile; depois interação completa; depois `.app` assinado e notarizado.
- **Fase 2, Windows x64:** mesmo núcleo, ANGLE sobre D3D11, `.so` x86_64 do APK.
- **Fase 3, Linux:** o alvo mais simples (ART de host em glibc já existe no AOSP).

## Fontes

- https://www.androidauthority.com/apksim-run-android-apps-on-mac-without-emulator-3746024/
- https://gist.github.com/tajchert/ccc05e87d94c3ab19b3e986afd504d0a
- https://x.com/evowizz/status/2131792944692625779
- https://github.com/eitan770123/gesher
- https://github.com/DIMAAGR/Aether
- https://github.com/sohzm/winedroid

## 7. Sonda (2026-12-17)

O Orca Mobile oficial, aberto numa ferramenta fechada do mesmo tipo, encerra antes da primeira tela, porque o SoLoader não acha um arquivo `libdl.so`. O requisito que saiu daí: mostrar ao app o layout de arquivos do Android, com arquivos ELF que se acham pelo nome. O relato está em [`sonda-apksim-orca-mobile.md`](sonda-apksim-orca-mobile.md).
