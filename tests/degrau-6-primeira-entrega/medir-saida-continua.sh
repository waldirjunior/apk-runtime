#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Mede quantas vezes por segundo a página do terminal se redesenha com a saída contínua
# (medir_saida_continua.py), e falha com 30 ou menos. Roda sob a trava de trabalho pesado e com a
# prioridade normal, a do app que o usuário abre: com a prioridade baixa dos testes, o macOS atrasa os
# temporizadores do app e do servidor, e a medida seria a da prioridade, de 16 a 19 quadros em vez de 60.
# Leva cerca de 30 segundos. Requer o que scripts/testar compila e o Orca instalado; sem ele, a medida é
# pulada com aviso.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"
# shellcheck source=scripts/lib/fontes.sh
source "$RAIZ/scripts/lib/fontes.sh"

segurar_trava_pesada "$0" "$@"

ter_opcionais aplicativos/ || exit 0
cd "$RAIZ/tests/degrau-6-primeira-entrega"
/usr/bin/python3 "$RAIZ/scripts/repetir_apos_suspensao.py" medir_saida_continua
