# Degrau 4: conferência manual

O roteiro de [`degrau-4-webview.md`](degrau-4-webview.md#validação), com o comando exato de cada passo. Rode na raiz do projeto, no commit a conferir. O passo 0 leva cerca de meia hora numa árvore sem build e poucos minutos depois.

## Preparo

```bash
scripts/testar
RAIZ_DE_TESTE="$(mktemp -d)/Instalacoes"
saida/pacote/apk-runtime --raiz "$RAIZ_DE_TESTE" instalar saida/apps/hello-webview/hello-webview.apk
```

Esperado: `apkruntime.hellowebview instalado: “Hello WebView”, versão 1.0`.

## Passos

1. **Abrir.** `saida/pacote/apk-runtime --raiz "$RAIZ_DE_TESTE" executar apkruntime.hellowebview`. A janela abre com a página escura: a marca laranja, o tamanho da grade (`40 x 27`) e a linha `Digite aqui: ação, útil, 日本.`. A barra verde nativa fica por cima da parte de cima da página, e um pouco da página aparece através dela. Nenhum pedido do macOS aparece (Keychain, rede local, notificações).
2. **Digitar.** Clique na página e digite um parágrafo com acentos, cedilha e um emoji do painel (Ctrl+Cmd+Espaço). O texto aparece na grade sem atraso perceptível, e quebra na última coluna. Backspace apaga.
3. **Redimensionar.** Arraste a borda da janela, devagar e depois rápido. A barra e a página mostram as colunas e linhas novas, e o texto continua nítido depois de soltar.
4. **Copiar, colar e desfazer.** Este passo usa a sua área de transferência. Clique na página antes de começar.
   1. Copie `colado de fora ç` em outro app e aperte Cmd+V na página. O texto entra uma vez, no fim da grade.
   2. Aperte Cmd+Z. O texto colado sai. Aperte Cmd+Shift+Z. Ele volta.
   3. Aperte Cmd+A e Cmd+C, e cole em outro app. Vem o texto inteiro da grade, com os acentos e o emoji. A seleção não aparece na página, porque o campo que guarda o texto fica fora da vista.
   4. Aperte Cmd+A e Cmd+X. A grade fica vazia. Aperte Cmd+Z. O texto volta.
5. **Alternar o foco.** Clique em **Avisar a página**: `aviso 1 do app` aparece na grade. Sem clicar na página, continue digitando: o texto vai para ela.
6. **Parado.** Deixe a janela aberta e à vista por um minuto. Noutro terminal: `top -l 2 -s 10 -stats pid,command,cpu | grep -E 'processo-do-app|auxiliar-do-cef' | tail -3`. A soma fica abaixo de 1%.
7. **Coberta.** Cubra a janela inteira com outra e repita o comando do passo 6. A soma continua abaixo de 1%. Descubra a janela: a página responde ao teclado na hora.
8. **Reabrir.** Feche a janela pelo botão vermelho e abra o app de novo, como no passo 1. Ele abre com a página do começo, sem o texto de antes.
9. **Fechar.** Feche a janela pelo botão vermelho. Em até 5 s, `pgrep -fl 'processo-do-app|auxiliar-do-cef'` não mostra nada.

Para limpar: `saida/pacote/apk-runtime --raiz "$RAIZ_DE_TESTE" remover apkruntime.hellowebview`.

## O que só a conferência alcança

- **O clique e o teclado do sistema.** Os testes fazem os eventos dentro do processo, e a janela de teste não toma o foco. O caminho do servidor de janelas até a janela só roda aqui.
- **A área de transferência do sistema.** Os testes usam uma só deles, para não tocar na sua.
- **O trackpad e a roda de verdade.** No passo 2, digite ou cole mais de 30 linhas e role: o texto anda junto com os dedos, no mesmo sentido e na mesma distância que em outro app do macOS, e a inércia para sozinha.
- **Troca de tela.** Os testes cobrem as escalas 1 e 2 com a janela parada. Com um monitor externo ligado, arraste a janela dele para a tela Retina do MacBook e de volta: a página fica nítida nas duas, e a barra mostra `a 1` e `a 2`.
