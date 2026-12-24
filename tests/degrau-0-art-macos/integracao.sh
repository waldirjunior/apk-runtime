#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Teste de integração do Degrau 0, que a verificação local roda enquanto o Degrau estiver marcado
# como Concluído: os 10 programas do conjunto DEX de D0.1 no ART para macOS (o da ABI do JNI
# entrou no Degrau B, B.6), cada um com a saída
# esperada e código de saída zero (scripts/teste_conjunto_dex_art.py). O subconjunto dos testes do
# próprio ART roda na etapa de testes unitários da mesma verificação. Requer o que scripts/testar
# compila.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"

cd "$RAIZ/scripts"
limitado /usr/bin/python3 "$RAIZ/scripts/repetir_apos_suspensao.py" teste_conjunto_dex_art
