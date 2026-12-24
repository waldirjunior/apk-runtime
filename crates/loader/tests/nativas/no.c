// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Um nó de um grafo de dependências: NUMERO o identifica, e o começo e o fim dele são anotados.
#include <stdint.h>

extern void anotar(int64_t);

// Definida em todos os nós: a de quem vem antes na ordem de busca vale para todos.
__attribute__((weak)) int64_t comum = NUMERO;
int64_t* volatile endereco_da_comum = &comum;

#define JUNTAR2(a, b) a##b
#define JUNTAR(a, b) JUNTAR2(a, b)
int64_t JUNTAR(numero_, NUMERO)(int64_t x) { return NUMERO + x; }
int64_t JUNTAR(comum_em_, NUMERO)(int64_t x) { return *endereco_da_comum + x; }

__attribute__((constructor)) static void comeco(void) { anotar(NUMERO); }
__attribute__((destructor)) static void fim(void) { anotar(-NUMERO); }
