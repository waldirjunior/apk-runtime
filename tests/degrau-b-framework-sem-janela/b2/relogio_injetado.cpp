// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Os relógios do libutils num Mac inventado: ligado há 100 s, dormiu 7 s, e a hora foi acertada
// para trás depois de ele ligar, o que deixa o CLOCK_MONOTONIC do macOS atrás do CLOCK_UPTIME_RAW.
// O teste compila o Timers.cpp e o SystemClock.cpp com -Dclock_gettime=relogio_injetado e compara o
// que sai daqui.

#include <stdio.h>
#include <time.h>
#include <utils/SystemClock.h>
#include <utils/Timers.h>

extern "C" int relogio_injetado(clockid_t relogio, timespec* instante) {
  switch (relogio) {
    case CLOCK_UPTIME_RAW:
      *instante = {.tv_sec = 100, .tv_nsec = 0};
      return 0;
    case CLOCK_MONOTONIC_RAW:
      *instante = {.tv_sec = 107, .tv_nsec = 0};
      return 0;
    case CLOCK_MONOTONIC:
      *instante = {.tv_sec = 94, .tv_nsec = 0};
      return 0;
    default:
      return -1;
  }
}

int main() {
  printf("acordado %lld ms\n", static_cast<long long>(android::uptimeMillis()));
  printf("desde que ligou %lld ms\n", static_cast<long long>(android::elapsedRealtime()));
  printf("desde que ligou %lld ns\n", static_cast<long long>(android::elapsedRealtimeNano()));
  return 0;
}
