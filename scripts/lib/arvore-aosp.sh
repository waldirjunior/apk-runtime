# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# shellcheck shell=bash
# Árvore de fontes do AOSP usada pelos builds do Degrau 0 (ADR 0007): cópia, por clone APFS e sem
# ocupar disco, de cada projeto de fontes/aosp/ usado, com os patches de patches/<projeto>/
# aplicados em ordem de nome. fontes/aosp/ não é alterado. Quando muda o commit de um projeto ou um
# patch, só esse projeto é refeito, e só os arquivos dele que ficam diferentes são trocados
# (scripts/sincronizar_pasta.py): o build seguinte recompila só o que depende deles.
# Requer scripts/lib/ambiente.sh carregado antes.

PROJETOS_DA_ARVORE=(
  art
  build/release
  external/apache-xml
  external/boringssl
  external/bouncycastle
  external/conscrypt
  external/cpu_features
  external/dlmalloc
  external/expat
  external/fdlibm
  external/fmtlib
  external/freetype
  external/googletest
  external/harfbuzz_ng
  external/icu
  external/libjpeg-turbo
  external/libpng
  external/lz4
  external/lzma
  external/musl
  external/okhttp
  external/roboto-fonts
  external/skia
  external/sqlite
  external/tinyxml2
  external/vixl
  external/vulkan-headers
  external/webp
  external/wuffs-mirror-release-c
  external/zlib
  hardware/libhardware
  frameworks/av
  frameworks/base
  frameworks/libs/modules-utils
  frameworks/minikin
  frameworks/native
  libcore
  libnativehelper
  system/core
  system/incremental_delivery
  system/libbase
  system/libziparchive
  system/logging
  system/testing/gtest_extras
  system/timezone
  system/unwinding
  tools/platform-compat
)
BASE_ART="$SAIDA/art"
ARVORE_AOSP="$BASE_ART/aosp"
CONSTRUCAO_NATIVA="$BASE_ART/build"
CONSTRUCAO_BOOT_CLASSPATH="$BASE_ART/boot-classpath"
CONSTRUCAO_FRAMEWORK="$BASE_ART/framework"
CARIMBO_DA_ARVORE="$ARVORE_AOSP/.carimbo"

# O que define a cópia de um projeto: o commit, as pastas do modo esparso e os patches.
_carimbo_do_projeto() {
  local projeto="$1" patch
  [[ -d $FONTES/aosp/$projeto/.git ]] || falha "fontes/aosp/$projeto ausente: rode scripts/baixar-aosp"
  printf '%s %s\n' "$projeto" "$(git -C "$FONTES/aosp/$projeto" rev-parse HEAD)"
  git -C "$FONTES/aosp/$projeto" sparse-checkout list 2>/dev/null | sed "s|^|$projeto esparso |" || true
  if [[ -d $RAIZ/patches/$projeto ]]; then
    while IFS= read -r -d '' patch; do
      printf '%s %s\n' "${patch#"$RAIZ"/}" "$(shasum -a 256 "$patch" | cut -d' ' -f1)"
    done < <(find "$RAIZ/patches/$projeto" -maxdepth 1 -name '*.patch' -print0 | sort -z)
  fi
}

# As linhas do carimbo guardado (ARQUIVO) que são do projeto ou, com -v, as que não são.
_linhas_do_projeto() {
  local arquivo="$1" projeto="$2"
  shift 2
  grep "$@" -E "^($projeto |patches/$projeto/[^/]+ )" "$arquivo" || true
}

_refazer_projeto() {
  local projeto="$1" nova="$BASE_ART/aosp-nova" patch mudaram
  rm -rf "$nova"
  mkdir -p "$(dirname "$ARVORE_AOSP/$projeto")"
  cp -c -R "$FONTES/aosp/$projeto" "$nova"
  if [[ -d $RAIZ/patches/$projeto ]]; then
    while IFS= read -r -d '' patch; do
      git -C "$nova" apply --whitespace=nowarn "$patch" || falha "patch não aplica: ${patch#"$RAIZ"/}"
      printf 'patch aplicado: %s\n' "${patch#"$RAIZ"/}"
    done < <(find "$RAIZ/patches/$projeto" -maxdepth 1 -name '*.patch' -print0 | sort -z)
  fi
  if [[ -d $ARVORE_AOSP/$projeto ]]; then
    mudaram="$(/usr/bin/python3 -I "$RAIZ/scripts/sincronizar_pasta.py" "$nova" "$ARVORE_AOSP/$projeto")" ||
      falha "$projeto não foi atualizado em ${ARVORE_AOSP/#$RAIZ/<raiz>}"
    printf '%s: %s item(ns) mudaram\n' "$projeto" "$mudaram"
    rm -rf "$nova"
  else
    mv "$nova" "$ARVORE_AOSP/$projeto"
  fi
}

preparar_arvore_aosp() {
  local projeto esperado provisorio="$CARIMBO_DA_ARVORE.provisorio" mudou=0
  mkdir -p "$ARVORE_AOSP"
  # Sem o carimbo não se sabe de onde veio o que está na árvore, nem o build feito com ela.
  if [[ ! -f $CARIMBO_DA_ARVORE ]]; then
    rm -rf "$ARVORE_AOSP" "$CONSTRUCAO_NATIVA" "$CONSTRUCAO_BOOT_CLASSPATH" "$CONSTRUCAO_FRAMEWORK"
    mkdir -p "$ARVORE_AOSP"
    : >"$CARIMBO_DA_ARVORE"
  fi
  for projeto in "${PROJETOS_DA_ARVORE[@]}"; do
    esperado="$(_carimbo_do_projeto "$projeto")"
    [[ "$(_linhas_do_projeto "$CARIMBO_DA_ARVORE" "$projeto")" != "$esperado" ]] || continue
    # O projeto sai do carimbo antes de mudar e volta depois: se parar no meio, é refeito.
    _linhas_do_projeto "$CARIMBO_DA_ARVORE" "$projeto" -v >"$provisorio"
    cp "$provisorio" "$CARIMBO_DA_ARVORE"
    _refazer_projeto "$projeto"
    printf '%s\n' "$esperado" >>"$CARIMBO_DA_ARVORE"
    mudou=1
  done
  rm -f "$provisorio"
  if ((mudou)); then
    # Na ordem da lista, para o mesmo conteúdo dar sempre o mesmo carimbo.
    esperado="$(for projeto in "${PROJETOS_DA_ARVORE[@]}"; do
      _linhas_do_projeto "$CARIMBO_DA_ARVORE" "$projeto"
    done)"
    printf '%s\n' "$esperado" >"$CARIMBO_DA_ARVORE"
    printf 'fontes preparados em %s\n' "${ARVORE_AOSP/#$RAIZ/<raiz>}"
  else
    printf 'fontes preparados em %s (sem mudança)\n' "${ARVORE_AOSP/#$RAIZ/<raiz>}"
  fi
}
