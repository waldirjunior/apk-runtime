#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Teste de integração do Degrau J, que a verificação local roda quando o Degrau estiver marcado como
# Concluído: o Orca Mobile oficial, parado na tela inicial, dentro do teto de instruções
# (parado_do_orca.py). Requer o que scripts/testar compila.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"
# shellcheck source=scripts/lib/fontes.sh
source "$RAIZ/scripts/lib/fontes.sh"

ter_opcionais aplicativos/ || exit 0
cd "$RAIZ/tests/degrau-j-java-mais-rapido"
limitado /usr/bin/python3 "$RAIZ/scripts/repetir_apos_suspensao.py" parado_do_orca
