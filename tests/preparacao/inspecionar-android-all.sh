#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# P.5: lista o conteúdo do android-all baixado e converte uma amostra e o jar inteiro para DEX com o
# d8 do SDK. Grava as saídas em evidencias/preparacao/android-all/.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"

JAR="$FONTES/maven/org.robolectric/android-all-16-robolectric-13921718-2.jar"
EVIDENCIAS="$RAIZ/evidencias/preparacao/android-all"
TRABALHO="$SAIDA/android-all"
[[ -f $JAR ]] || falha "android-all ausente: rode scripts/baixar-binarios"

rm -rf "$TRABALHO"
mkdir -p "$TRABALHO/amostra" "$EVIDENCIAS"

anonimizar() {
  LC_ALL=C sed -e "s|$RAIZ|<raiz>|g" -e "s|$HOME|~|g"
}

etapa "Conteúdo"
{
  printf 'Arquivo: %s\nSHA-256: %s\n\n' "${JAR#"$RAIZ"/}" "$(shasum -a 256 "$JAR" | cut -d' ' -f1)"
  limitado /usr/bin/python3 -I "$RAIZ/tests/preparacao/inspecionar_android_all.py" "$JAR"
} | anonimizar | tee "$EVIDENCIAS/conteudo.txt"

converter() {
  local entrada="$1" saida="$2" inicio fim
  inicio="$(date +%s)"
  limitado "$ANDROID_BUILD_TOOLS/d8" --release --min-api 36 --thread-count "$THREADS_JVM" \
    --lib "$JAVA_HOME" --output "$saida" "$entrada" 2>&1 | grep -v '^Picked up' || true
  fim="$(date +%s)"
  printf 'tempo: %s s\n' "$((fim - inicio))"
}

cabecalho_dex() {
  set +o pipefail
  limitado "$ANDROID_BUILD_TOOLS/dexdump" -f "$1" 2>/dev/null | head -40 | LC_ALL=C awk -F': *' -v campo="$2" '$1 ~ campo {print $2}'
}

resumo_dex() {
  local arquivo total=0 classes
  for arquivo in "$1"/classes*.dex; do
    classes="$(cabecalho_dex "$arquivo" '^class_defs_size')"
    printf '  %s: %s bytes, %s classes, versão %s\n' "$(basename "$arquivo")" "$(stat -f %z "$arquivo")" \
      "$classes" "$(cabecalho_dex "$arquivo" '^magic')"
    total=$((total + classes))
  done
  printf '  total de definições de classe: %s\n' "$total"
}

etapa "d8: amostra"
{
  (cd "$TRABALHO/amostra" && unzip -q "$JAR" 'android/os/*' 'android/app/Activity*' 'dalvik/system/*' \
    'libcore/io/*' 'java/lang/*')
  (cd "$TRABALHO/amostra" && zip -qr ../amostra.jar .)
  printf 'Amostra: android.os, android.app.Activity*, dalvik.system, libcore.io e as java.lang.* do core-libart; %s classes\n' \
    "$(find "$TRABALHO/amostra" -name '*.class' | wc -l | tr -d ' ')"
  printf 'd8 %s --release --min-api 36 --lib <JDK 17>\n' \
    "$(limitado "$ANDROID_BUILD_TOOLS/d8" --version 2>/dev/null | grep -v '^Picked up' | head -1)"
  mkdir -p "$TRABALHO/dex-amostra"
  converter "$TRABALHO/amostra.jar" "$TRABALHO/dex-amostra"
  resumo_dex "$TRABALHO/dex-amostra"

  etapa "d8: jar inteiro"
  mkdir -p "$TRABALHO/dex-completo"
  converter "$JAR" "$TRABALHO/dex-completo"
  resumo_dex "$TRABALHO/dex-completo"
} 2>&1 | anonimizar | tee "$EVIDENCIAS/d8.txt"
