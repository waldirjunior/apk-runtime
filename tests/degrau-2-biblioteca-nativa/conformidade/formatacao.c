// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A família do printf e do scanf: as listas variádicas e a va_list na ABI do Android.

#include <errno.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <wchar.h>

#include "casos.h"

int __vsnprintf_chk(char*, size_t, int, size_t, const char*, va_list);

__attribute__((format(printf, 1, 2))) static char* alocado(const char* formato, ...) {
  va_list lista;
  va_start(lista, formato);
  char* texto = NULL;
  const int tamanho = vasprintf(&texto, formato, lista);
  va_end(lista);
  return tamanho >= 0 && (size_t)tamanho == strlen(texto) ? texto : NULL;
}

__attribute__((format(printf, 3, 4))) static int com_lista(char* destino, size_t tamanho,
                                                           const char* formato, ...) {
  va_list lista;
  va_start(lista, formato);
  const int r = vsnprintf(destino, tamanho, formato, lista);
  va_end(lista);
  return r;
}

__attribute__((format(printf, 3, 4))) static int conferida(char* destino, size_t tamanho,
                                                           const char* formato, ...) {
  va_list lista;
  va_start(lista, formato);
  const int r = __vsnprintf_chk(destino, tamanho, 0, tamanho, formato, lista);
  va_end(lista);
  return r;
}

__attribute__((format(scanf, 2, 3))) static int ler_com_lista(const char* texto,
                                                              const char* formato, ...) {
  va_list lista;
  va_start(lista, formato);
  const int r = vsscanf(texto, formato, lista);
  va_end(lista);
  return r;
}

CASO(inteiros_e_textos) {
  char t[128];
  CONFERIR(snprintf(t, sizeof(t), "%5d|%-5d|%05d|%+d|%x|%#X|%o", 42, 42, 42, 42, 255, 255, 8) ==
           32);
  CONFERIR(strcmp(t, "   42|42   |00042|+42|ff|0XFF|10") == 0);
  snprintf(t, sizeof(t), "%hhd %hd %ld %lld %zu %jd", 300, 70000, -1L, 1LL << 40, (size_t)7,
           (intmax_t)-9);
  CONFERIR(strcmp(t, "44 4464 -1 1099511627776 7 -9") == 0);
  snprintf(t, sizeof(t), "[%.3s] [%5s] [%-5s] [%c] [%*d]", "abcdef", "ab", "ab", 'x', 4, 9);
  CONFERIR(strcmp(t, "[abc] [   ab] [ab   ] [x] [   9]") == 0);
  snprintf(t, sizeof(t), "%2$s %1$d", 7, "sete");
  CONFERIR(strcmp(t, "sete 7") == 0);
  snprintf(t, sizeof(t), "%p %p %s", (void*)0x1234, NULL, (char*)NULL);
  CONFERIR(strcmp(t, "0x1234 0x0 (null)") == 0);
  CONFERIR(snprintf(t, 4, "abcdef") == 6 && strcmp(t, "abc") == 0);
  return NULL;
}

// Mais argumentos que registradores, com inteiros e reais intercalados: os que passam do oitavo de
// cada tipo vão para a pilha em posições de 8 bytes, e o de 128 bits alinhado em 16.
CASO(argumentos_na_pilha) {
  char t[256];
  snprintf(t, sizeof(t), "%d %g %d %g %d %g %d %g %d %g %d %g %d %g %d %g %d %g %d %g %Lg %d", 1,
           1.5, 2, 2.5, 3, 3.5, 4, 4.5, 5, 5.5, 6, 6.5, 7, 7.5, 8, 8.5, 9, 9.5, 10, 10.5, 11.5L,
           12);
  CONFERIR(strcmp(t, "1 1.5 2 2.5 3 3.5 4 4.5 5 5.5 6 6.5 7 7.5 8 8.5 9 9.5 10 10.5 11.5 12") == 0);
  return NULL;
}

CASO(reais) {
  char t[128];
  snprintf(t, sizeof(t), "%f %.2f %e %g %G %a", 3.14159, 2.675, 12345.678, 1e-5, 1e20, 1.0);
  CONFERIR(strcmp(t, "3.141590 2.67 1.234568e+04 1e-05 1E+20 0x1p+0") == 0);
  snprintf(t, sizeof(t), "%f %F %f", __builtin_inf(), -__builtin_inf(), __builtin_nan(""));
  CONFERIR(strcmp(t, "inf -INF nan") == 0);
  snprintf(t, sizeof(t), "%.40Lf", 0.1L);
  CONFERIR(strcmp(t, "0.1000000000000000000000000000000000048148") == 0);
  return NULL;
}

CASO(listas_prontas) {
  char* texto = alocado("%s=%d %.1f", "chave", 12, 0.25);
  CONFERIR(texto != NULL && strcmp(texto, "chave=12 0.2") == 0);
  free(texto);
  char t[16];
  CONFERIR(com_lista(t, sizeof(t), "%d-%s", 5, "x") == 3 && strcmp(t, "5-x") == 0);
  CONFERIR(conferida(t, sizeof(t), "%c%c", 'o', 'k') == 2 && strcmp(t, "ok") == 0);
  return NULL;
}

CASO(leitura) {
  int a = 0;
  int b = 0;
  char palavra[8];
  double real = 0;
  CONFERIR(sscanf("12 0x1f nome 2.5", "%d %i %7s %lf", &a, &b, palavra, &real) == 4);
  CONFERIR(a == 12 && b == 31 && strcmp(palavra, "nome") == 0 && real == 2.5);
  long double longo = 0;
  int lidos = 0;
  CONFERIR(sscanf("0.1:", "%Lf%n", &longo, &lidos) == 1 && longo == 0.1L && lidos == 3);
  CONFERIR(sscanf("a-b", "%2[a-z]-%c", palavra, palavra + 4) == 2 && palavra[4] == 'b');
  CONFERIR(sscanf("", "%d", &a) == EOF && sscanf("x", "%d", &a) == 0);
  CONFERIR(ler_com_lista("7/8", "%d/%d", &a, &b) == 2 && a == 7 && b == 8);
  return NULL;
}

CASO(largos) {
  wchar_t t[32];
  CONFERIR(swprintf(t, 32, L"%d %ls %s", 5, L"é", "ã") == 5 && wmemcmp(t, L"5 é ã", 6) == 0);
  CONFERIR(swprintf(t, 3, L"%s", "longo") == -1);
  return NULL;
}

const struct caso kFormatacao[] = {
    {"formatação: inteiros e textos", inteiros_e_textos},
    {"formatação: argumentos na pilha", argumentos_na_pilha},
    {"formatação: reais", reais},
    {"formatação: listas prontas", listas_prontas},
    {"formatação: leitura", leitura},
    {"formatação: largos", largos},
    {NULL, NULL},
};
