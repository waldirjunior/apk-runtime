// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Espera da MessageQueue sobre kqueue (ADR 0010), exportada pela libhost (crates/host). Os eventos
// são os de MessageQueue.OnFileDescriptorEventListener; os erros, errno do Android.

#ifndef HOST_FILA_H_
#define HOST_FILA_H_

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct host_fila host_fila;

enum host_evento_de_descritor {
  HOST_EVENTO_ENTRADA = 1,
  HOST_EVENTO_SAIDA = 2,
  HOST_EVENTO_ERRO = 4,
};

host_fila* host_fila_criar(int32_t* erro);
void host_fila_destruir(host_fila* fila);
// Acorda a espera em curso ou a próxima; de qualquer thread.
int32_t host_fila_acordar(const host_fila* fila);
// Só a thread dona da fila: observa eventos de entrada e saída num descritor; 0 deixa de observar.
int32_t host_fila_observar(host_fila* fila, int32_t descritor, int32_t eventos);
// Espera até o prazo (negativo: sem prazo), um acordar ou um descritor pronto, e chama pronto para
// cada descritor pronto.
int32_t host_fila_esperar(const host_fila* fila, int32_t prazo_ms,
                          void (*pronto)(void* contexto, int32_t descritor, int32_t eventos),
                          void* contexto);
// Espera por espera_ns (negativo: sem prazo) ou um acordar, sem a folga que o sistema dá aos outros
// prazos: para quem espera um quadro.
int32_t host_fila_esperar_o_quadro(const host_fila* fila, int64_t espera_ns);

#ifdef __cplusplus
}
#endif

#endif  // HOST_FILA_H_
