#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Teste de integração do Degrau 6, que a verificação local roda quando o Degrau estiver marcado como
# Concluído: o pareamento e o terminal (pareamento.sh) e os quadros por segundo da saída contínua
# (medir-saida-continua.sh). Requer o que scripts/testar compila e o Orca instalado.
set -euo pipefail
PASTA="$(cd "$(dirname "$0")" && pwd -P)"
"$PASTA/pareamento.sh"
"$PASTA/medir-saida-continua.sh"
