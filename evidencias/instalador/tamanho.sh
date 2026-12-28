#!/bin/bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# O tamanho de um pacote pronto, por parte, em bytes: aberto, em tar.xz e em zip. Duas partes por vez. O
# pacote não é tocado: a medida é num clone ao lado dele, apagado no fim.
#
#   taskpolicy -b evidencias/instalador/tamanho.sh PACOTE
set -euo pipefail
[[ $# -eq 1 && -f $1/commit ]] || {
  echo "uso: tamanho.sh PACOTE" >&2
  exit 2
}
PACOTE="$(cd "$1" && pwd)"
PASTA="$(mktemp -d "$PACOTE.tamanho.XXXXXX")"
trap 'rm -rf "$PASTA"' EXIT
mkdir -p "$PASTA/resto"
cd "$PASTA"
cp -c -R "$PACOTE/." resto/
printf 'commit do pacote: %s\n' "$(cat resto/commit)"
mkdir cef framework recursos
mv resto/system/bin/cef cef/
mv resto/system/framework/framework.jar framework/
mv resto/system/framework/framework-res.apk recursos/

medir() {
  local aberto xz zip
  aberto="$(find "$1" -type f -exec stat -f %z {} + | awk '{s+=$1} END{printf "%d", s}')"
  xz="$(tar -cf - "$1" | xz -6 -T1 | wc -c)"
  zip="$(zip -q -r - "$1" | wc -c)"
  printf '%s aberto %d tar.xz %d zip %d\n' "$1" "$aberto" "$xz" "$zip"
}
export -f medir
printf '%s\n' cef framework resto recursos | xargs -P 2 -I{} bash -c 'medir {}' | sort | tee partes.txt
awk '{a+=$3; x+=$5; z+=$7} END{printf "soma aberto %d tar.xz %d zip %d\n", a, x, z}' partes.txt
