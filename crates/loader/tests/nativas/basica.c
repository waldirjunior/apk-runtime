// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Uma relocação de cada tipo atendido, dados iniciados e zerados e o canário de pilha.
#include <stdint.h>

extern int64_t do_sistema(int64_t);
extern int64_t dado_do_sistema;
extern int64_t opcional(int64_t) __attribute__((weak));
extern void encher(char*, int64_t);
extern void anotar(int64_t);

static int64_t local = 40;
static int64_t zerado[4096];
int64_t exportado = 5;

// RELATIVE, ABS64 de um símbolo próprio e ABS64 com adendo.
static int64_t* const volatile relativo = &local;
int64_t* volatile absoluto = &exportado;
int64_t* volatile com_adendo = &dado_do_sistema + 1;

#if defined(MUITAS)
#define OITO &local, &local, &local, &local, &local, &local, &local, &local
static int64_t* volatile tabela[64] = {OITO, OITO, OITO, OITO, OITO, OITO, OITO, OITO};
int64_t pela_tabela(int64_t x) { return *tabela[x]; }
#endif

int64_t somar(int64_t x) { return *relativo + x; }
int64_t pelo_absoluto(int64_t x) { return *absoluto + x; }
int64_t pelo_adendo(int64_t x) { return *com_adendo + x; }
int64_t pelo_got(int64_t x) { return dado_do_sistema + x; }
int64_t pela_plt(int64_t x) { return do_sistema(x) + 1; }
int64_t tem_opcional(int64_t x) { return opcional ? opcional(x) : -1; }

int64_t zerados(int64_t x) {
  int64_t soma = 0;
  for (int i = 0; i < 4096; i++) soma += zerado[i];
  zerado[4095] = x;
  return soma;
}

// O vetor na pilha faz o compilador pôr e conferir o canário.
__attribute__((noinline)) int64_t com_canario(int64_t x) {
  char texto[32] = {0};
  encher(texto, x);
  return texto[x];
}

// O canário que esta thread vê, pela mesma leitura que o compilador gera.
int64_t canario(int64_t x) {
  (void)x;
  return ((int64_t*)__builtin_thread_pointer())[5];
}

__attribute__((constructor(101))) static void primeiro(void) { anotar(1); }
__attribute__((constructor(102))) static void segundo(void) { anotar(2); }
__attribute__((destructor(102))) static void penultimo(void) { anotar(-2); }
__attribute__((destructor(101))) static void ultimo(void) { anotar(-1); }
