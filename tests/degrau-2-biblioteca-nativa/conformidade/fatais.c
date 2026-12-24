// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Os casos que acabam com o processo. Quem carrega roda cada um num processo próprio e confere o
// sinal ou o código de saída e o que ficou na saída de erro.

#include <android/log.h>
#include <android/set_abort_message.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#include "casos.h"

int __cxa_atexit(void (*)(void*), void*, void*);
void* __memcpy_chk(void*, const void*, size_t, size_t);
ssize_t __read_chk(int, void*, size_t, size_t);
_Noreturn void __assert2(const char*, int, const char*, const char*);

static void avisar(void* texto) { write(STDERR_FILENO, texto, strlen(texto)); }

// Escreve além do vetor, por cima do canário: quem chama __stack_chk_fail é a conferência que o
// compilador põe no fim da função, com o canário que o loader entrega.
static __attribute__((noinline)) void estourar_a_pilha(size_t tamanho) {
  char vetor[8];
  memset(vetor, 1, tamanho);
  write(STDERR_FILENO, vetor, 0);
}

void conformidade_fatal(const char* nome) {
  static int esta;
  char destino[4];
  __cxa_atexit(avisar, "registro de fim executado\n", &esta);
  if (strcmp(nome, "exit") == 0) exit(5);
  if (strcmp(nome, "_exit") == 0) _exit(7);
  if (strcmp(nome, "abort") == 0) {
    android_set_abort_message("motivo do fim");
    abort();
  }
  if (strcmp(nome, "__assert2") == 0) __assert2("arquivo.c", 12, "funcao", "x > 0");
  if (strcmp(nome, "__stack_chk_fail") == 0) estourar_a_pilha(24);
  if (strcmp(nome, "__android_log_assert") == 0) {
    __android_log_assert("x > 0", "conformidade", "valor %d", -3);
  }
  if (strcmp(nome, "__read_chk") == 0) __read_chk(STDIN_FILENO, destino, 9, sizeof(destino));
  if (strcmp(nome, "__memcpy_chk") == 0) __memcpy_chk(destino, "comprido", 9, sizeof(destino));
}
