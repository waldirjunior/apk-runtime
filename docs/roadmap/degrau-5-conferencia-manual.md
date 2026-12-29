# Degrau 5: conferência manual

**O que ainda falta conferir está num roteiro só, o do [aceite da Primeira entrega](aceite-da-primeira-entrega.md).** Este fica como referência de cada passo.

Roteiro para conferir no MacBook a validação manual do [Degrau 5](degrau-5-orca-tela-inicial.md), com o comando exato de cada passo e o que se espera ver.

Os comandos rodam na raiz do repositório, com o Runtime já compilado por `./verificar`. O passo 2 abre a janela de verdade, que vem para a frente, e ocupa o terminal enquanto o app estiver aberto: os passos 6 a 8 pedem **um segundo terminal**. A Instalação fica no lugar padrão, `~/Library/Application Support/APK Runtime/Instalacoes`. O app abre sem pareamento e com a rede do Mac ([ADR 0042](../adr/0042-rede-do-app-pela-libc-de-fachada-e-pelo-estado-do-mac.md)): na abertura ele procura versão nova em `api.github.com`, e o aviso dela pode aparecer na tela inicial. Nada pede permissão ao macOS. O app abre no idioma do Mac, e os nomes abaixo são os do português.

```sh
git log -1 --format=%h
```

Anotar o commit: a conferência vale para ele. Leva cerca de 5 minutos.

## 1. Instalar

```sh
scripts/baixar-binarios --com-opcionais
saida/pacote/apk-runtime runtime instalar
saida/pacote/apk-runtime instalar fontes/aplicativos/orca-mobile-android-v0.0.78.apk
```

Esperado: `scripts/baixar-binarios --com-opcionais` confere o SHA-256 do APK oficial, o segundo comando põe em vigor o Runtime deste build para todos os apps instalados ([ADR 0047](../adr/0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md)), e o terceiro diz `dev.orca.app instalado: “Orca”, versão 0.0.78, em …`.

## 2. Abrir

```sh
time saida/pacote/apk-runtime executar dev.orca.app 2>saida/conferencia.log
```

Esperado: a janela com o título "Orca" e, em até 3 s, a tela **Atividade**: "Conecte seu computador", os botões **Escanear código** e **Colar código** e cinco abas embaixo.

## 3. Percorrer as telas

- Clicar em cada aba: Bots, Agentes, Uso, Automações e Atividade. Em **Bots** aparece só o ícone, sem o texto: é da versão 0.0.78 do app ([descoberta](degrau-5-orca-tela-inicial.md#d58-a-referência-visual)).
- Clicar em **Escanear código**. Esperado: "A câmera está desativada", com as alternativas. Voltar pela seta.
- Clicar em **Colar código**. Esperado: a gaveta "Colar código de pareamento". Fechar em **Cancelar**, sem colar nada.
- Clicar na engrenagem e abrir cada item: Aparência, Notificações, Voz, Terminal, Chat, Navegador, Solução de problemas e Sobre, voltando pela seta.

- Em **Terminal**, abrir **Fonte e tamanho**. Esperado: no alto, a amostra de um terminal com texto colorido e o número de colunas no canto. Ela é uma página no WebView. Mudar o tamanho e ver a amostra mudar.

Esperado: nenhuma tela em branco e nenhum texto em vermelho.

- Em **Sobre**, clicar em **Verificar atualizações**. Esperado, com o Mac na internet: uma resposta sobre a versão, e não a de que não deu para verificar, que é a de quem está sem rede. Nenhum teste automático confere isso, porque nenhum sai do computador. Clicar em **orca.dev**. Esperado: a página abre no navegador padrão do Mac, uma vez por clique.

## 4. Uma preferência que fica

Em **Configurações**, **Aparência**, escolher **Escuro**. A tela muda na hora. Fechar a janela e abrir de novo com o comando do passo 2. Esperado: o app abre escuro. Voltar para **Sistema** no fim.

## 5. O modo escuro do Mac

Com o app em **Aparência**, **Sistema**, mudar a aparência em Ajustes do Sistema, Aparência, para Escuro e de volta para Claro. Esperado: a barra da janela e o app mudam juntos, sem o app voltar para a tela inicial. Fechar o app, deixar o Mac em Escuro e abrir de novo. Esperado: ele já abre escuro.

## 6. O idioma do Mac

Com o app aberto, em Ajustes do Sistema, Geral, Idioma e Região, pôr o inglês em primeiro lugar. O macOS pergunta se quer reiniciar: não precisa. Esperado: em alguns segundos o app passa para o inglês ("Connect your computer"), sem fechar. Voltar o português no fim, e o app volta junto.

## 7. Parado

Com o app aberto e sem mexer nele, no segundo terminal:

```sh
footprint $(pgrep -f 'system/bin/processo-do-app') | grep phys_footprint
top -l 2 -s 30 -pid $(pgrep -f 'system/bin/processo-do-app') -stats pid,cpu | tail -1
```

Esperado: a pegada e a CPU dentro das metas de [`plano.md`](../plano.md).

## 8. Fechar

Fechar a janela e, no segundo terminal:

```sh
pgrep -fl 'system/bin/processo-do-app' || echo nenhum
saida/pacote/apk-runtime remover dev.orca.app
```

Esperado: `nenhum`, e a Instalação apagada.
