#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# A abertura a frio de docs/qualidade.md: a primeira execução depois de reiniciar a máquina, do comando
# à tela completa. Mede o Orca Mobile e, em seguida, o rn-template, que já encontra na memória os
# arquivos do Runtime. Roda sozinho, sem pergunta e sem tomar o foco.
#
#   tests/degrau-3-react-native/medir-abertura-a-frio.sh
#
# Na primeira vez, e sempre que o pacote do Runtime mudar, instala os dois apps e os abre uma vez, para o
# macOS conferir o código, e pede para reiniciar. Depois de cada reinicialização, acrescenta uma medida a
# evidencias/degrau-6/abertura-a-frio.txt, e mostra a mediana das que há deste pacote: a que vale é a de
# três. Recusa se o app já abriu nesta inicialização, porque a segunda execução não é fria. Antes de
# medir, espera a carga da inicialização baixar, por até 5 minutos.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"

segurar_trava_pesada "$0" "$@"

EVIDENCIA="$RAIZ/evidencias/degrau-6/abertura-a-frio.txt"
PREPARO="$SAIDA/abertura-a-frio"
CARGA_MAXIMA=3
commit="$(cut -c1-7 "$SAIDA/pacote/commit")"
inicializacao="$(sysctl -n kern.boottime | sed 's/.*{ sec = \([0-9]*\).*/\1/')"

# abrir PROGRAMA: uma abertura do app que o programa mede, na Instalação que fica entre as reinicializações.
abrir() {
  /usr/bin/python3 -B "$RAIZ/tests/$1" abertura 1 --raiz "$PREPARO/Instalacoes"
}
ORCA=degrau-5-orca-tela-inicial/medir_degrau_5.py
RN=degrau-3-react-native/medir_degrau_3.py

if [[ "$(cat "$PREPARO/pacote" 2>/dev/null)" != "$(cat "$SAIDA/pacote/commit")" ]]; then
  rm -rf "$PREPARO"
  mkdir -p "$PREPARO/Instalacoes"
  abrir "$ORCA" >/dev/null
  abrir "$RN" >/dev/null
  cp "$SAIDA/pacote/commit" "$PREPARO/pacote"
  printf '%s\n' "$inicializacao" >"$PREPARO/inicializacao"
  printf 'Preparado com o pacote de %s. Reinicie o Mac e rode este script de novo, três vezes.\n' "$commit"
  exit 0
fi
[[ "$(cat "$PREPARO/inicializacao")" != "$inicializacao" ]] ||
  falha "o app já abriu desde a última inicialização: reinicie a máquina e rode de novo"

carga() {
  sysctl -n vm.loadavg | awk '{ print int($2) }'
}
for _ in {1..30}; do
  (($(carga) >= CARGA_MAXIMA)) || break
  sleep 10
done
printf '%s\n' "$inicializacao" >"$PREPARO/inicializacao"
mkdir -p "$(dirname "$EVIDENCIA")"
{
  printf '%s, %s s depois de iniciar a máquina, carga%s, pacote %s\n' \
    "$(date -u '+%Y-%m-%d %H:%M:%S UTC')" "$(($(date +%s) - inicializacao))" \
    "$(uptime | sed 's/.*averages*://')" "$commit"
  printf 'Orca Mobile, a frio:\n'
  abrir "$ORCA"
  printf 'rn-template, em seguida:\n'
  abrir "$RN"
} 2>&1 | tee -a "$EVIDENCIA"

# As medidas do Orca Mobile com este pacote, uma por reinicialização.
awk -v pacote="pacote $commit" '
  / depois de iniciar a máquina/ { deste = index($0, pacote) > 0 }
  deste && /mediana até a tela inicial completa/ { print $(NF - 1) }' "$EVIDENCIA" | sort -n |
  awk '{ v[NR] = $1 } END { printf "Orca Mobile a frio, %d medida(s) deste pacote: mediana de %.2f s (meta: até 3 s)\n", NR,
    NR % 2 ? v[(NR + 1) / 2] : (v[NR / 2] + v[NR / 2 + 1]) / 2 }'
