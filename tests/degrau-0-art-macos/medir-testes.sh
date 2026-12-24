#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# D0.7: mede o conjunto DEX de D0.1 e o subconjunto dos testes do ART no macOS: tempo de parede,
# uso de núcleos (scripts/lib/nucleos.sh, como em P.7) e pico de memória residente entre os
# processos da carga (/usr/bin/time -l). O subconjunto é medido frio (run-tests compilados do zero)
# e quente (run-tests já compilados), com o tempo de cada teste. Requer scripts/compilar-dex-testes,
# scripts/compilar-art e scripts/compilar-boot-classpath. Saída em
# evidencias/degrau-0/d0.7-medicoes.txt.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"
# shellcheck source=scripts/lib/nucleos.sh
source "$RAIZ/scripts/lib/nucleos.sh"

segurar_trava_pesada "$0" "$@"

TRABALHO="$SAIDA/medir-testes"
EVIDENCIA="$RAIZ/evidencias/degrau-0/d0.7-medicoes.txt"

conjunto_dex() {
  limitado /usr/bin/time -l /usr/bin/python3 -m unittest discover --start-directory "$RAIZ/scripts" \
    --pattern teste_conjunto_dex_art.py
}

subconjunto() {
  limitado /usr/bin/time -l /usr/bin/python3 "$RAIZ/scripts/subconjunto_art.py"
}

pico_de_memoria() {
  awk '/maximum resident set size/ { printf "  pico de memória residente: %.0f MB\n", $1 / 1048576 }' \
    "$TRABALHO/$1.log"
}

rm -rf "$TRABALHO"
mkdir -p "$TRABALHO" "$(dirname "$EVIDENCIA")"
{
  printf 'Conjunto DEX e subconjunto dos testes do ART no macOS (D0.7), %s\n' \
    "$(date -u '+%Y-%m-%d %H:%M:%S UTC')"
  printf 'Máquina: %s núcleos; limite %s; nice %s; commit %s\n' "$(sysctl -n hw.ncpu)" \
    "$NUCLEOS_MAX" "$PRIORIDADE_NICE" "$(git -C "$RAIZ" rev-parse --short HEAD)"
  medir_nucleos conjunto-dex "$TRABALHO" conjunto_dex
  pico_de_memoria conjunto-dex
  rm -rf "$SAIDA/testes-art"
  medir_nucleos subconjunto-frio "$TRABALHO" subconjunto
  pico_de_memoria subconjunto-frio
  medir_nucleos subconjunto-quente "$TRABALHO" subconjunto
  pico_de_memoria subconjunto-quente
  printf 'Cada teste na medida quente (6 ao mesmo tempo):\n'
  grep -E '^(passa|não passa) ' "$TRABALHO/subconjunto-quente.log" | sed 's/^/  /'
  grep -E 'testes passam' "$TRABALHO/subconjunto-quente.log" | sed 's/^/  /'
} 2>&1 | tee "$EVIDENCIA"
rm -rf "$TRABALHO"
