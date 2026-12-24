#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Teste de integração do Degrau 1, que a verificação local roda quando o Degrau estiver marcado como
# Concluído: três vezes seguidas, o hello-kotlin instalado e aberto pelo comando do Runtime, com
# clique, texto com acentos e a janela redimensionada, até a janela fechar e a Instalação ser
# removida (integracao_do_app.py). Requer o que scripts/testar compila.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"

cd "$RAIZ/tests/degrau-1-app-kotlin-em-janela"
limitado /usr/bin/python3 "$RAIZ/scripts/repetir_apos_suspensao.py" integracao_do_app
