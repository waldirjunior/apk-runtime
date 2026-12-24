---
status: accepted
---

# A página é uma camada própria atrás da janela do app, que abre um recorte para ela

A página de um WebView não passa pelo desenho do app: é uma camada do hospedeiro, atrás da camada da janela em que o WebView está, e o WebView abre um recorte transparente no lugar dela, como o `SurfaceView` faz no Android. O que o app desenha por cima do WebView continua por cima da página. Estende o modelo do [ADR 0015](0015-camada-da-janela-e-superficie-do-runtime.md). Aceito pelo dono do projeto em 2026-12-23.

## Como funciona

- **O lugar** (`crates/host/src/hospedeiro/paginas.rs`): a camada da janela dona, a área da página inteira e a parte dela que aparece, em pixels a partir do canto da janela dona. A camada de hospedeiro recorta pela janela e põe a página logo abaixo da dona, acima das janelas de baixo. Mudar o lugar não redesenha a página nem espera quadro dela.
- **Antes da janela.** O app cria o WebView no `onCreate`, e a janela nativa só abre depois. A página existe sem janela: o lugar e o último quadro dela ficam guardados, e ela entra na janela quando as janelas do app são arrumadas pela primeira vez.
- **A composição** é do Core Animation, na GPU: a janela nativa tem uma camada raiz, e nela ficam, em ordem, as páginas e as janelas do app. Sem janela, a foto dos testes faz a mesma conta na CPU.
- **O quadro.** O CEF entrega a página numa textura (`IOSurface`) que ele reescreve logo depois da chamada. O quadro é copiado para um buffer da superfície da página, igual ao das janelas, e só na área que mudou desde que aquele buffer esteve na tela. Uma página parada não entrega quadro nenhum.
- **Sem buffer livre** em 50 ms, o quadro não aparece, e o que mudou nele entra no próximo.

## Considered Options

- **Desenhar a página dentro do quadro do app**, copiando a textura para o `Canvas`: recusada. O desenho do app é do Skia em CPU; cada quadro da página redesenharia a janela, e a página andaria no ritmo da thread de interface.
- **Pôr a textura do CEF direto na camada, sem cópia**: recusada. O conjunto dele tem duas ou três texturas e a próxima escrita não espera o sistema soltar a que está na tela: a janela mostraria um quadro pela metade.
- **Copiar na GPU, com Metal**: adiada. A cópia na CPU só da área alterada basta para uma página de texto; volta se a medição com a tela inteira mudando pedir.
- **A página por cima, recortada em volta das Views do app**: recusada. O Runtime teria de saber a forma de cada View que cobre a página, incluindo as transparentes.

## Consequences

- Um WebView com fundo transparente mostra a cor da janela, e não as Views que o app pôs atrás dele.
- Transformação que não é retângulo alinhado (rotação, escala animada) e transparência do WebView inteiro não chegam à página.
- A janela do app precisa de alfa no lugar do recorte. A camada dela já é composta com o alfa do buffer.
- O recorte sai no quadro do app e o lugar, na chamada à camada de hospedeiro: durante um redimensionamento os dois podem se desencontrar por um quadro. A D4.9 confere.
- Testes: a geometria e a composição, unitários em Rust; a janela de verdade contra a referência versionada, por `scripts/teste_cef.py`.
