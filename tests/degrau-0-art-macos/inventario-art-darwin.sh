#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# D0.2: tenta aplicar os patches de art-darwin sobre os fontes do Android 16, sem alterar nada, e
# grava o resultado em evidencias/degrau-0/inventario/aplicacao-dos-patches.txt.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"

ART_DARWIN="$FONTES/repositorios/art-darwin"
EVIDENCIA="$RAIZ/evidencias/degrau-0/inventario/aplicacao-dos-patches.txt"
[[ -d $ART_DARWIN/.git ]] || falha "art-darwin ausente: rode scripts/baixar-repositorios"
[[ -d $FONTES/aosp/art/.git ]] || falha "fontes do AOSP ausentes: rode scripts/baixar-aosp"
mkdir -p "$(dirname "$EVIDENCIA")"
limitado /usr/bin/python3 -I "$RAIZ/tests/degrau-0-art-macos/inventario_art_darwin.py" \
  "$ART_DARWIN" "$FONTES/aosp" | tee "$EVIDENCIA"
