#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# B.5: mede o início do processo pelo lançador do pacote do Runtime (scripts/empacotar), cinco
# execuções de cada caso, com a prioridade de `limitado` e o /usr/bin/time -l, que dá o tempo de
# parede e o pico de memória residente do maior processo, o da VM: o programa de uma linha da D0.5
# (início da VM), o da B.1 com o framework (início com o framework) e o teste do processo do app
# (scripts/teste_processo_do_app.py), da linha de comando até o fim do teste, que é o ponto em que o
# caminho da B.5 chega no commit medido. Com o programa b5/CustoDoInicio.java, mede também à parte o
# que a pilha gráfica custa no início: carregar o libandroid_runtime e montar o mapa de fontes. A
# mediana sai no fim de cada caso.
#
#   tests/degrau-b-framework-sem-janela/medir-b5.sh ROTULO
#
# Saída em evidencias/degrau-b/b5-medicoes-ROTULO.txt.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"
# shellcheck source=scripts/lib/arvore-aosp.sh
source "$RAIZ/scripts/lib/arvore-aosp.sh"

segurar_trava_pesada "$0" "$@"

[[ $# -eq 1 ]] || falha "uso: medir-b5.sh ROTULO"
TRABALHO="$SAIDA/medir-b5"
EVIDENCIA="$RAIZ/evidencias/degrau-b/b5-medicoes-$1.txt"
ANDROID_JAR="$ANDROID_HOME/platforms/android-36/android.jar"
APK="$SAIDA/apps/hello-kotlin/hello-kotlin.apk"
SERVICOS="$SAIDA/services/dex"
EXECUCOES=5

[[ -x $SAIDA/pacote/executar ]] || falha "pacote ausente: rode scripts/empacotar"
[[ -f $APK ]] || falha "APK ausente: rode scripts/compilar-hello-kotlin"
[[ -f $SERVICOS/servicos-testes.jar ]] || falha "serviços ausentes: rode scripts/compilar-servicos"

# compilar_programa FONTE CLASSE NOME [CLASSPATH]: CLASSPATH vem antes do android.jar (a API
# oculta do framework, para o programa da B.5).
compilar_programa() {
  local fonte="$1" classe="$2" destino="$TRABALHO/$3.jar" antes="${4:-}"
  rm -rf "$TRABALHO/classes"
  mkdir -p "$TRABALHO/classes"
  limitado "${JAVAC:-javac}" -source 8 -target 8 -bootclasspath "${antes:+$antes:}$ANDROID_JAR" \
    -Xlint:-options -nowarn -d "$TRABALHO/classes" "$fonte"
  limitado "$ANDROID_BUILD_TOOLS/d8" --release --min-api 36 --lib "$ANDROID_JAR" \
    --output "$destino" "$TRABALHO/classes/${classe//.//}.class" 2>/dev/null
}

# medir DESCRIÇÃO OPÇÕES...: OPÇÕES vão ao lançador do pacote; imprime parede e memória residente
# de cada execução e a mediana das duas.
medir() {
  local descricao="$1" i parede residente
  shift
  local paredes=() residentes=()
  : >"$TRABALHO/saidas"
  printf '%s\n' "$descricao"
  for ((i = 1; i <= EXECUCOES; i++)); do
    /usr/bin/time -l nice -n "$PRIORIDADE_NICE" taskpolicy -c utility \
      "$SAIDA/pacote/executar" "$@" >"$TRABALHO/saida" 2>"$TRABALHO/tempo" ||
      falha "$descricao: execução $i saiu com erro (saída em $TRABALHO)"
    cat "$TRABALHO/saida" >>"$TRABALHO/saidas"
    parede="$(grep -E ' real ' "$TRABALHO/tempo" | awk '{print $1}')"
    residente="$(grep -E 'maximum resident set size' "$TRABALHO/tempo" | awk '{print $1}')"
    paredes+=("$parede")
    residentes+=("$residente")
    printf '  %s s; %s bytes de memória residente no pico\n' "$parede" "$residente"
  done
  printf '  mediana: %s s; %s MB\n' \
    "$(printf '%s\n' "${paredes[@]}" | sort -n | sed -n 3p)" \
    "$(printf '%s\n' "${residentes[@]}" | sort -n | sed -n 3p | awk '{printf "%.1f", $1 / 1048576}')"
}

rm -rf "$TRABALHO"
mkdir -p "$TRABALHO/instalacao" "$(dirname "$EVIDENCIA")"
cp "$APK" "$TRABALHO/instalacao/base.apk"
printf '{"pacote": "apkruntime.hello", "uid": 10000}\n' >"$TRABALHO/instalacao/instalacao.json"
compilar_programa "$RAIZ/tests/degrau-0-art-macos/vm/Ola.java" d05.Ola ola
compilar_programa "$RAIZ/tests/degrau-b-framework-sem-janela/b1/ResolverActivityThread.java" \
  b1.ResolverActivityThread b1
JAVAC="$JAVA21_HOME/bin/javac" compilar_programa \
  "$RAIZ/tests/degrau-b-framework-sem-janela/b5/CustoDoInicio.java" b5.CustoDoInicio b5 \
  "$BASE_ART/framework/classes.jar"
{
  printf 'Início do processo (B.5, %s), %s\n' "$1" "$(date -u '+%Y-%m-%d %H:%M:%S UTC')"
  printf 'Máquina: %s núcleos; nice %s; commit %s; pacote de %s\n' "$(sysctl -n hw.ncpu)" \
    "$PRIORIDADE_NICE" "$(git -C "$RAIZ" rev-parse --short HEAD)" "$(du -sh "$SAIDA/pacote" | cut -f1)"
  medir "Início da VM (programa da D0.5, -Xmx64m)" \
    --raiz-leitura "/data/local/tmp/medir=$TRABALHO" -Xmx64m -cp /data/local/tmp/medir/ola.jar \
    d05.Ola
  medir "Início com o framework (programa da B.1, -Xmx64m)" \
    --raiz-leitura "/data/local/tmp/medir=$TRABALHO" --framework -Xmx64m \
    -cp /data/local/tmp/medir/b1.jar b1.ResolverActivityThread
  medir "Processo do app até o fim do teste da B.5 (TestesDoProcessoDoApp, -Xmx128m)" \
    --raiz-leitura "/data/local/tmp/servicos=$SERVICOS" --instalacao "$TRABALHO/instalacao" \
    --framework -Xmx128m \
    -cp /data/local/tmp/servicos/servicos.jar:/data/local/tmp/servicos/servicos-testes.jar \
    apkruntime.servicos.TestesDoProcessoDoApp /data/app/apkruntime.hello/base.apk
  medir "Custo da pilha gráfica: só o libandroid_runtime (programa da B.5, -Xmx128m)" \
    --raiz-leitura "/data/local/tmp/medir=$TRABALHO" --framework -Xmx128m \
    -cp /data/local/tmp/medir/b5.jar b5.CustoDoInicio biblioteca
  grep -h 'ms$' "$TRABALHO/saidas" | sed 's/^/  /'
  medir "Custo da pilha gráfica: o libandroid_runtime e o mapa de fontes (programa da B.5, -Xmx128m)" \
    --raiz-leitura "/data/local/tmp/medir=$TRABALHO" --framework -Xmx128m \
    -cp /data/local/tmp/medir/b5.jar b5.CustoDoInicio fontes
  grep -h 'ms$' "$TRABALHO/saidas" | sed 's/^/  /'
} 2>&1 | tee "$EVIDENCIA"
rm -rf "$TRABALHO"
