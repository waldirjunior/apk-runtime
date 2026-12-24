#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Degrau 1: de onde vem a memória do processo do app e quem o acorda parado (memoria_e_repouso.py),
# no mesmo hello-kotlin pelo lançador do pacote, em três casos: o dalvikvm da B.6 (sem desenho), o
# processo-do-app sem janela e com a janela nativa de teste. Os dois últimos rodam o MedicaoDaJanela.
#
#   tests/degrau-1-app-kotlin-em-janela/medir-memoria-e-repouso.sh ROTULO [EXECUCOES] [REPOUSO_S]
#
# Saída em evidencias/degrau-1/memoria-e-repouso-ROTULO.txt.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"

segurar_trava_pesada "$0" "$@"

[[ $# -ge 1 && $# -le 3 ]] || falha "uso: medir-memoria-e-repouso.sh ROTULO [EXECUCOES] [REPOUSO_S]"
EXECUCOES="${2:-3}"
REPOUSO_S="${3:-60}"
TRABALHO="$SAIDA/medir-memoria-e-repouso"
EVIDENCIA="$RAIZ/evidencias/degrau-1/memoria-e-repouso-$1.txt"
APK="$SAIDA/apps/hello-kotlin/hello-kotlin.apk"
SERVICOS="$SAIDA/services/dex"

[[ -x $SAIDA/pacote/executar ]] || falha "pacote ausente: rode scripts/empacotar"
[[ -f $APK ]] || falha "APK ausente: rode scripts/compilar-hello-kotlin"
[[ -f $SERVICOS/servicos-testes.jar ]] || falha "serviços ausentes: rode scripts/compilar-servicos"

rm -rf "$TRABALHO"
mkdir -p "$TRABALHO/instalacao" "$(dirname "$EVIDENCIA")"
cp "$APK" "$TRABALHO/instalacao/base.apk"
printf '{"pacote": "apkruntime.hello", "uid": 10000}\n' >"$TRABALHO/instalacao/instalacao.json"

# medir CLASSE [opção do lançador]
medir() {
  local classe="$1"
  shift
  /usr/bin/python3 -I "$RAIZ/tests/degrau-1-app-kotlin-em-janela/memoria_e_repouso.py" \
    "$EXECUCOES" "$REPOUSO_S" -- nice -n "$PRIORIDADE_NICE" taskpolicy -c utility \
    "$SAIDA/pacote/executar" --raiz-leitura "/data/local/tmp/servicos=$SERVICOS" \
    --instalacao "$TRABALHO/instalacao" --framework "$@" -Xmx128m \
    -cp /data/local/tmp/servicos/servicos.jar:/data/local/tmp/servicos/servicos-testes.jar \
    "apkruntime.servicos.$classe" /data/app/apkruntime.hello/base.apk
}

{
  printf 'Memória e repouso do processo do app (Degrau 1, %s), %s\n' "$1" \
    "$(date -u '+%Y-%m-%d %H:%M:%S UTC')"
  printf 'Commit %s; %s execuções por caso, %s s de repouso; memória do Mac: %s; %s\n' \
    "$(git -C "$RAIZ" rev-parse --short HEAD)" "$EXECUCOES" "$REPOUSO_S" \
    "$(memory_pressure | tail -1)" "$(sysctl -n vm.swapusage)"
  printf 'dalvikvm, sem desenho (B.6, TestesDaAtividade)\n'
  medir TestesDaAtividade
  printf 'processo-do-app --sem-janela (MedicaoDaJanela)\n'
  medir MedicaoDaJanela --sem-janela
  printf 'processo-do-app --janela-de-teste (MedicaoDaJanela)\n'
  medir MedicaoDaJanela --janela-de-teste
} 2>&1 | tee "$EVIDENCIA"
rm -rf "$TRABALHO"
