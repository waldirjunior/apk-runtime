#!/usr/bin/env bash
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
#
# D0.2: confere neste MacBook os fatos do hospedeiro que o inventário do porte usa, sem compilar o
# ART: tamanho de página, mapeamento abaixo de 4 GiB, __PAGEZERO pequeno, cabeçalhos do SDK das
# Command Line Tools que o porte precisa, montagem arm64 em Mach-O e ferramentas do Xcode.
# Grava a saída em evidencias/degrau-0/inventario/experimentos-do-hospedeiro.txt.
set -euo pipefail
# shellcheck source=scripts/lib/ambiente.sh
source "$(dirname "$0")/../../scripts/lib/ambiente.sh"

TRABALHO="$SAIDA/d0.2-experimentos"
EVIDENCIA="$RAIZ/evidencias/degrau-0/inventario/experimentos-do-hospedeiro.txt"
rm -rf "$TRABALHO"
mkdir -p "$TRABALHO" "$(dirname "$EVIDENCIA")"

cat >"$TRABALHO/mmap_baixo.c" <<'EOF'
#include <stdint.h>
#include <stdio.h>
#include <sys/mman.h>
#include <unistd.h>

int main(void) {
  void* dica = (void*)(uintptr_t)0x10000000;
  void* com_dica = mmap(dica, 1 << 20, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON, -1, 0);
  void* fixo = mmap(dica, 1 << 20, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON | MAP_FIXED, -1, 0);
  printf("sysconf(_SC_PAGESIZE)=%ld\n", sysconf(_SC_PAGESIZE));
  printf("mmap com dica em 0x10000000: %s (%p)\n",
         (uintptr_t)com_dica < 0x100000000ULL ? "abaixo de 4 GiB" : "acima de 4 GiB", com_dica);
  printf("mmap MAP_FIXED em 0x10000000: %s\n", fixo == MAP_FAILED ? "falhou" : "mapeou");
  return 0;
}
EOF

cat >"$TRABALHO/cabecalhos.cc" <<'EOF'
#define _XOPEN_SOURCE
#include <CoreFoundation/CoreFoundation.h>
#include <execinfo.h>
#include <libkern/OSByteOrder.h>
#include <mach/mach.h>
#include <mach/thread_info.h>
#include <net/if_dl.h>
#include <os/os_sync_wait_on_address.h>
#include <pthread.h>
#include <sys/sysctl.h>
#include <sys/xattr.h>
#include <ucontext.h>

#include <cerrno>
#include <cstdio>

int main() {
  uint64_t tid = 0;
  pthread_threadid_np(nullptr, &tid);
  int palavra = 0;
  const int acordados = os_sync_wake_by_address_any(&palavra, sizeof(palavra),
                                                    OS_SYNC_WAKE_BY_ADDRESS_NONE);
  thread_basic_info_data_t info;
  mach_msg_type_number_t quantidade = THREAD_BASIC_INFO_COUNT;
  const kern_return_t resultado =
      thread_info(pthread_mach_thread_np(pthread_self()), THREAD_BASIC_INFO,
                  reinterpret_cast<thread_info_t>(&info), &quantidade);
  int lse = 0;
  size_t tamanho = sizeof(lse);
  sysctlbyname("hw.optional.arm.FEAT_LSE", &lse, &tamanho, nullptr, 0);
  std::printf("pthread_threadid_np: %s\n", tid != 0 ? "ok" : "falhou");
  std::printf("os_sync_wake_by_address_any sem esperando: %s\n",
              acordados == -1 && errno == ENOENT ? "ENOENT, como documentado" : "inesperado");
  std::printf("thread_info(THREAD_BASIC_INFO): %s\n", resultado == KERN_SUCCESS ? "ok" : "falhou");
  std::printf("hw.optional.arm.FEAT_LSE=%d\n", lse);
  return 0;
}
EOF

cat >"$TRABALHO/montagem.S" <<'EOF'
    .text
    .globl _art_teste_simbolo
    .p2align 2
_art_teste_simbolo:
    adrp x0, _dado@PAGE
    add x0, x0, _dado@PAGEOFF
    ldr w0, [x0]
    ret
    .data
    .p2align 2
_dado:
    .word 42
EOF

cat >"$TRABALHO/montagem_main.c" <<'EOF'
#include <stdio.h>
int art_teste_simbolo(void);
int main(void) {
  printf("montagem arm64 Mach-O (adrp @PAGE/@PAGEOFF): %d\n", art_teste_simbolo());
  return 0;
}
EOF

ferramenta() {
  local caminho
  if caminho="$(xcrun --find "$1" 2>/dev/null)"; then
    printf '%-12s %s\n' "$1" "${caminho/#$HOME/~}"
  else
    printf '%-12s ausente das ferramentas ativas\n' "$1"
  fi
}

{
  printf '# Experimentos do hospedeiro (D0.2), %s\n\n' "$(date -u '+%Y-%m-%d %H:%M UTC')"
  printf '## Sistema e ferramentas\n'
  printf 'macOS %s (%s), %s\n' "$(sw_vers -productVersion)" "$(sw_vers -buildVersion)" "$(uname -m)"
  printf 'hw.pagesize=%s\n' "$(sysctl -n hw.pagesize)"
  printf 'xcode-select -p: %s\n' "$(xcode-select -p)"
  printf 'SDK ativo: %s (%s)\n' "$(xcrun --show-sdk-path)" "$(xcrun --show-sdk-version)"
  printf 'clang: %s\n' "$(limitado clang --version | head -1)"
  printf 'Command Line Tools: %s\n' \
    "$(pkgutil --pkg-info=com.apple.pkg.CLTools_Executables | sed -n 's/^version: //p')"
  if [[ -d /Applications/Xcode.app ]]; then
    printf 'Xcode.app presente: versão %s, %s, fora das ferramentas ativas\n' \
      "$(/usr/libexec/PlistBuddy -c 'Print CFBundleShortVersionString' /Applications/Xcode.app/Contents/Info.plist)" \
      "$(du -sh /Applications/Xcode.app | cut -f1)"
  else
    printf 'Xcode.app ausente\n'
  fi
  for nome in clang clang++ ld as codesign notarytool lipo otool install_name_tool xcodebuild actool metal simctl; do
    ferramenta "$nome"
  done

  printf '\n## Mapeamento de memória\n'
  limitado clang -O0 -o "$TRABALHO/mmap_baixo" "$TRABALHO/mmap_baixo.c"
  "$TRABALHO/mmap_baixo"
  limitado clang -O0 -Wl,-pagezero_size,0x4000 -o "$TRABALHO/mmap_pagezero" "$TRABALHO/mmap_baixo.c"
  printf '__PAGEZERO do binário de teste: %s\n' \
    "$(otool -l "$TRABALHO/mmap_pagezero" | awk '/segname __PAGEZERO/ { achou = 1 } achou && /vmsize/ { print $2; exit }')"
  status=0
  ("$TRABALHO/mmap_pagezero") >/dev/null 2>&1 || status=$?
  printf 'execução com __PAGEZERO de 16 KiB: código de saída %s\n' "$status"

  printf '\n## Cabeçalhos e APIs do SDK das Command Line Tools\n'
  limitado clang++ -std=c++20 -mmacosx-version-min=14.4 -framework CoreFoundation \
    -o "$TRABALHO/cabecalhos" "$TRABALHO/cabecalhos.cc"
  "$TRABALHO/cabecalhos"

  printf '\n## Montagem\n'
  limitado clang -o "$TRABALHO/montagem" "$TRABALHO/montagem_main.c" "$TRABALHO/montagem.S"
  "$TRABALHO/montagem"
} | LC_ALL=C sed -e "s|$RAIZ|<raiz>|g" -e "s|$HOME|~|g" >"$EVIDENCIA"

cat "$EVIDENCIA"
