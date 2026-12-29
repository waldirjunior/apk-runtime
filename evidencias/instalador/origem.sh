#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Lê o GitHub de verdade uma vez, sem conta: liga um app ao endereço dado e procura versão nova, sem
# baixar o APK (DI.7). O app é um APK de teste com o pacote e a versão dados, numa pasta temporária: nada
# é instalado para o usuário. São três pedidos ao GitHub, dos 60 que ele aceita por hora sem conta.
#
#   evidencias/instalador/origem.sh ENDEREÇO PACOTE VERSÃO
#
# Requer o pacote do Runtime e o hello-kotlin, que scripts/testar monta.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"

[[ $# -eq 3 ]] || falha "uso: evidencias/instalador/origem.sh ENDEREÇO PACOTE VERSÃO"
pasta="$(mktemp -d)"
trap 'rm -rf "$pasta"' EXIT

PYTHONPATH="$RAIZ/scripts" /usr/bin/python3 - "$pasta" "$2" "$3" <<'PY'
import sys
from pathlib import Path

from apk_de_teste import assinar, chave_de_depuracao, montar

pasta, pacote, versao = Path(sys.argv[1]), sys.argv[2], sys.argv[3]
assinar(montar(pasta, "Teste", 1, versao, pacote), pasta / "teste.apk", chave_de_depuracao())
PY

comando() {
  printf '$ apk-runtime %s\n' "${*//$pasta/TEMPORÁRIA}"
  "$SAIDA/pacote/apk-runtime" --raiz "$pasta/Instalacoes" "$@" 2>&1 | sed "s|$pasta|TEMPORÁRIA|g"
}

comando instalar "$pasta/teste.apk"
comando origem ligar "$2" "$1"
comando origem procurar "$2"
printf '\no que ficou guardado:\n'
cat "$pasta/Instalacoes/$2/origem.json"
