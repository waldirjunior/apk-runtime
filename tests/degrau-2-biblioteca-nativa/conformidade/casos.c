// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A lista de todos os casos, para quem carrega a biblioteca.

#include "casos.h"

static const struct caso* const kFamilias[] = {
    kTextos,  kNumeros,  kFormatacao, kLargos,    kArquivos,   kFluxos,
    kMemoria, kProcesso, kThreads,    kSincronia, kMatematica, kAndroid,
};

const struct caso* conformidade_caso(size_t indice) {
  for (size_t f = 0; f < sizeof(kFamilias) / sizeof(kFamilias[0]); f++) {
    for (const struct caso* c = kFamilias[f]; c->nome != NULL; c++) {
      if (indice-- == 0) return c;
    }
  }
  return NULL;
}
