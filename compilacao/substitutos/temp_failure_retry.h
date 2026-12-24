// SPDX-License-Identifier: BSD-2-Clause
// Adapted from the Android Open Source Project (bionic)
// and modified by the APK Runtime project; see third_party/bionic/LICENSE.

// Incluído antes de cada fonte do gtest_extras no macOS. O gtest_extras usa TEMP_FAILURE_RETRY, que
// a glibc e o bionic declaram em <unistd.h> e o macOS não tem. Mesma definição do <unistd.h> do
// bionic: __typeof__, e não decltype, para que uma atribuição como argumento não vire referência.
#ifndef APK_RUNTIME_TEMP_FAILURE_RETRY_H
#define APK_RUNTIME_TEMP_FAILURE_RETRY_H

#include <errno.h>

#define TEMP_FAILURE_RETRY(exp)            \
  ({                                       \
    __typeof__(exp) _rc;                   \
    do {                                   \
      _rc = (exp);                         \
    } while (_rc == -1 && errno == EINTR); \
    _rc;                                   \
  })

#endif  // APK_RUNTIME_TEMP_FAILURE_RETRY_H
