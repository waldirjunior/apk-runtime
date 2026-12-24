// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Conversões de texto em número, divisão, busca e ordenação de <stdlib.h>.

#include <errno.h>
#include <limits.h>
#include <locale.h>
#include <math.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#include "casos.h"

// Os cabeçalhos do NDK renomeiam as três para as sem locale.
long double da_libc_strtold_l(const char*, char**, locale_t) __asm__("strtold_l");
long long da_libc_strtoll_l(const char*, char**, int, locale_t) __asm__("strtoll_l");
unsigned long long da_libc_strtoull_l(const char*, char**, int, locale_t) __asm__("strtoull_l");

CASO(inteiros) {
  char* fim;
  CONFERIR(atoi("  -42x") == -42 && atoll("9007199254740993") == 9007199254740993LL);
  CONFERIR(strtol("0x1fz", &fim, 0) == 31 && *fim == 'z');
  CONFERIR(strtol("0755", NULL, 0) == 493 && strtol("zz", NULL, 36) == 1295);
  errno = 0;
  CONFERIR(strtol("99999999999999999999", NULL, 10) == LONG_MAX && errno == ERANGE);
  CONFERIR(strtoll("-9223372036854775808", NULL, 10) == LLONG_MIN);
  CONFERIR(strtoul("-1", NULL, 10) == ULONG_MAX);
  CONFERIR(strtoull("18446744073709551615", NULL, 10) == ULLONG_MAX);
  errno = 0;
  CONFERIR(strtol("1", &fim, 1) == 0 && errno == EINVAL);
  const char* vazio = "  nada";
  CONFERIR(strtol(vazio, &fim, 10) == 0 && fim == vazio);
  return NULL;
}

CASO(reais) {
  char* fim;
  CONFERIR(strtod("1.5e3kg", &fim) == 1500.0 && strcmp(fim, "kg") == 0);
  CONFERIR(strtod("0x1.8p1", NULL) == 3.0 && strtof("0.1", NULL) == 0.1f);
  CONFERIR(isinf(strtod("-inf", NULL)) && isnan(strtod("nan", NULL)));
  CONFERIR(strtod("9007199254740993", NULL) == 9007199254740992.0);
  errno = 0;
  CONFERIR(strtod("1e999", NULL) == HUGE_VAL && errno == ERANGE);
  return NULL;
}

// O long double do Android tem 128 bits: 113 bits de precisão, contra os 53 do macOS.
CASO(reais_de_128_bits) {
  _Static_assert(sizeof(long double) == 16, "long double do Android");
  union {
    long double valor;
    uint64_t partes[2];
  } decimo = {.valor = strtold("0.1", NULL)};
  CONFERIR(decimo.partes[1] == 0x3ffb999999999999ULL && decimo.partes[0] == 0x999999999999999aULL);
  CONFERIR(strtold("0x1.0000000000000000000000000001p0", NULL) == 1.0L + 0x1p-112L);
  locale_t c = newlocale(LC_ALL_MASK, "C", NULL);
  char* fim;
  CONFERIR(da_libc_strtold_l("2.5;", &fim, c) == 2.5L && *fim == ';');
  CONFERIR(da_libc_strtoll_l("-77", NULL, 8, c) == -63);
  CONFERIR(da_libc_strtoull_l("ff", NULL, 16, c) == 255);
  freelocale(c);
  return NULL;
}

CASO(divisao) {
  const lldiv_t r = lldiv(-7000000000LL, 3);
  CONFERIR(r.quot == -2333333333LL && r.rem == -1);
  return NULL;
}

static int comparar(const void* a, const void* b) {
  const int x = *(const int*)a;
  const int y = *(const int*)b;
  return (x > y) - (x < y);
}

CASO(ordenacao_e_busca) {
  int valores[100];
  for (int i = 0; i < 100; i++) valores[i] = (i * 37) % 100;
  qsort(valores, 100, sizeof(int), comparar);
  for (int i = 0; i < 100; i++) CONFERIR(valores[i] == i);
  const int procurado = 63;
  const int ausente = 100;
  CONFERIR(bsearch(&procurado, valores, 100, sizeof(int), comparar) == &valores[63]);
  CONFERIR(bsearch(&ausente, valores, 100, sizeof(int), comparar) == NULL);
  return NULL;
}

const struct caso kNumeros[] = {
    {"números: inteiros", inteiros},
    {"números: reais", reais},
    {"números: reais de 128 bits", reais_de_128_bits},
    {"números: divisão", divisao},
    {"números: ordenação e busca", ordenacao_e_busca},
    {NULL, NULL},
};
