// O acesso aos espaços por thread do bionic sem o %fs, que o Windows não preserva: a thread guarda
// o endereço dos espaços num dos 64 lugares de TLS dela, lido por %gs. Entra antes do cabeçalho do
// bionic na busca. O número do lugar é fixo só para esta medição.
#pragma once

#include <bionic/tls_defines.h>

static inline void** __get_tls(void) {
  void** espacos;
  __asm__("movq %%gs:0x1480, %0" : "=r"(espacos));
  return espacos;
}
