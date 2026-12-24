#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Teste de integração do Degrau 5, que a verificação local roda quando o Degrau estiver marcado como
# Concluído: o APK oficial do Orca Mobile, conferido pelo SHA-256 de fontes.json, instalado, aberto e
# percorrido pelo comando do Runtime (integracao_do_app.py). Requer o que scripts/testar compila.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"
# shellcheck source=scripts/lib/fontes.sh
source "$RAIZ/scripts/lib/fontes.sh"

ter_opcionais aplicativos/ || exit 0
cd "$RAIZ/tests/degrau-5-orca-tela-inicial"
if [[ ! -d referencias ]] && ! clone_de_quem_mantem; then
  printf 'pulado: as imagens de referência do Orca Mobile não ficam no repositório\n'
  exit 0
fi
limitado /usr/bin/python3 "$RAIZ/scripts/repetir_apos_suspensao.py" integracao_do_app
