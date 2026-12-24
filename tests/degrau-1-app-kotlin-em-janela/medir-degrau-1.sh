#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# Degrau 1: mede o hello-kotlin pelo lançador do pacote do Runtime (scripts/empacotar), com o
# processo-do-app, cinco execuções na janela nativa de teste e cinco sem janela, numa Instalação
# nova, com a prioridade de `limitado` e o /usr/bin/time -l (medir_degrau_1.py): da linha de comando
# até o primeiro quadro entregue à janela, o tempo do primeiro quadro e de um redesenho da janela
# inteira (desenho no Skia e entrega, separados), a pegada física parada e no pico, a CPU do processo
# parado, a memória residente e o tamanho do pacote. A mediana sai no fim de cada modo.
#
# Depois, nos dois modos, a resposta ao usuário (medir_interacao.py): do clique e da tecla ao quadro
# com o efeito, e os quadros por segundo com a borda arrastada. Essa parte roda com a prioridade
# normal, a do app que o usuário abre, porque a prioridade de `limitado` atrasa justamente o que ela
# mede; é um processo só, por poucos segundos.
#
#   tests/degrau-1-app-kotlin-em-janela/medir-degrau-1.sh ROTULO
#
# Saída em evidencias/degrau-1/medicoes-ROTULO.txt.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"

segurar_trava_pesada "$0" "$@"

[[ $# -eq 1 ]] || falha "uso: medir-degrau-1.sh ROTULO"
TRABALHO="$SAIDA/medir-degrau-1"
EVIDENCIA="$RAIZ/evidencias/degrau-1/medicoes-$1.txt"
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
  printf 'Janela do app (Degrau 1, %s), %s\n' "$1" "$(date -u '+%Y-%m-%d %H:%M:%S UTC')"
  printf 'Máquina: %s núcleos; nice %s; commit %s; pacote de %s (du, clones do APFS contados inteiros)\n' \
    "$(sysctl -n hw.ncpu)" "$PRIORIDADE_NICE" "$(git -C "$RAIZ" rev-parse --short HEAD)" \
    "$(du -sh "$SAIDA/pacote" | cut -f1)"
  for modo in --janela-de-teste --sem-janela; do
    printf 'Modo %s (MedicaoDaInteracao, -Xmx128m, prioridade normal)\n' "$modo"
    /usr/bin/python3 -I "$RAIZ/tests/degrau-1-app-kotlin-em-janela/medir_interacao.py" \
      "$EXECUCOES" -- \
      "$SAIDA/pacote/executar" --raiz-leitura "/data/local/tmp/servicos=$SERVICOS" \
      --instalacao "$TRABALHO/instalacao" --framework "$modo" -Xmx128m \
      -cp /data/local/tmp/servicos/servicos.jar:/data/local/tmp/servicos/servicos-testes.jar \
      apkruntime.servicos.MedicaoDaInteracao /data/app/apkruntime.hello/base.apk
  done
  for modo in --janela-de-teste --sem-janela; do
    printf 'Modo %s (MedicaoDaJanela, -Xmx128m)\n' "$modo"
    /usr/bin/python3 -I "$RAIZ/tests/degrau-1-app-kotlin-em-janela/medir_degrau_1.py" "$EXECUCOES" \
      /usr/bin/time -l nice -n "$PRIORIDADE_NICE" taskpolicy -c utility -- \
      "$SAIDA/pacote/executar" --raiz-leitura "/data/local/tmp/servicos=$SERVICOS" \
      --instalacao "$TRABALHO/instalacao" --framework "$modo" -Xmx128m \
      -cp /data/local/tmp/servicos/servicos.jar:/data/local/tmp/servicos/servicos-testes.jar \
      apkruntime.servicos.MedicaoDaJanela /data/app/apkruntime.hello/base.apk
  done
} 2>&1 | tee "$EVIDENCIA"
rm -rf "$TRABALHO"
