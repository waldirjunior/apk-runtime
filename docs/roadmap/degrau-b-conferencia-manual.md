# Degrau B: conferência manual

Roteiro para conferir no MacBook, uma vez, as validações manuais do [Degrau B](degrau-b-framework-sem-janela.md): o teste de integração, a pasta da Instalação com a preferência gravada pelo app e o inventário da B.8, mais o app rodando à mão e as medições.

Todos os comandos rodam na raiz do repositório, num terminal. Cada um já respeita os limites de uso da máquina; não é preciso fechar outros programas.

```sh
cd apk-runtime
```

## 1. Verificação local a partir de uma árvore limpa

```sh
git status --short
./verificar
```

O que ver:

- `git status --short` não imprime nada (árvore limpa).
- A última linha da verificação é `VERIFICAÇÃO LOCAL VERDE`. No meio, a etapa "Scripts: unittest" termina com a linha `Testes de scripts: N em ...`, sem nenhuma linha `FALHA` (até o Degrau B, a etapa terminava com `OK` depois de `Ran 203 tests`), e a etapa "Processos residuais (G3)" diz `nenhum processo da verificação ficou vivo`.
- A saída fica também em `evidencias/verificacao-local.log`.

Quanto leva: de 4 a 5 minutos com `saida/` já compilada. Se `saida/art/` não existir, ou se algum patch mudou desde o último build, a verificação recompila o ART do zero, com a pilha gráfica: cerca de 25 minutos, dos quais 11 a 14 do ART.

## 2. Teste de integração do Degrau

```sh
tests/degrau-b-framework-sem-janela/integracao.sh
```

O que ver: `Ran 2 tests` e `OK`. O primeiro teste roda o `hello-kotlin` numa Instalação nova, pelo lançador do pacote do Runtime, duas vezes: confere os marcadores `Application.onCreate`, `Activity.onCreate (execução N)`, `Activity.onStart` e `Activity.onResume` na ordem, a árvore de Views com o texto, o botão e o campo postos no display, a preferência gravada na Instalação, o processo parado no `Looper` sem gastar CPU e o encerramento com código 0; na segunda execução, `N` é 2, lido da preferência. O segundo confere os 34 contratos dos serviços falsos do caminho da janela. Linhas de log na saída de erro do teste não aparecem: o teste as guarda e só as mostra se falhar.

Quanto leva: cerca de 10 segundos.

## 3. O app à mão, e a pasta da Instalação

```sh
INSTALACAO="$(mktemp -d)"
cp saida/apps/hello-kotlin/hello-kotlin.apk "$INSTALACAO/base.apk"
printf '{"pacote": "apkruntime.hello", "uid": 10000}\n' > "$INSTALACAO/instalacao.json"
scripts/executar-art --raiz-leitura /data/local/tmp/servicos="$PWD/saida/services/dex" \
  --instalacao "$INSTALACAO" --framework -Xmx128m \
  -cp /data/local/tmp/servicos/servicos.jar:/data/local/tmp/servicos/servicos-testes.jar \
  apkruntime.servicos.TestesDaAtividade /data/app/apkruntime.hello/base.apk 2>"$INSTALACAO/log.txt"
```

O que ver, na saída padrão, em menos de 2 segundos:

```
ok Activity retomada e ociosa: apkruntime.hello.MainActivity
ok layout: android.widget.LinearLayout com 3 elementos
ok android.widget.TextView @id/texto, texto "Olá do APK Runtime", medida e posta no display
ok android.widget.Button @id/botao, texto "Contar", medida e posta no display
ok android.widget.EditText @id/campo, dica "Seu nome", medida e posta no display
ok o texto vem do recurso string/saudacao do APK
ok preferências em /data/data/apkruntime.hello/shared_prefs/hello.xml: dono 10000:10000, modo 660
ok parado no Looper da thread principal
```

O processo fica parado, sem gastar CPU (o Monitor de Atividade mostra `dalvikvm` em 0%). Digite `encerrar` e Enter: sai `ok encerrando a pedido do teste: encerrar`, e `echo $?` dá `0`. Depois:

```sh
grep HelloKotlin "$INSTALACAO/log.txt"
cat "$INSTALACAO/dados/shared_prefs/hello.xml"
ls -l "$INSTALACAO/dados/shared_prefs/hello.xml"
```

O que ver:

- No log, quatro linhas na ordem: `Application.onCreate`, `Activity.onCreate (execução 1)`, `Activity.onStart`, `Activity.onResume`.
- O arquivo de preferências tem `<string name="saudacao">Olá do APK Runtime</string>` e `<int name="execucoes" value="1" />`; `ls -l` mostra `-rw-rw----` (com `@` no fim, de atributo estendido do macOS) e o seu usuário como dono.
- Rodando o `scripts/executar-art` de novo com a mesma `INSTALACAO`, o log passa a dizer `Activity.onCreate (execução 2)` e o arquivo, `value="2"`.

No fim, `rm -rf "$INSTALACAO"`.

## 4. O inventário da B.8

Abrir [Inventário dos serviços falsos (B.8)](degrau-b-framework-sem-janela.md#inventário-dos-serviços-falsos-b8) e rodar:

```sh
(cd scripts && /usr/bin/python3 -m unittest teste_inventario_de_servicos)
```

Desde o Degrau 1, o teste confere o inventário atualizado no [arquivo do Degrau 1](degrau-1-app-kotlin-em-janela.md#inventário-dos-serviços-falsos-e-dos-nativos-atualizado-no-degrau-1); a tabela da B.8 é o registro do fechamento do Degrau B.

O que ver: `Ran 2 tests` e `OK`. A tabela tem 12 classes de serviço, cada uma com os métodos atendidos, quantos falham de propósito e o teste de contrato; a tabela "Nativos do caminho da janela" tem as 6 classes do framework com os nativos registrados e os que falham pelo nome. O teste confere as duas contra as classes compiladas, as tabelas de registro da cola e as classes do framework. Nenhum método atendido fica sem teste de contrato: cada um aparece em `TestesDoRegistro`, `TestesDoLeitorDeApk`, `TestesDoProcessoDoApp` ou `TestesDaJanela`.

## 5. Medições

```sh
tests/degrau-b-framework-sem-janela/medir-b6.sh conferencia
rm evidencias/degrau-b/b6-medicoes-conferencia.txt
```

O que ver: cinco linhas de execução e a mediana, perto do registrado em [`docs/medicoes/degrau-b.md`](../medicoes/degrau-b.md): `Application.onCreate` em cerca de 0,66 s, `onResume` em 0,71 s, ociosa com o layout feito em 0,89 s, pico de 163 MB, parada em 163 MB residentes e 0,00% de CPU. A primeira execução depois de um build leva mais (cache de disco frio). O segundo comando apaga o arquivo que o primeiro gravou.

Quanto leva: cerca de 40 segundos.

## Decisões para o dono do projeto

Os ADRs propostos no Degrau B foram aceitos pelo dono do projeto em 2026-12-19: [0010](../adr/0010-binder-parcel-e-fila-de-mensagens-dentro-do-processo.md) (Binder, `Parcel`, fila de mensagens, canal de entrada e `KeyCharacterMap` dentro do processo), [0011](../adr/0011-par-java-jni-do-frameworks-base-do-mesmo-fonte.md) (o par Java e JNI do `frameworks/base` do mesmo fonte), [0012](../adr/0012-caminhos-do-android-no-processo-inteiro.md) (os caminhos do Android no processo inteiro) e [0013](../adr/0013-fronteira-de-composicao-no-surfacecontrol.md) (a fronteira de composição no `SurfaceControl`).
