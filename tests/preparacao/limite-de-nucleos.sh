#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# P.7: mede se um build de teste respeita o limite de núcleos e a prioridade baixa (guardrails G3).
#
# Roda duas cargas, uma por vez: um build C++ com CMake e
# Ninja de 48 unidades de tradução pesadas e a conversão do android-all inteiro com o d8 (JVM),
# medidas por scripts/lib/nucleos.sh. Falha se a média passar de NUCLEOS_MAX, se houver mais de
# NUCLEOS_MAX compiladores ao mesmo tempo ou se algum processo da carga rodar com nice menor que o
# de limitado. Saída em
# evidencias/preparacao/limite-de-nucleos.txt.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"
# shellcheck source=scripts/lib/nucleos.sh
source "$RAIZ/scripts/lib/nucleos.sh"

segurar_trava_pesada "$0" "$@"

TRABALHO="$SAIDA/limite-de-nucleos"
EVIDENCIA="$RAIZ/evidencias/preparacao/limite-de-nucleos.txt"
JAR="$FONTES/maven/org.robolectric/android-all-16-robolectric-13921718-2.jar"
UNIDADES=48
FALHAS=0

gerar_projeto_cpp() {
  local i
  rm -rf "$TRABALHO/cpp"
  mkdir -p "$TRABALHO/cpp/src"
  {
    printf 'cmake_minimum_required(VERSION 3.28)\nproject(carga LANGUAGES CXX)\n'
    printf 'set(CMAKE_CXX_STANDARD 20)\nadd_compile_options(-fconstexpr-steps=200000000)\nadd_library(carga STATIC\n'
    for i in $(seq 1 "$UNIDADES"); do
      printf '  src/u%s.cc\n' "$i"
    done
    printf ')\n'
  } >"$TRABALHO/cpp/CMakeLists.txt"
  for i in $(seq 1 "$UNIDADES"); do
    cat >"$TRABALHO/cpp/src/u$i.cc" <<EOF
#include <array>
#include <cstdint>
#include <regex>
#include <string>
template <std::uint64_t N> struct F { static constexpr std::uint64_t v = F<N - 1>::v * 31 + N; };
template <> struct F<0> { static constexpr std::uint64_t v = $i; };
constexpr std::uint64_t soma() {
  std::uint64_t s = 0;
  for (std::uint64_t k = 0; k < 4000000; ++k) s += (k * $i) ^ (s >> 3);
  return s;
}
std::uint64_t valor$i() {
  constexpr std::uint64_t s = soma();
  std::regex r("([a-z]+)$i([0-9]*)");
  return s + F<700>::v + (std::regex_match(std::string("abc$i"), r) ? 1 : 0);
}
EOF
  done
}

carga_cpp() {
  limitado cmake -S "$TRABALHO/cpp" -B "$TRABALHO/cpp/build" -G Ninja -DCMAKE_BUILD_TYPE=Release >/dev/null
  limitado cmake --build "$TRABALHO/cpp/build" --parallel "$NUCLEOS_MAX"
}

carga_d8() {
  limitado "$ANDROID_BUILD_TOOLS/d8" --release --min-api 36 --thread-count "$THREADS_JVM" \
    --lib "$JAVA_HOME" --output "$TRABALHO/dex" "$JAR"
}

[[ -f $JAR ]] || falha "android-all ausente: rode scripts/baixar-binarios"
mkdir -p "$TRABALHO" "$(dirname "$EVIDENCIA")"
{
  printf 'Limite de núcleos (P.7), %s\n' "$(date -u '+%Y-%m-%d %H:%M:%S UTC')"
  printf 'Máquina: %s núcleos; limite %s; nice %s; JAVA_TOOL_OPTIONS=%s\n' \
    "$(sysctl -n hw.ncpu)" "$NUCLEOS_MAX" "$PRIORIDADE_NICE" "$JAVA_TOOL_OPTIONS"
  gerar_projeto_cpp
  medir_nucleos cpp "$TRABALHO" carga_cpp || FALHAS=$((FALHAS + 1))
  mkdir -p "$TRABALHO/dex"
  medir_nucleos d8 "$TRABALHO" carga_d8 || FALHAS=$((FALHAS + 1))
  if ((FALHAS == 0)); then
    printf 'ok    as duas cargas respeitaram o limite\n'
  fi
} 2>&1 | tee "$EVIDENCIA"
rm -rf "$TRABALHO"
grep -q '^ok ' "$EVIDENCIA" || falha "limite de núcleos não respeitado; veja ${EVIDENCIA#"$RAIZ"/}"
