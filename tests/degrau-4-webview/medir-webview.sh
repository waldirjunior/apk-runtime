#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Degrau 4, D4.10: a memória, a CPU parado e o fim do hello-webview, somando o processo do app e os
# auxiliares do CEF (processos_do_webview.py), com a janela nativa de teste.
#
#   tests/degrau-4-webview/medir-webview.sh ROTULO [EXECUCOES] [REPOUSO_S]
#
# Saída em evidencias/degrau-4/medicoes-ROTULO.txt.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"

[[ $# -ge 1 && $# -le 3 ]] || falha "uso: medir-webview.sh ROTULO [EXECUCOES] [REPOUSO_S]"
segurar_trava_pesada "$0" "$@"
EXECUCOES="${2:-3}"
REPOUSO_S="${3:-60}"
TRABALHO="$SAIDA/medir-webview"
EVIDENCIA="$RAIZ/evidencias/degrau-4/medicoes-$1.txt"
APK="$SAIDA/apps/hello-webview/hello-webview.apk"
PACOTE="apkruntime.hellowebview"
SERVICOS="$SAIDA/services/dex"

[[ -x $SAIDA/pacote/executar ]] || falha "pacote ausente: rode scripts/empacotar"
[[ -f $APK ]] || falha "APK ausente: rode scripts/compilar-hello-webview"

rm -rf "$TRABALHO"
mkdir -p "$TRABALHO/instalacao" "$(dirname "$EVIDENCIA")"
cp "$APK" "$TRABALHO/instalacao/base.apk"
printf '{"pacote": "%s", "uid": 10000}\n' "$PACOTE" >"$TRABALHO/instalacao/instalacao.json"
{
  printf 'hello-webview parado e no fim (Degrau 4, %s), %s\n' "$1" "$(date -u '+%Y-%m-%d %H:%M:%S UTC')"
  printf 'Commit %s; %s execuções, %s s de repouso; %s; carga %s\n' \
    "$(git -C "$RAIZ" rev-parse --short HEAD)" "$EXECUCOES" "$REPOUSO_S" \
    "$(memory_pressure | tail -1)" "$(sysctl -n vm.loadavg)"
  printf 'Pacote do Runtime: %s, dos quais %s da pasta do CEF (du)\n' \
    "$(du -sh "$SAIDA/pacote" | cut -f1)" "$(du -sh "$SAIDA/pacote/system/bin/cef" | cut -f1)"
  /usr/bin/python3 "$RAIZ/tests/degrau-4-webview/processos_do_webview.py" \
    "$EXECUCOES" "$REPOUSO_S" "$TRABALHO/erros.txt" "$TRABALHO/instalacao/dados/fechar" -- \
    nice -n "$PRIORIDADE_NICE" taskpolicy -c utility \
    "$SAIDA/pacote/executar" --raiz-leitura "/data/local/tmp/servicos=$SERVICOS" \
    --instalacao "$TRABALHO/instalacao" --framework --janela-de-teste -Xmx128m \
    -cp /data/local/tmp/servicos/servicos.jar:/data/local/tmp/servicos/servicos-testes.jar \
    apkruntime.servicos.RoteiroDoWebView "/data/app/$PACOTE/base.apk" "/data/data/$PACOTE/fechar"
} 2>&1 | tee "$EVIDENCIA"
rm -rf "$TRABALHO"
