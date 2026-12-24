// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Textos e blocos de memória de <string.h>, com as versões conferidas do _FORTIFY_SOURCE.

#include <errno.h>
#include <libgen.h>
#include <locale.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#include "casos.h"

void* __memcpy_chk(void*, const void*, size_t, size_t);
void* __memset_chk(void*, int, size_t, size_t);
char* __strchr_chk(const char*, int, size_t);
size_t __strlen_chk(const char*, size_t);
char* __strncat_chk(char*, const char*, size_t, size_t);
char* __gnu_strerror_r(int, char*, size_t);

CASO(blocos) {
  char a[16] = "0123456789";
  char b[16];
  CONFERIR(memset(b, 0x1ff, sizeof(b)) == b && (unsigned char)b[15] == 0xff);
  CONFERIR(memcpy(b, a, 11) == b && memcmp(a, b, 11) == 0);
  CONFERIR(memmove(a + 2, a, 6) == a + 2 && memcmp(a, "0101234589", 10) == 0);
  CONFERIR(memcmp("a\x80", "a\x01", 2) > 0 && memcmp("x", "y", 0) == 0);
  CONFERIR(memchr("abc\0d", 'd', 5) != NULL && memchr("abc", 'd', 3) == NULL);
  CONFERIR(__memcpy_chk(b, "fim", 4, sizeof(b)) == b && strcmp(b, "fim") == 0);
  CONFERIR(__memset_chk(b, 'z', 3, sizeof(b)) == b && strcmp(b, "zzz") == 0);
  return NULL;
}

CASO(procura) {
  const char* texto = "caminho/do/arquivo";
  CONFERIR(strlen(texto) == 18 && strnlen(texto, 7) == 7 && strnlen(texto, 99) == 18);
  CONFERIR(strchr(texto, '/') == texto + 7 && strrchr(texto, '/') == texto + 10);
  CONFERIR(strchr(texto, 0) == texto + 18 && strchr(texto, 'z') == NULL);
  CONFERIR(strstr(texto, "do/") == texto + 8 && strstr(texto, "") == texto);
  CONFERIR(strstr(texto, "nada") == NULL);
  CONFERIR(__strlen_chk(texto, 19) == 18 && __strchr_chk(texto, 'd', 19) == texto + 8);
  return NULL;
}

CASO(comparacao) {
  CONFERIR(strcmp("abc", "abd") < 0 && strcmp("abc", "abc") == 0 && strcmp("\x80", "a") > 0);
  CONFERIR(strncmp("abcX", "abcY", 3) == 0 && strncmp("abcX", "abcY", 4) < 0);
  CONFERIR(strcasecmp("AbC", "aBc") == 0 && strcasecmp("a", "B") < 0);
  locale_t c = newlocale(LC_ALL_MASK, "C.UTF-8", NULL);
  CONFERIR(c != NULL);
  CONFERIR(strcoll_l("Z", "a", c) < 0 && strcoll_l("igual", "igual", c) == 0);
  char destino[4];
  CONFERIR(strxfrm_l(destino, "abcdef", sizeof(destino), c) == 6);
  CONFERIR(strxfrm_l(destino, "abc", sizeof(destino), c) == 3 && strcmp(destino, "abc") == 0);
  freelocale(c);
  return NULL;
}

CASO(copias) {
  char a[8] = "xxxxxxx";
  CONFERIR(strncpy(a, "ab", 5) == a && memcmp(a, "ab\0\0\0xx", 8) == 0);
  CONFERIR(strncat(a, "cdef", 2) == a && strcmp(a, "abcd") == 0);
  CONFERIR(__strncat_chk(a, "efgh", 1, sizeof(a)) == a && strcmp(a, "abcde") == 0);
  char* copia = strdup(a);
  CONFERIR(copia != a && strcmp(copia, a) == 0);
  free(copia);
  return NULL;
}

// Os números são os do Android: no macOS, 11, 35, 38 e 40 são outros erros.
CASO(mensagens_de_erro) {
  CONFERIR(strcmp(strerror(0), "Success") == 0);
  CONFERIR(strcmp(strerror(EAGAIN), "Try again") == 0);
  CONFERIR(strcmp(strerror(EDEADLK), "Resource deadlock would occur") == 0);
  CONFERIR(strcmp(strerror(ENOSYS), "Function not implemented") == 0);
  CONFERIR(strcmp(strerror(ELOOP), "Too many symbolic links encountered") == 0);
  CONFERIR(strcmp(strerror(1234), "Unknown error 1234") == 0);
  char texto[32];
  CONFERIR(strerror_r(ENOENT, texto, sizeof(texto)) == 0);
  CONFERIR(strcmp(texto, "No such file or directory") == 0);
  CONFERIR(strerror_r(ENOENT, texto, 5) == ERANGE && strcmp(texto, "No s") == 0);
  CONFERIR(strcmp(__gnu_strerror_r(EINTR, texto, sizeof(texto)), "Interrupted system call") == 0);
  return NULL;
}

CASO(pasta_do_caminho) {
  char a[] = "/data/local/tmp/";
  char b[] = "arquivo";
  char c[] = "/arquivo";
  CONFERIR(strcmp(dirname(a), "/data/local") == 0);
  CONFERIR(strcmp(dirname(b), ".") == 0 && strcmp(dirname(c), "/") == 0);
  return NULL;
}

const struct caso kTextos[] = {
    {"textos: blocos", blocos},
    {"textos: procura", procura},
    {"textos: comparação", comparacao},
    {"textos: cópias", copias},
    {"textos: mensagens de erro", mensagens_de_erro},
    {"textos: pasta do caminho", pasta_do_caminho},
    {NULL, NULL},
};
