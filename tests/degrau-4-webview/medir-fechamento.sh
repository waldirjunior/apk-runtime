#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Mede o que uma página perde ao fechar o app e quanto o processo vive depois disso
# (medir_fechamento.py, que recebe as opções). Roda sob a trava de trabalho pesado e com a prioridade
# normal, a do app que o usuário fecha. Requer o que scripts/testar compila.
#
#   tests/degrau-4-webview/medir-fechamento.sh [--voltas 5] [--pausas 0,1,3,10] [--juntos 6]
#                                              [--jeito JANELA] [--pacote PASTA]
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"

segurar_trava_pesada "$0" "$@"
/usr/bin/python3 "$RAIZ/tests/degrau-4-webview/medir_fechamento.py" "$@"
