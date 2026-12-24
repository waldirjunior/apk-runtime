#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Mede o Orca Mobile oficial (medir_degrau_5.py): os cinco campos de docs/qualidade.md, com o detalhe
# de cada um, sob a trava de trabalho pesado do começo ao fim e com a prioridade normal, a do app que
# o usuário abre. Leva cerca de 5 minutos. Requer o que scripts/testar compila.
#
#   tests/degrau-5-orca-tela-inicial/medir-degrau-5.sh ROTULO
#
# Saída em evidencias/degrau-5/medicoes-ROTULO.txt.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"

segurar_trava_pesada "$0" "$@"

[[ $# -eq 1 ]] || falha "uso: medir-degrau-5.sh ROTULO"
EVIDENCIA="$RAIZ/evidencias/degrau-5/medicoes-$1.txt"
mkdir -p "$(dirname "$EVIDENCIA")"
{
  printf 'Orca Mobile android-v0.0.78 (Degrau 5, %s), %s\n' "$1" "$(date -u '+%Y-%m-%d %H:%M:%S UTC')"
  printf 'Máquina: %s, macOS %s; commit %s; carga antes:%s\n' "$(sysctl -n machdep.cpu.brand_string)" \
    "$(sw_vers -productVersion)" "$(git -C "$RAIZ" rev-parse --short HEAD)" \
    "$(uptime | sed 's/.*averages*://')"
  /usr/bin/python3 -B "$RAIZ/tests/degrau-5-orca-tela-inicial/medir_degrau_5.py" tudo
  printf 'Carga depois:%s\n' "$(uptime | sed 's/.*averages*://')"
} 2>&1 | tee "$EVIDENCIA"
