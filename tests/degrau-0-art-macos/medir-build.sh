#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# D0.4: mede o build do ART para macOS e do boot classpath, do zero e sem mudança, com o tempo, o
# uso de núcleos (scripts/lib/nucleos.sh, como em P.7) e o disco. A carga inteira (preparação da
# árvore, CMake, Ninja, javac e d8) roda sob limitado, como as cargas de P.7. Apaga saida/art/
# antes da primeira medida. Saída em evidencias/degrau-0/d0.4-build.txt.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"
# shellcheck source=scripts/lib/nucleos.sh
source "$RAIZ/scripts/lib/nucleos.sh"
# shellcheck source=scripts/lib/arvore-aosp.sh
source "$RAIZ/scripts/lib/arvore-aosp.sh"

segurar_trava_pesada "$0" "$@"

TRABALHO="$SAIDA/medir-build"
EVIDENCIA="$RAIZ/evidencias/degrau-0/d0.4-build.txt"

build_completo() {
  limitado /bin/bash -c '"$1" --medir && "$2" --medir' build \
    "$RAIZ/scripts/compilar-art" "$RAIZ/scripts/compilar-boot-classpath"
}

resumo_das_etapas() {
  grep -E '^(preparar fontes|configurar|compilar|tempo total|disco):' "$TRABALHO/$1.log" |
    sed 's/^/  /'
}

rm -rf "$TRABALHO" "$BASE_ART"
mkdir -p "$TRABALHO" "$(dirname "$EVIDENCIA")"
{
  printf 'Build do ART para macOS e do boot classpath (D0.4), %s\n' \
    "$(date -u '+%Y-%m-%d %H:%M:%S UTC')"
  printf 'Máquina: %s núcleos; limite %s; nice %s; commit %s\n' "$(sysctl -n hw.ncpu)" \
    "$NUCLEOS_MAX" "$PRIORIDADE_NICE" "$(git -C "$RAIZ" rev-parse --short HEAD)"
  medir_nucleos do-zero "$TRABALHO" build_completo
  resumo_das_etapas do-zero
  medir_nucleos sem-mudanca "$TRABALHO" build_completo
  resumo_das_etapas sem-mudanca
  printf 'Disco (du; os clones APFS da árvore preparada contam inteiros, sem ocupar espaço novo):\n'
  printf '  árvore preparada %s, build nativo %s, boot classpath %s\n' \
    "$(du -sh "$ARVORE_AOSP" | cut -f1)" "$(du -sh "$CONSTRUCAO_NATIVA" | cut -f1)" \
    "$(du -sh "$CONSTRUCAO_BOOT_CLASSPATH" | cut -f1)"
  printf 'Produtos:\n'
  find "$CONSTRUCAO_NATIVA" -maxdepth 1 -type f \( -name '*.dylib' -o -name dalvikvm \) \
    -exec stat -f '  %N %z bytes' {} + | sed "s|$CONSTRUCAO_NATIVA/||" | sort
  find "$CONSTRUCAO_BOOT_CLASSPATH/dex" -name '*.jar' -exec stat -f '  %N %z bytes' {} + |
    sed "s|$CONSTRUCAO_BOOT_CLASSPATH/||" | sort
} 2>&1 | tee "$EVIDENCIA"
rm -rf "$TRABALHO"
