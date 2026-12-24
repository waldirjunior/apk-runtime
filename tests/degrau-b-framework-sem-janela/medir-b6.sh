#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# B.6: mede o hello-kotlin pelo lançador do pacote do Runtime (scripts/empacotar), cinco execuções
# numa Instalação nova, com a prioridade de `limitado` e o /usr/bin/time -l (medir_b6.py): da linha
# de comando até o marcador Activity.onResume e até a Activity ociosa com o layout feito
# (TestesDaAtividade), a memória residente no pico, a memória residente e o uso de CPU do processo
# parado no Looper por 5 s, e o tamanho do pacote. A mediana sai no fim.
#
#   tests/degrau-b-framework-sem-janela/medir-b6.sh ROTULO
#
# Saída em evidencias/degrau-b/b6-medicoes-ROTULO.txt.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"

segurar_trava_pesada "$0" "$@"

[[ $# -eq 1 ]] || falha "uso: medir-b6.sh ROTULO"
TRABALHO="$SAIDA/medir-b6"
EVIDENCIA="$RAIZ/evidencias/degrau-b/b6-medicoes-$1.txt"
APK="$SAIDA/apps/hello-kotlin/hello-kotlin.apk"
SERVICOS="$SAIDA/services/dex"
EXECUCOES=5

[[ -x $SAIDA/pacote/executar ]] || falha "pacote ausente: rode scripts/empacotar"
[[ -f $APK ]] || falha "APK ausente: rode scripts/compilar-hello-kotlin"
[[ -f $SERVICOS/servicos-testes.jar ]] || falha "serviços ausentes: rode scripts/compilar-servicos"

rm -rf "$TRABALHO"
mkdir -p "$TRABALHO/instalacao" "$(dirname "$EVIDENCIA")"
cp "$APK" "$TRABALHO/instalacao/base.apk"
printf '{"pacote": "apkruntime.hello", "uid": 10000}\n' >"$TRABALHO/instalacao/instalacao.json"
{
  printf 'Activity pelo caminho da janela (B.6, %s), %s\n' "$1" "$(date -u '+%Y-%m-%d %H:%M:%S UTC')"
  printf 'Máquina: %s núcleos; nice %s; commit %s; pacote de %s (du, clones do APFS contados inteiros)\n' \
    "$(sysctl -n hw.ncpu)" "$PRIORIDADE_NICE" "$(git -C "$RAIZ" rev-parse --short HEAD)" \
    "$(du -sh "$SAIDA/pacote" | cut -f1)"
  printf 'Linha de comando até onResume e até a Activity ociosa (TestesDaAtividade, -Xmx128m)\n'
  /usr/bin/python3 -I "$RAIZ/tests/degrau-b-framework-sem-janela/medir_b6.py" "$EXECUCOES" \
    /usr/bin/time -l nice -n "$PRIORIDADE_NICE" taskpolicy -c utility -- \
    "$SAIDA/pacote/executar" --raiz-leitura "/data/local/tmp/servicos=$SERVICOS" \
    --instalacao "$TRABALHO/instalacao" --framework -Xmx128m \
    -cp /data/local/tmp/servicos/servicos.jar:/data/local/tmp/servicos/servicos-testes.jar \
    apkruntime.servicos.TestesDaAtividade /data/app/apkruntime.hello/base.apk
} 2>&1 | tee "$EVIDENCIA"
rm -rf "$TRABALHO"
