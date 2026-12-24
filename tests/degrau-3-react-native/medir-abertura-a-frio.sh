#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# A abertura a frio de docs/qualidade.md: a primeira execução do rn-template depois de reiniciar a
# máquina, do comando ao primeiro quadro com o React Native. Roda sozinho, sem pergunta e sem tomar o
# foco, e acrescenta uma linha com o resultado. A medida é a mediana de três: reinicie e rode três
# vezes.
#
#   tests/degrau-3-react-native/medir-abertura-a-frio.sh
#
# Recusa se nesta inicialização da máquina ele já rodou, porque a segunda execução não é fria. Antes de
# medir, espera a carga da inicialização baixar, por até 5 minutos. Saída em
# evidencias/degrau-3/abertura-a-frio.txt.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"

segurar_trava_pesada "$0" "$@"

EVIDENCIA="$RAIZ/evidencias/degrau-3/abertura-a-frio.txt"
MARCA="$SAIDA/abertura-a-frio.inicializacao"
CARGA_MAXIMA=3
inicializacao="$(sysctl -n kern.boottime | sed 's/.*{ sec = \([0-9]*\).*/\1/')"
[[ "$(cat "$MARCA" 2>/dev/null)" != "$inicializacao" ]] ||
  falha "o app já foi medido desde a última inicialização: reinicie a máquina e rode de novo"

carga() {
  sysctl -n vm.loadavg | awk '{ print int($2) }'
}
for _ in {1..30}; do
  (($(carga) >= CARGA_MAXIMA)) || break
  sleep 10
done
printf '%s\n' "$inicializacao" >"$MARCA"
mkdir -p "$(dirname "$EVIDENCIA")"
{
  printf '%s, %s s depois de iniciar a máquina, carga%s, commit %s\n' \
    "$(date -u '+%Y-%m-%d %H:%M:%S UTC')" "$(($(date +%s) - inicializacao))" \
    "$(uptime | sed 's/.*averages*://')" "$(git -C "$RAIZ" rev-parse --short HEAD)"
  /usr/bin/python3 -B "$RAIZ/tests/degrau-3-react-native/medir_degrau_3.py" abertura 1
} 2>&1 | tee -a "$EVIDENCIA"
