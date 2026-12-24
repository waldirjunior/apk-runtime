// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Incluído antes de cada fonte nativo do luni (libjavacore) no macOS. O luni usa os nomes de
// arquivo grande da glibc e do bionic (stat64, lseek64, off64_t...); no macOS, off_t e as funções
// comuns já são de 64 bits, e os nomes com sufixo 64 não existem.
#ifndef APK_RUNTIME_LIBCORE_MACOS_H
#define APK_RUNTIME_LIBCORE_MACOS_H

#include <sys/types.h>

static_assert(sizeof(off_t) == 8, "o luni precisa de off_t de 64 bits");

#define off64_t off_t
#define stat64 stat
#define fstat64 fstat
#define lstat64 lstat
#define fstatat64 fstatat
#define statvfs64 statvfs
#define fstatvfs64 fstatvfs
#define lseek64 lseek
#define pread64 pread
#define pwrite64 pwrite
#define ftruncate64 ftruncate
#define mmap64 mmap
#define open64 open

#endif
