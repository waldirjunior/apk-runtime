#!/usr/bin/env bash
# Baixa para saida/windows o que os experimentos usam, e confere: os cabeçalhos do bionic que o NDK
# não traz e a llvm-mingw, que só o PE pede.
set -euo pipefail
destino="$(git rev-parse --show-toplevel)/saida/windows"
libc=https://android.googlesource.com/platform/bionic/+/refs/tags/android-16.0.0_r4/libc
mkdir -p "$destino/bionic/bionic" "$destino/bionic/async_safe" "$destino/ferramentas"
for nome in tls tls_defines macros page malloc fdtrack reserved_signals pac mte \
  android_unsafe_frame_pointer_chase; do
  curl -sSf "$libc/platform/bionic/$nome.h?format=TEXT" | base64 -d >"$destino/bionic/bionic/$nome.h"
done
curl -sSf "$libc/async_safe/include/async_safe/log.h?format=TEXT" | base64 -d \
  >"$destino/bionic/async_safe/log.h"
pacote=llvm-mingw-20261215-ucrt-macos-universal
cd "$destino/ferramentas"
curl -sSfLO "https://github.com/mstorsjo/llvm-mingw/releases/download/20261215/$pacote.tar.xz"
echo "b4351e7d29b9b0a706802a29e9006b0c617e06608d8d781d521d463c783bf46c  $pacote.tar.xz" |
  shasum -a 256 -c
tar xJf "$pacote.tar.xz"
rm "$pacote.tar.xz"
