#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Inventário do Degrau B: métodos nativos do framework, o que a biblioteca de runtime de hospedeiro
# do AOSP registra e o que o caminho até onResume alcança (inventario_nativos.py). Requer
# scripts/compilar-framework e frameworks/base baixado. Saída em
# evidencias/degrau-b/inventario/nativos.txt.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"
# shellcheck source=scripts/lib/arvore-aosp.sh
source "$RAIZ/scripts/lib/arvore-aosp.sh"

FRAMEWORKS_BASE="$FONTES/aosp/frameworks/base"
EVIDENCIA="$RAIZ/evidencias/degrau-b/inventario/nativos.txt"
[[ -f $CONSTRUCAO_FRAMEWORK/classes.jar ]] || falha "framework ausente: rode scripts/compilar-framework"
[[ -d $FRAMEWORKS_BASE/.git ]] || falha "frameworks/base ausente: rode scripts/baixar-aosp"
mkdir -p "$(dirname "$EVIDENCIA")"
{
  printf 'Gerado em %s; frameworks/base em %s\n' "$(date -u '+%Y-%m-%d %H:%M:%S UTC')" \
    "$(git -C "$FRAMEWORKS_BASE" rev-parse --short=12 HEAD)"
  limitado /usr/bin/python3 -I "$RAIZ/tests/degrau-b-framework-sem-janela/inventario_nativos.py" \
    "$CONSTRUCAO_FRAMEWORK/classes.jar" "$CONSTRUCAO_BOOT_CLASSPATH/jar" "$FRAMEWORKS_BASE"
} | tee "$EVIDENCIA"
