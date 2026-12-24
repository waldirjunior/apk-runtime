#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Teste de integração do Degrau B, que a verificação local roda quando o Degrau estiver marcado como
# Concluído: o hello-kotlin numa Instalação nova, pelo lançador do pacote do Runtime
# (scripts/executar-art), até Activity.onResume, com os marcadores do ciclo de vida na ordem, a
# árvore de Views com o texto, o botão e o campo postos no display, a preferência gravada na
# Instalação e o processo parado no Looper até o encerramento; a segunda execução na mesma
# Instalação lê a preferência gravada pela primeira (scripts/teste_atividade.py). Requer o que
# scripts/testar compila.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"

cd "$RAIZ/scripts"
limitado /usr/bin/python3 "$RAIZ/scripts/repetir_apos_suspensao.py" teste_atividade
