// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Os fluxos de <stdio.h>, com o FILE do Android e os três padrões pelo endereço em __sF e stderr.

#include <errno.h>
#include <fcntl.h>
#include <stdarg.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#include <wchar.h>

#include "casos.h"

// O FILE do Android até o API 23, com o tamanho com que o app acha os três em __sF.
struct fluxo_antigo {
  char conteudo[152];
};
extern struct fluxo_antigo __sF[];
size_t __fwrite_chk(const void*, size_t, size_t, FILE*, size_t);

__attribute__((format(printf, 2, 3))) static int imprimir(FILE* f, const char* formato, ...) {
  va_list lista;
  va_start(lista, formato);
  const int r = vfprintf(f, formato, lista);
  va_end(lista);
  return r;
}

CASO(padroes) {
  CONFERIR(fileno((FILE*)&__sF[0]) == 0 && fileno((FILE*)&__sF[1]) == 1);
  CONFERIR(fileno((FILE*)&__sF[2]) == 2 && fileno(stderr) == 2);
  return NULL;
}

CASO(escrita_e_leitura) {
  FILE* f = fopen(PASTA "fluxo", "w+e");
  CONFERIR(f != NULL);
  CONFERIR(fprintf(f, "%d %s %.1f\n", 7, "sete", 7.5) == 11 && imprimir(f, "%c%d\n", 'n', 9) == 3);
  CONFERIR(fputc('A', f) == 'A' && fwrite("bcd", 1, 3, f) == 3);
  CONFERIR(__fwrite_chk("ef", 1, 2, f, 2) == 2 && fflush(f) == 0);
  CONFERIR(ftell(f) == 20 && ftello(f) == 20 && fseek(f, 0, SEEK_SET) == 0);
  int numero = 0;
  char palavra[8];
  float real = 0;
  CONFERIR(fscanf(f, "%d %7s %f", &numero, palavra, &real) == 3);
  CONFERIR(numero == 7 && strcmp(palavra, "sete") == 0 && real == 7.5f && getc(f) == '\n');
  char linha[8];
  CONFERIR(fgets(linha, sizeof(linha), f) == linha && strcmp(linha, "n9\n") == 0);
  CONFERIR(getc(f) == 'A' && ungetc('Z', f) == 'Z');
  CONFERIR(fread(linha, 1, sizeof(linha), f) == 6 && memcmp(linha, "Zbcdef", 6) == 0);
  CONFERIR(feof(f) && getc(f) == EOF && fseeko(f, -2, SEEK_END) == 0 && getc(f) == 'e');
  CONFERIR(fclose(f) == 0 && remove(PASTA "fluxo") == 0);
  CONFERIR(fopen(PASTA "fluxo", "r") == NULL && errno == ENOENT);
  return NULL;
}

CASO(largos_e_descritor) {
  const int descritor = open(PASTA "largos", O_RDWR | O_CREAT | O_TRUNC, 0600);
  FILE* f = fdopen(descritor, "w+");
  CONFERIR(f != NULL && fileno(f) == descritor);
  CONFERIR(fputwc(L'€', f) == L'€' && fputwc(L'x', f) == L'x' && fseek(f, 0, SEEK_SET) == 0);
  CONFERIR(getwc(f) == L'€' && ungetwc(L'ã', f) == L'ã' && getwc(f) == L'ã');
  CONFERIR(getwc(f) == L'x' && getwc(f) == WEOF && fclose(f) == 0);
  CONFERIR(close(descritor) == -1 && errno == EBADF && unlink(PASTA "largos") == 0);
  return NULL;
}

CASO(sem_buffer) {
  FILE* f = fopen(PASTA "direto", "w");
  setbuf(f, NULL);
  fputc('d', f);
  char t[2];
  const int leitura = open(PASTA "direto", O_RDONLY);
  CONFERIR(read(leitura, t, 2) == 1 && t[0] == 'd');
  CONFERIR(close(leitura) == 0 && fclose(f) == 0 && unlink(PASTA "direto") == 0);
  return NULL;
}

// Vai para a saída de erro, como no Android.
CASO(perror_na_saida_de_erro) {
  errno = ENOENT;
  perror("conformidade");
  return NULL;
}

// O Runtime não executa programas: popen falha como para um app sem permissão.
CASO(comandos) {
  CONFERIR(popen("true", "r") == NULL && errno == EACCES);
  FILE* f = fopen(PASTA "comum", "w");
  CONFERIR(f != NULL && pclose(f) == 0);
  CONFERIR(unlink(PASTA "comum") == 0);
  return NULL;
}

const struct caso kFluxos[] = {
    {"fluxos: padrões", padroes},
    {"fluxos: escrita e leitura", escrita_e_leitura},
    {"fluxos: largos e descritor", largos_e_descritor},
    {"fluxos: sem buffer", sem_buffer},
    {"fluxos: perror", perror_na_saida_de_erro},
    {"fluxos: comandos", comandos},
    {NULL, NULL},
};
