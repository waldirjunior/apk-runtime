// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O relógio de quadros do display do Runtime (Degrau B, B.6), exportado pela libhost
// (crates/host): o vsync que o SurfaceFlinger entrega no Android, aqui um temporizador do sistema
// na taxa do display, alinhado a múltiplos do período no relógio monotônico, um quadro por pedido.
// Com a janela toda coberta ou minimizada, as batidas se afastam, na mesma grade (ADR 0032).
// O descritor fica pronto para leitura quando o quadro chega. Os erros são errno do Android.

#ifndef HOST_QUADROS_H_
#define HOST_QUADROS_H_

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// A batida seguinte a agora_ns, no ritmo da janela, para quem tem o próprio temporizador e bateu
// por último em ultima_ns.
int64_t host_quadros_proxima_batida_ns(int64_t agora_ns, int64_t ultima_ns, int64_t periodo_ns);

// Soma o que o hwui repintou num quadro, e devolve a soma desde o início do processo.
void host_quadros_contar_pixels(uint64_t pixels);
uint64_t host_quadros_pixels_repintados(void);

typedef struct host_relogio host_relogio;

host_relogio* host_relogio_criar(int64_t periodo_ns, int32_t* erro);
void host_relogio_destruir(host_relogio* relogio);
int32_t host_relogio_descritor(const host_relogio* relogio);
int64_t host_relogio_periodo_ns(const host_relogio* relogio);
// O instante do último vsync do display até agora, com ou sem quadro pedido.
int64_t host_relogio_ultimo_vsync_ns(const host_relogio* relogio);
// Agenda o próximo quadro, no período dado; pedir de novo antes de ele chegar não agenda outro.
int32_t host_relogio_agendar(host_relogio* relogio, int64_t periodo_ns);
// Deixa o descritor pronto sem quadro; de qualquer thread.
int32_t host_relogio_sinalizar(const host_relogio* relogio);
// 1 e o quadro se ele chegou, 0 se não, ou o errno negado; consome o evento do descritor.
int32_t host_relogio_ler(host_relogio* relogio, int64_t* instante_ns, uint32_t* numero);

#ifdef __cplusplus
}
#endif

#endif  // HOST_QUADROS_H_
