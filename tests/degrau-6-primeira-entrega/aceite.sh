#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Os passos do aceite da Primeira entrega que um programa faz sozinho (aceite.py;
# docs/roadmap/aceite-da-primeira-entrega.md), sob a trava de trabalho pesado. Os que só conferem rodam
# juntos; o de uso mede, e roda depois, sozinho e com a prioridade normal. Requer o que scripts/testar
# compila e o Orca instalado.
#
#   tests/degrau-6-primeira-entrega/aceite.sh [MINUTOS_DE_USO]    o padrão é 1; o do aceite, 10
#
# Saída em saida/integracao-degrau-6/aceite.txt. Sai com erro se algum passo falhar.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"

segurar_trava_pesada "$0" "$@"

[[ $# -le 1 && ${1:-1} =~ ^[0-9]+$ ]] || falha "uso: aceite.sh [MINUTOS_DE_USO]"
MINUTOS="${1:-1}"
PROGRAMA="$RAIZ/tests/degrau-6-primeira-entrega/aceite.py"
PASTA="$SAIDA/integracao-degrau-6"
RESULTADO="$PASTA/aceite.txt"
JUNTOS=(rede reabrir atualizar remover)
mkdir -p "$PASTA"

printf 'Aceite da Primeira entrega, %s; macOS %s; pacote %.7s\n' "$(date -u '+%Y-%m-%d %H:%M:%S UTC')" \
  "$(sw_vers -productVersion)" "$(cat "$SAIDA/pacote/commit")" | tee "$RESULTADO"
espera=()
for passo in "${JUNTOS[@]}"; do
  limitado /usr/bin/python3 -B "$PROGRAMA" "$passo" >"$PASTA/aceite-$passo.txt" 2>&1 &
  espera+=($!)
done
falhou=0
for i in "${!JUNTOS[@]}"; do
  situacao=0
  wait "${espera[$i]}" || situacao=$?
  ((situacao == 0)) || falhou=1
  {
    printf '\n%s: %s\n' "${JUNTOS[$i]}" "$( ((situacao == 0)) && printf passou || printf FALHOU)"
    cat "$PASTA/aceite-${JUNTOS[$i]}.txt"
  } | tee -a "$RESULTADO"
done
printf '\nuso, %s min, carga antes:%s\n' "$MINUTOS" "$(uptime | sed 's/.*averages*://')" | tee -a "$RESULTADO"
/usr/bin/python3 -B "$PROGRAMA" uso --minutos "$MINUTOS" 2>&1 | tee -a "$RESULTADO" || falhou=1
((falhou == 0)) || falha "algum passo do aceite falhou; a saída está em ${RESULTADO/#$RAIZ/<raiz>}"
printf '\nTODOS OS PASSOS AUTOMÁTICOS PASSARAM\n' | tee -a "$RESULTADO"
