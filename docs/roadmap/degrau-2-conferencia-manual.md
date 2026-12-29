# Degrau 2: conferência manual

Roteiro para conferir no MacBook a validação manual do [Degrau 2](degrau-2-biblioteca-nativa.md), com o comando exato de cada passo e o que se espera ver.

Os comandos rodam na raiz do repositório, com o Runtime já compilado por `./verificar`. O passo 2 abre a janela de verdade, que vem para a frente e toma o foco, e ocupa o terminal enquanto o app estiver aberto: o passo 3 pede **um segundo terminal**. A Instalação fica no lugar padrão, `~/Library/Application Support/APK Runtime/Instalacoes`. Nada pede permissão ao macOS.

```sh
git log -1 --format=%h
```

Anotar o commit: a conferência vale para ele. Leva cerca de 5 minutos.

## 1. Instalar

```sh
saida/pacote/apk-runtime runtime instalar
saida/pacote/apk-runtime instalar saida/apps/hello-jni/hello-jni.apk
ls ~/Library/Application\ Support/APK\ Runtime/Instalacoes/apkruntime.hellojni/lib/arm64
```

O primeiro comando põe em vigor o Runtime deste build, e todos os apps instalados passam a abrir com ele ([ADR 0047](../adr/0047-runtime-num-lugar-proprio-com-uma-pasta-por-versao.md)). Esperado: a versão do Runtime, a linha `apkruntime.hellojni instalado: “Hello JNI”, versão 1.0, em …`, e três bibliotecas na pasta: `libc++_shared.so`, `libhello.so` e `libhello2.so`.

## 2. Executar

```sh
saida/pacote/apk-runtime executar apkruntime.hellojni 2>saida/conferencia.log
```

Esperado: uma janela com o título "Hello JNI" e quatorze linhas, cada uma com o nome de uma capacidade nativa seguido de `ok`:

```
texto e número: ok
chamadas ao Java: ok
função com muitos argumentos: ok
função registrada no JNI_OnLoad: ok
métodos rápidos e críticos: ok
threads: ok
exceção entre bibliotecas: ok
arquivos: ok
log e formatação: ok
asset: ok
bitmap: ok
dlopen e dlsym: ok
página, relógios e aleatório: ok
biblioteca de sistema pelo SoLoader: ok
```

## 3. O arquivo do código nativo

No segundo terminal, com o app aberto:

```sh
find ~/Library/Application\ Support/APK\ Runtime/Instalacoes -name nativo.txt -print -exec cat {} \;
```

Esperado: um arquivo só, em `apkruntime.hellojni/dados/files/nativo.txt`, com as linhas `gravado pelo código nativo` e `2 linhas`.

## 4. A assinatura

```sh
codesign --display --verbose --entitlements - saida/pacote/system/bin/processo-do-app 2>&1 | grep -E 'flags|Key'
```

Esperado: `flags=0x10002(adhoc,runtime)` e duas permissões, `com.apple.security.cs.allow-jit` e `com.apple.security.cs.disable-library-validation`. A segunda é só da assinatura local ([ADR 0016](../adr/0016-memoria-do-codigo-carregado.md)).

## 5. Fechar e remover

Fechar a janela. Depois:

```sh
pgrep -fl processo-do-app
saida/pacote/apk-runtime remover apkruntime.hellojni
```

Esperado: o primeiro comando não imprime nada; o segundo diz que a pasta foi apagada.
