# Degrau 1: conferência manual

Roteiro para conferir no MacBook, uma vez, a validação manual do [Degrau 1](degrau-1-app-kotlin-em-janela.md): os oito passos do arquivo do Degrau, com o comando exato de cada um e o que se espera ver, e depois o que nenhum teste automático alcança.

Todos os comandos rodam na raiz do repositório, com o Runtime já compilado por `./verificar`. O passo 2 abre a janela de verdade, que vem para a frente e toma o foco; ele ocupa o terminal enquanto o app estiver aberto, e os passos 3 a 7 pedem **um segundo terminal**. As Instalações ficam no lugar padrão, `~/Library/Application Support/APK Runtime/Instalacoes`, que os testes automáticos nunca tocam. Nada pede permissão ao macOS.

```sh
cd apk-runtime
git log -1 --format=%h
```

Anotar o commit: a conferência vale para ele. Leva cerca de 10 minutos.

## Os oito passos

### 1. Instalar

```sh
saida/pacote/apk-runtime runtime instalar
saida/pacote/apk-runtime instalar saida/apps/hello-kotlin/hello-kotlin.apk
```

O primeiro comando põe em vigor o Runtime deste build, e todos os apps instalados passam a abrir com ele ([ADR 0047](../adr/0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md)). Ele diz a versão e leva alguns segundos. Esperado do segundo, em menos de um segundo, com a sua pasta pessoal no lugar de `~`:

```
apkruntime.hello instalado: “Hello Kotlin”, versão 1.0, em ~/Library/Application Support/APK Runtime/Instalacoes/apkruntime.hello
```

### 2. Executar

```sh
saida/pacote/apk-runtime executar apkruntime.hello 2>saida/conferencia.log
```

Esperado, em cerca de um segundo:

- uma janela com o título "Hello Kotlin", o ícone do app no Dock e uma barra de menus com sair, fechar e minimizar;
- dentro dela, a barra escura "Hello Kotlin", o texto "Olá do APK Runtime", o botão "CONTAR" e um campo com a dica "Seu nome";
- letras nítidas, do tamanho das de um app do macOS.

### 3. Clicar três vezes no botão

Esperado: o botão responde a cada clique com a animação de toque, e o texto termina em "Olá do APK Runtime (3)".

### 4. Digitar no campo

Clicar no campo e digitar `ação é útil`, com as teclas de acento do teclado em uso.

Esperado: o texto igual, com o cursor piscando no fim. No segundo terminal:

```sh
grep -c 'HelloKotlin: botão' saida/conferencia.log
grep 'HelloKotlin: campo' saida/conferencia.log | tail -1
```

O primeiro comando imprime `3`; a linha do segundo termina em `campo: ação é útil`.

### 5. Redimensionar

Arrastar o canto inferior direito da janela, devagar e depressa, para maior e para menor.

Esperado: o campo acompanha a largura; nenhuma área preta e nada esticado, nem durante o arrasto (a parte ainda não desenhada tem a cor de fundo do app); a janela para de encolher em 240 x 320 pontos. Encolher perto do mínimo, ou deixar a janela mais larga que alta, recria a tela, como num Android: o texto do campo fica, e o contador volta para "Olá do APK Runtime".

### 6. Deixar parado por um minuto

No segundo terminal, que com isso fica com o foco:

```sh
APP="$(pgrep -n processo-do-app)"; ps -o time= -p "$APP"; sleep 60; ps -o time= -p "$APP"
```

Esperado: os dois tempos de CPU iguais, ou com até 0,1 s de diferença. No Monitor de Atividade, `processo-do-app` fica em 0,0% de CPU. Com a janela do app em foco e o cursor piscando no campo, o esperado é cerca de 1%.

### 7. Fechar

Clicar no botão vermelho da janela.

Esperado: a janela some, e o comando do passo 2 devolve o terminal na hora. Depois:

```sh
echo $?                             # no primeiro terminal: 0
pgrep -fl 'processo-do-app|dalvikvm'  # não imprime nada
grep 'HelloKotlin: Activity' saida/conferencia.log | tail -3
```

As três linhas do último comando são `Activity.onPause`, `Activity.onStop` e `Activity.onDestroy`, nesta ordem.

### 8. Remover

```sh
saida/pacote/apk-runtime remover apkruntime.hello
saida/pacote/apk-runtime listar
ls ~/Library/Application\ Support/APK\ Runtime/Instalacoes
rm saida/conferencia.log
```

Esperado: `apkruntime.hello removido: ... apagada`, com o caminho do passo 1; os dois comandos seguintes não imprimem nada.

## O que nenhum teste automático alcança

Os testes fazem as entradas dentro do próprio processo, com a janela atrás das outras. O caminho do teclado e do mouse de verdade até a janela só aparece aqui. Instalar e executar de novo, como nos passos 1 e 2, e conferir:

| O que fazer | Esperado |
|---|---|
| Com outro app na frente, clicar no botão da janela | O primeiro clique só traz a janela para a frente, como em outros apps do macOS; o segundo conta |
| Digitar um acento com tecla morta, e um emoji pelo painel do sistema (Ctrl+Cmd+Espaço) | O texto certo no campo, uma vez só |
| Clicar no meio de um texto do campo | O cursor vai para o ponto do clique, com a alça embaixo dele; a alça se arrasta |
| Dar um clique duplo numa palavra | A palavra selecionada, com a barra "Cut, Copy, Select all"; "Copy" e depois Ctrl+V colam a palavra |
| Fechar com Cmd+W e, depois de abrir de novo, com Cmd+Q | O app termina nos dois, com `echo $?` em 0 |
| Se houver uma segunda tela de escala diferente, levar a janela até ela | O app se redesenha nítido na tela nova, com o mesmo tamanho aparente |

A área de transferência do app ainda não é a do macOS, e os atalhos do app usam Ctrl, não Cmd: colar no app um texto copiado em outro app não funciona neste Degrau.

No fim, repetir o passo 8.

## Teste de integração e medições

```sh
tests/degrau-1-app-kotlin-em-janela/integracao.sh
```

Esperado: três linhas `ok volta N de 3: do instalar ao remover`, `Ran 1 test` e `OK`, em cerca de 10 segundos.

```sh
tests/degrau-1-app-kotlin-em-janela/medir-degrau-1.sh conferencia
rm evidencias/degrau-1/medicoes-conferencia.txt
```

Esperado: as medianas perto do registrado em [`docs/medicoes/degrau-1.md`](../medicoes/degrau-1.md). Leva cerca de 11 minutos, sem outro trabalho pesado na máquina.

## Decisões para o dono do projeto

- Aceitar o [ADR 0014](../adr/0014-camada-de-hospedeiro-da-janela.md), a camada de hospedeiro da janela.
- Aceitar o [ADR 0015](../adr/0015-camada-da-janela-e-superficie-do-runtime.md), as janelas do app dentro da nativa e a superfície em que ele desenha.
