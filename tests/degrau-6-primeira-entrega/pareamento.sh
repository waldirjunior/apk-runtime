#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Teste do pareamento e do terminal do Degrau 6, que a verificação local roda quando o Degrau estiver
# marcado como Concluído: o Orca Mobile oficial contra um servidor do Orca isolado (pareamento.py).
# Requer o que scripts/testar compila e o Orca instalado; sem ele, o teste é pulado com aviso.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"
# shellcheck source=scripts/lib/fontes.sh
source "$RAIZ/scripts/lib/fontes.sh"

ter_opcionais aplicativos/ || exit 0
limitado /usr/bin/python3 "$RAIZ/tests/degrau-6-primeira-entrega/pareamento.py"
