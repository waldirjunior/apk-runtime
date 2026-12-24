// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O fuso horário do processo, exportado pela libhost (crates/host): o que o Java vê em
// persist.sys.timezone, e o mesmo que a libc das bibliotecas do app usa.

#ifndef HOST_FUSO_H_
#define HOST_FUSO_H_

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct {
  // Cresce a cada mudança; nunca é 0.
  uint64_t versao;
  // O nome na base da IANA, como America/Sao_Paulo, terminado em NUL.
  char nome[64];
} host_fuso;

// Espera, sem gastar CPU, o fuso ser outro que o da versão; com 0, o de agora.
void host_fuso_esperar(uint64_t versao, host_fuso* fuso);
// O fuso que o teste põe no lugar do que há. Falso no fuso do Mac e num nome que não existe.
bool host_fuso_sintetizar(const char* nome);

#ifdef __cplusplus
}
#endif

#endif  // HOST_FUSO_H_
