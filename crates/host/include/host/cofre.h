// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A chave mestra do cofre de chaves do app (crates/host/src/cofre.rs, ADR 0030).

#ifndef HOST_COFRE_H_
#define HOST_COFRE_H_

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define HOST_COFRE_TAMANHO_DA_CHAVE 32

// Copia a chave mestra, que deixa de estar na camada de hospedeiro. Devolve 0, ou -1 com o motivo
// em erro se o app abriu sem ela ou se ela já saiu.
int32_t host_cofre_tirar_chave(uint8_t chave[HOST_COFRE_TAMANHO_DA_CHAVE], char* erro,
                               size_t tamanho);

#ifdef __cplusplus
}
#endif

#endif  // HOST_COFRE_H_
