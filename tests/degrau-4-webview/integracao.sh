#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Teste de integração do Degrau 4, que a verificação local roda quando o Degrau estiver marcado como
# Concluído: três vezes seguidas, o hello-webview instalado e aberto pelo comando do Runtime, com texto
# digitado na página, até a janela fechar sem deixar processo e a Instalação ser removida
# (integracao_do_app.py). Requer o que scripts/testar compila.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"

cd "$RAIZ/tests/degrau-4-webview"
limitado /usr/bin/python3 "$RAIZ/scripts/repetir_apos_suspensao.py" integracao_do_app
