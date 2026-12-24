// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// <byteswap.h> da glibc e do bionic, que o macOS não tem: bswap_16, bswap_32 e bswap_64, usados
// pelo libcore (luni/src/main/native/Portability.h) e pela ponte do ICU com o libcore.
#ifndef APK_RUNTIME_BYTESWAP_H
#define APK_RUNTIME_BYTESWAP_H

#define bswap_16(x) __builtin_bswap16(x)
#define bswap_32(x) __builtin_bswap32(x)
#define bswap_64(x) __builtin_bswap64(x)

#endif
