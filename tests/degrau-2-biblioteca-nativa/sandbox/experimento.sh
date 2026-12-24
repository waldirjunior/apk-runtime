#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# D2.9: compara App Sandbox com o perfil do Runtime (crates/host/src/sandbox/perfil.sb) neste Mac, com a sonda (sonda.c), o
# hello-kotlin, o hello-jni e, com --cef, o experimento do CEF da frente WebView. Requer scripts/testar.
#
#   tests/degrau-2-biblioteca-nativa/sandbox/experimento.sh ROTULO [--cef PASTA]
#
# Saída em evidencias/degrau-2/sandbox-ROTULO.txt.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../../scripts/lib/ambiente.sh"

[[ $# -ge 1 && $1 != -* ]] || falha "uso: experimento.sh ROTULO [--cef PASTA]"
EVIDENCIA="$RAIZ/evidencias/degrau-2/sandbox-$1.txt"
shift
[[ -x $SAIDA/pacote/executar ]] || falha "pacote ausente: rode scripts/empacotar"
for app in hello-kotlin hello-jni; do
  [[ -f $SAIDA/apps/$app/$app.apk ]] || falha "APK ausente: rode scripts/compilar-$app"
done

mkdir -p "$(dirname "$EVIDENCIA")"
leve /usr/bin/python3 -u "$RAIZ/tests/degrau-2-biblioteca-nativa/sandbox/experimento.py" "$@" |
  sed -e "s|$HOME|~|g" | tee "$EVIDENCIA"
