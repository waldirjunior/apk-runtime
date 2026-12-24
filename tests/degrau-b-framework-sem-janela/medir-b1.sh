#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# B.1: mede o que o framework no boot classpath custa. A conversão do framework do zero
# (scripts/compilar-framework, com o boot classpath já compilado), com tempo, núcleos
# (scripts/lib/nucleos.sh) e disco; e o início da VM, cinco execuções de cada caso, pelo lançador do
# pacote do Runtime (o /usr/bin/time -l dá a memória residente e a pegada do maior processo, o da
# VM, que não conta as páginas limpas mapeadas de arquivo), com -Xmx64m: o
# programa de uma linha da D0.5 sem o framework, com o framework e com uma cópia comprimida do jar do
# framework, e o programa da B.1. Saída em evidencias/degrau-b/b1-medicoes.txt.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"
# shellcheck source=scripts/lib/nucleos.sh
source "$RAIZ/scripts/lib/nucleos.sh"
# shellcheck source=scripts/lib/arvore-aosp.sh
source "$RAIZ/scripts/lib/arvore-aosp.sh"

segurar_trava_pesada "$0" "$@"

TRABALHO="$SAIDA/medir-b1"
EVIDENCIA="$RAIZ/evidencias/degrau-b/b1-medicoes.txt"
ANDROID_JAR="$ANDROID_HOME/platforms/android-36/android.jar"
FRAMEWORK="$CONSTRUCAO_FRAMEWORK/dex/framework.jar"
EXECUCOES=5

compilar_programa() {
  local fonte="$1" classe="$2" destino="$TRABALHO/$3.jar"
  rm -rf "$TRABALHO/classes"
  mkdir -p "$TRABALHO/classes"
  limitado javac -source 8 -target 8 -bootclasspath "$ANDROID_JAR" -Xlint:-options \
    -d "$TRABALHO/classes" "$fonte"
  limitado "$ANDROID_BUILD_TOOLS/d8" --release --min-api 36 --lib "$ANDROID_JAR" \
    --output "$destino" "$TRABALHO/classes/${classe//.//}.class" 2>/dev/null
}

comprimir() {
  limitado /usr/bin/python3 -I -c '
import sys, zipfile
with zipfile.ZipFile(sys.argv[1]) as e, zipfile.ZipFile(sys.argv[2], "w", zipfile.ZIP_DEFLATED) as s:
    for nome in e.namelist():
        s.writestr(nome, e.read(nome))
' "$1" "$2"
}

converter_framework() {
  limitado "$RAIZ/scripts/compilar-framework" --medir
}

# medir_inicio DESCRIÇÃO JAR CLASSE [JAR_DO_FRAMEWORK]: pelo lançador do pacote do Runtime
# (scripts/empacotar), com a pasta de trabalho em /data/local/tmp/medir e o framework dado em
# /system/framework/framework.jar; a prioridade é a de `limitado` (função do shell, que o
# /usr/bin/time não chama), e o /usr/bin/time -l dá a memória do maior processo, o da VM.
medir_inicio() {
  local descricao="$1" jar="$2" classe="$3" framework="${4:-}" i saida
  local opcoes=(--raiz-leitura "/data/local/tmp/medir=$TRABALHO")
  if [[ -n $framework ]]; then
    opcoes+=(--raiz-leitura "/system/framework/framework.jar=$framework" --framework)
  fi
  printf '%s\n' "$descricao"
  for ((i = 1; i <= EXECUCOES; i++)); do
    saida="$(/usr/bin/time -l nice -n "$PRIORIDADE_NICE" taskpolicy -c utility \
      "$SAIDA/pacote/executar" "${opcoes[@]}" -Xmx64m -cp "/data/local/tmp/medir/${jar##*/}" "$classe" \
      2>"$TRABALHO/tempo" | tr -d '\n')"
    printf '  saída "%s"; %s; %s; %s\n' "$saida" \
      "$(grep -E ' real ' "$TRABALHO/tempo" | tr -s ' ' | sed -E 's/^ //')" \
      "$(grep -E 'maximum resident set size' "$TRABALHO/tempo" | sed -E 's/^ +//')" \
      "$(grep -E 'peak memory footprint' "$TRABALHO/tempo" | sed -E 's/^ +//')"
  done
}

rm -rf "$TRABALHO" "$CONSTRUCAO_FRAMEWORK"
mkdir -p "$TRABALHO" "$(dirname "$EVIDENCIA")"
CAMINHOS_DO_LIBCORE=()
for jar in core-oj core-libart okhttp bouncycastle apache-xml core-icu4j conscrypt; do
  CAMINHOS_DO_LIBCORE+=("$CONSTRUCAO_BOOT_CLASSPATH/dex/$jar.jar")
done
{
  printf 'Framework no boot classpath (B.1), %s\n' "$(date -u '+%Y-%m-%d %H:%M:%S UTC')"
  printf 'Máquina: %s núcleos; limite %s; nice %s; commit %s\n' "$(sysctl -n hw.ncpu)" \
    "$NUCLEOS_MAX" "$PRIORIDADE_NICE" "$(git -C "$RAIZ" rev-parse --short HEAD)"
  medir_nucleos conversao "$TRABALHO" converter_framework
  grep -E '^(framework|fora do framework|  [a-z0-9+-]+:|referências|tempo total|disco|dex/)' \
    "$TRABALHO/conversao.log" | sed 's/^/  /'
  printf 'Disco do boot classpath em DEX (os jars do libcore saem comprimidos do d8):\n'
  for caminho in "${CAMINHOS_DO_LIBCORE[@]}" "$FRAMEWORK"; do
    stat -f '  %N %z bytes' "$caminho" | sed "s|$BASE_ART/||"
  done

  comprimir "$FRAMEWORK" "$TRABALHO/framework-comprimido.jar"
  stat -f '  cópia comprimida do framework.jar: %z bytes' "$TRABALHO/framework-comprimido.jar"
  compilar_programa "$RAIZ/tests/degrau-0-art-macos/vm/Ola.java" d05.Ola ola
  compilar_programa "$RAIZ/tests/degrau-b-framework-sem-janela/b1/ResolverActivityThread.java" \
    b1.ResolverActivityThread b1
  printf 'Início da VM: lançador do pacote, no espaço de nomes do Android, /usr/bin/time -l, -Xmx64m, nice %s, %s execuções\n' \
    "$PRIORIDADE_NICE" "$EXECUCOES"
  medir_inicio "Programa da D0.5, sem o framework" "$TRABALHO/ola.jar" d05.Ola
  medir_inicio "Programa da D0.5, com o framework" "$TRABALHO/ola.jar" d05.Ola "$FRAMEWORK"
  medir_inicio "Programa da D0.5, com a cópia comprimida do framework" "$TRABALHO/ola.jar" \
    d05.Ola "$TRABALHO/framework-comprimido.jar"
  medir_inicio "Programa da B.1, com o framework" "$TRABALHO/b1.jar" b1.ResolverActivityThread \
    "$FRAMEWORK"
} 2>&1 | tee "$EVIDENCIA"
rm -rf "$TRABALHO"
