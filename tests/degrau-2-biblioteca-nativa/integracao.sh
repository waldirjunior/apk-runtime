#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Teste de integração do Degrau 2, que a verificação local roda quando o Degrau estiver marcado como
# Concluído: o hello-jni instalado e aberto pelo comando do Runtime, com as bibliotecas nativas
# carregadas pelo SoLoader e o executável assinado com hardened runtime (integracao_do_app.py). Requer
# o que scripts/testar compila.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"

cd "$RAIZ/tests/degrau-2-biblioteca-nativa"
limitado /usr/bin/python3 "$RAIZ/scripts/repetir_apos_suspensao.py" integracao_do_app
