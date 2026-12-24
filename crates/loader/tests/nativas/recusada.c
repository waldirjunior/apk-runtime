// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Construções que o carregador recusa, uma por opção de compilação.
#include <stdint.h>

#if defined(FALTANDO)
extern int64_t simbolo_que_ninguem_tem(int64_t);
int64_t usar(int64_t x) { return simbolo_que_ninguem_tem(x); }
#elif defined(POR_THREAD)
__thread int64_t por_thread = 3;
int64_t usar(int64_t x) { return por_thread + x; }
#elif defined(INDIRETA)
static int64_t escolhida(int64_t x) { return x; }
static int64_t (*volatile atual)(int64_t) = escolhida;
static void* escolher(void) { return (void*)atual; }
int64_t indireta(int64_t) __attribute__((ifunc("escolher")));
int64_t (*volatile ponteiro)(int64_t) = indireta;
int64_t usar(int64_t x) { return ponteiro(x); }
#else
static int64_t valor = 1;
int64_t* volatile ponteiro = &valor;
int64_t usar(int64_t x) { return *ponteiro + x; }
#endif
