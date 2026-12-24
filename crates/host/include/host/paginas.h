// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// As páginas dos WebViews na janela do processo (Degrau 4; ADR 0023), exportadas pela libhost
// (crates/host) para a cola com o motor da página (glue/cef): a thread principal do processo, que o
// motor divide com a janela, e a camada de cada página, atrás da janela do app em que o WebView
// está. Os erros são errno do Android; ENOTSUP com o hospedeiro sem janela.

#ifndef HOST_PAGINAS_H_
#define HOST_PAGINAS_H_

#include <host/hospedeiro.h>
#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef void (*host_tarefa)(void* dados);
// Roda a tarefa na thread principal, sem esperar.
int32_t host_principal_rodar(host_tarefa tarefa, void* dados);
// Para o laço da thread principal e roda laco no lugar; quando ele volta, o do hospedeiro continua.
int32_t host_principal_trocar_laco(host_tarefa laco, void* dados);

// Chama ao_cobrir já, com o estado de agora, e a cada vez que a janela fica toda coberta ou
// minimizada, ou volta à vista. De qualquer thread, e sem esperar por nada.
typedef void (*host_ao_cobrir)(bool coberta);
void host_janela_ao_cobrir(host_ao_cobrir ao_cobrir);

typedef struct host_pagina host_pagina;

// A camada da janela do app dona do WebView (host_camada_identificador), a área da página inteira e
// a parte dela que aparece, em pixels a partir do canto da janela dona, e a cor atrás da página, em
// ARGB.
typedef struct {
  uint64_t dona;
  host_retangulo area;
  host_retangulo recorte;
  uint32_t fundo;
} host_lugar_da_pagina;

host_pagina* host_pagina_criar(void);
// Tira a página da janela e a libera.
void host_pagina_destruir(host_pagina* pagina);
uint64_t host_pagina_identificador(const host_pagina* pagina);
// Põe a página viva no lugar, ou a esconde com lugar nulo; escondida, ela guarda o último quadro.
// De qualquer thread.
void host_pagina_arrumar(uint64_t identificador, const host_lugar_da_pagina* lugar);
// Mostra o quadro da textura do motor (um IOSurface BGRA), em que mudou o retângulo dado. A textura
// pode ser reescrita quando a chamada volta. ETIMEDOUT se o sistema não soltou nenhum buffer: o
// quadro não aparece, e o que mudou nele conta no próximo.
int32_t host_pagina_entregar(host_pagina* pagina, void* textura, host_retangulo mudou,
                             uint32_t densidade_dpi);

#ifdef __cplusplus
}
#endif

#endif  // HOST_PAGINAS_H_
