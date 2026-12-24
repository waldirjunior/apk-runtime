// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Registro de depuração do processo (com.android.internal.os.DebugStore), exportado pela libhost
// (crates/host): os últimos eventos do framework, para o diagnóstico de travamento. Os dados são
// uma lista plana de chaves e valores; o instante é o uptimeMillis do processo.

#ifndef HOST_DEPURACAO_H_
#define HOST_DEPURACAO_H_

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

uint64_t host_depuracao_iniciar(const char* nome, const char* const* dados, size_t quantos,
                                int64_t instante_ms);
void host_depuracao_encerrar(uint64_t id, const char* const* dados, size_t quantos,
                             int64_t instante_ms);
void host_depuracao_registrar(const char* nome, const char* const* dados, size_t quantos,
                              int64_t instante_ms);

#ifdef __cplusplus
}
#endif

#endif  // HOST_DEPURACAO_H_
