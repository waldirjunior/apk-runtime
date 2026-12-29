#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Quanto o DMG de scripts/gerar-dmg ocupa instalado e quanto leva a primeira instalação do Runtime, num
# volume APFS só para isso. Nada é instalado para o usuário, e nada fica montado.
#
#   evidencias/instalador/pacote.sh
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"

segurar_trava_pesada "$0" "$@"

temporaria="$(mktemp -d /private/tmp/apk-runtime-medida.XXXXXX)"
terminar() {
  local volume
  for volume in dmg disco; do
    hdiutil detach "$temporaria/$volume" >/dev/null 2>&1 ||
      hdiutil detach -force "$temporaria/$volume" >/dev/null 2>&1 || true
  done
  rm -rf "$temporaria"
}
trap terminar EXIT
mkdir "$temporaria/dmg" "$temporaria/disco"
dmg="$SAIDA/dmg/APK-Runtime-$(cat "$RAIZ/compilacao/pacote/versao").dmg"
cp -c "$dmg" "$temporaria/baixado.dmg"
hdiutil attach -nobrowse -noautoopen -readonly -noverify -mountpoint "$temporaria/dmg" \
  "$temporaria/baixado.dmg" >/dev/null
hdiutil create -type SPARSE -fs APFS -size 3g -volname Medida "$temporaria/disco.sparseimage" >/dev/null
hdiutil attach -nobrowse -noautoopen -mountpoint "$temporaria/disco" \
  "$temporaria/disco.sparseimage" >/dev/null

usado() {
  sync
  df -k "$temporaria/disco" | awk 'NR == 2 { print $3 }'
}

vazio="$(usado)"
comeco="$(date +%s)"
cp -R "$temporaria/dmg/APK Runtime.app" "$temporaria/disco/"
copiado="$(usado)"
meio="$(date +%s)"
"$temporaria/disco/APK Runtime.app/Contents/Resources/Runtime/apk-runtime" \
  --raiz "$temporaria/disco/Instalacoes" --lancadores "$temporaria/disco/Lancadores" \
  --runtimes "$temporaria/disco/Runtime" runtime instalar >/dev/null 2>&1
instalado="$(usado)"
fim="$(date +%s)"
printf 'download: %s bytes\n' "$(stat -f %z "$dmg")"
printf 'o app, copiado do DMG: %s MB, em %s s\n' "$(((copiado - vazio) * 1024 / 1000000))" \
  "$((meio - comeco))"
printf 'a mais, com o Runtime instalado: %s MB, em %s s\n' \
  "$(((instalado - copiado) * 1024 / 1000000))" "$((fim - meio))"
