# Degrau 3: conferência manual

**O que ainda falta conferir está num roteiro só, o do [aceite da Primeira entrega](aceite-da-primeira-entrega.md).** Este fica como referência de cada passo.

Roteiro para conferir no MacBook, uma vez, a validação manual do [Degrau 3](degrau-3-react-native.md), com o comando exato de cada passo e o que se espera ver, e depois o que nenhum teste automático alcança.

Todos os comandos rodam na raiz do repositório, com o Runtime já compilado por `./verificar`. O passo 2 abre a janela de verdade, que vem para a frente e toma o foco, e ocupa o terminal enquanto o app estiver aberto: os outros passos pedem **um segundo terminal**. Nada pede permissão ao macOS, com uma exceção possível no passo 6.

```sh
cd apk-runtime
git log -1 --format=%h
```

Anotar o commit: a conferência vale para ele. Leva cerca de 15 minutos, mais as três reinicializações da medição a frio.

## A abertura a frio

Uma vez, antes de reiniciar, e depois de cada uma de três reinicializações, antes de abrir qualquer coisa do Runtime:

```sh
tests/degrau-3-react-native/medir-abertura-a-frio.sh
```

O script roda sozinho e não toma o foco. A primeira execução instala o Orca Mobile e o `rn-template` numa pasta de `saida/` e pede para reiniciar. As outras esperam a carga da inicialização baixar, abrem e fecham os dois apps e acrescentam o resultado a `evidencias/degrau-6/abertura-a-frio.txt`, com a mediana. Esperado: até 3 s no Orca Mobile, que é o primeiro a abrir. O `rn-template` abre em seguida, já com o Runtime na memória.

## Os passos

### 1. Instalar

```sh
saida/pacote/apk-runtime runtime instalar
saida/pacote/apk-runtime instalar saida/apps/rn-template/rn-template.apk
```

O primeiro comando põe em vigor o Runtime deste build, e todos os apps instalados passam a abrir com ele ([ADR 0047](../adr/0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md)). Esperado: a versão do Runtime e `apkruntime.rntemplate instalado: “RN Template”, versão 1.0, em` e a pasta da Instalação.

### 2. Executar

```sh
saida/pacote/apk-runtime executar apkruntime.rntemplate 2>saida/conferencia.log
```

Esperado, em cerca de um segundo: a janela "RN Template" com o título "React Native no macOS", os botões "Cliques: 0" e "Colar", o campo "Digite aqui", o botão "Ligar animação" com um quadrado laranja, e a lista a partir de "Item 1".

### 3. Clicar

Clicar três vezes no contador. Esperado: "Cliques: 3".

### 4. Rolar

Com o ponteiro sobre a lista, rolar com dois dedos no trackpad até o fim, soltando os dedos no meio do movimento. Esperado: a lista acompanha os dedos, continua com a inércia do macOS depois de soltos, sem um segundo impulso, e chega ao "Item 200". Se houver um mouse com roda, repetir com ele.

### 5. Digitar

Clicar no campo e digitar `ação é útil`, com as teclas de acento do teclado em uso. Apagar uma letra, selecionar duas com Shift e a seta, e digitar por cima. Esperado: cada ação como num campo do macOS.

### 6. Copiar e colar

Copiar um texto em outro app e clicar em "Colar". Depois, no campo: Cmd+A, Cmd+C, e colar em outro app; Cmd+X e Cmd+V de volta. Esperado: o texto certo em cada lugar. Se o macOS perguntar se o app pode colar, anotar em que momento: só pode ser ao colar, nunca ao abrir o app ou ao clicar no campo.

### 7. Animação

Ligar a animação e observar por 30 s. Esperado: giro contínuo, sem engasgo visível. Desligar.

### 8. Parado

Deixar parado um minuto e olhar o Monitor de Atividade. Esperado: memória abaixo de 200 MB e CPU de 1% a 2%, conforme a frequência do núcleo, que é o React Native pedindo um callback por quadro ([CPU parado](degrau-3-react-native.md#cpu-parado)).

### 9. Coberta e minimizada

Clicar no contador, minimizar a janela na hora e esperar 5 minutos com ela minimizada, olhando o Monitor de Atividade. Esperado: CPU perto de zero, e a coluna "App Nap" do app em "Não". Reabrir. Esperado: a janela volta com o conteúdo certo e responde ao primeiro clique. No segundo terminal:

```sh
grep -E 'temporizador|estado do app' saida/conferencia.log | tail -2
```

Esperado: o último temporizador entre 1000 e 1300 ms, e nenhuma linha `estado do app: background`.

### 10. Medir

```sh
tests/degrau-3-react-native/medir-degrau-3.sh conferencia
```

Esperado: `evidencias/degrau-3/medicoes-conferencia.txt` com os cinco campos.

### 11. Fechar e remover

Fechar a janela. Em 5 s:

```sh
pgrep -fl processo-do-app
saida/pacote/apk-runtime remover apkruntime.rntemplate
```

Esperado: o primeiro comando não imprime nada, e o segundo diz que a pasta foi apagada.

## O que nenhum teste automático alcança

- A rolagem e a inércia com os dedos no trackpad: o teste faz eventos do Core Graphics no próprio processo.
- A área de transferência do usuário, e a pergunta do macOS: os testes usam uma com nome próprio.
- A janela coberta de verdade e o App Nap: a janela de teste ignora as que a cobrem, e não é um app que o macOS ponha em App Nap.
