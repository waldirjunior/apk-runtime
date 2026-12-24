// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Os idiomas que a pessoa prefere e o formato de hora que ela escolheu, exportados pela libhost
// (crates/host): os do Mac no app que o usuário abre, e fixos nos testes.

#ifndef HOST_IDIOMA_H_
#define HOST_IDIOMA_H_

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct {
  // Cresce a cada mudança; nunca é 0.
  uint64_t versao;
  // 24, 12 ou 0, o costume do idioma.
  int32_t hora;
  // Na ordem, com a região, separados por vírgula, como pt-BR,en-US; terminado em NUL.
  char idiomas[1024];
} host_idioma;

// Espera, sem gastar CPU, as preferências serem outras que as da versão; com 0, as de agora.
void host_idioma_esperar(uint64_t versao, host_idioma* idioma);
// As que o teste põe no lugar das que há. Falso nas do Mac e num formato que não existe.
bool host_idioma_sintetizar(const char* idiomas, int32_t hora);

#ifdef __cplusplus
}
#endif

#endif  // HOST_IDIOMA_H_
