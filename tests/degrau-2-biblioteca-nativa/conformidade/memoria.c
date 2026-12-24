// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O alocador e os mapeamentos de <stdlib.h>, <malloc.h> e <sys/mman.h>, em páginas de 16 KB.

#include <errno.h>
#include <malloc.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

#include "casos.h"

CASO(alocador) {
  char* bloco = malloc(24);
  CONFERIR(bloco != NULL && (uintptr_t)bloco % 16 == 0);
  memcpy(bloco, "conteudo", 9);
  bloco = realloc(bloco, 100000);
  CONFERIR(bloco != NULL && strcmp(bloco, "conteudo") == 0);
  CONFERIR(realloc(bloco, 0) == NULL);
  int* zerado = calloc(100, sizeof(int));
  CONFERIR(zerado != NULL && zerado[0] == 0 && zerado[99] == 0);
  free(zerado);
  CONFERIR(calloc(SIZE_MAX / 2, 4) == NULL && errno == ENOMEM);
  void* alinhado = memalign(4096, 10);
  CONFERIR(alinhado != NULL && (uintptr_t)alinhado % 4096 == 0);
  free(alinhado);
  CONFERIR(posix_memalign(&alinhado, 64, 10) == 0 && (uintptr_t)alinhado % 64 == 0);
  free(alinhado);
  CONFERIR(posix_memalign(&alinhado, 24, 10) == EINVAL);
  return NULL;
}

CASO(mapeamentos) {
  const size_t pagina = (size_t)getpagesize();
  CONFERIR(pagina == 16384 && sysconf(_SC_PAGESIZE) == 16384);
  char* m = mmap(NULL, 2 * pagina, PROT_READ | PROT_WRITE,
                 MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0);
  CONFERIR(m != MAP_FAILED && m[0] == 0);
  memset(m, 0x5a, 2 * pagina);
  CONFERIR(mlock(m, pagina) == 0 && munlock(m, pagina) == 0);
  CONFERIR(madvise(m + pagina, pagina, MADV_DONTNEED) == 0 && m[pagina] == 0 && m[0] == 0x5a);
  CONFERIR(madvise(m, pagina, 9999) == -1 && errno == EINVAL);
  CONFERIR(mprotect(m, pagina, PROT_READ) == 0 && m[0] == 0x5a);
  CONFERIR(mprotect(m, pagina, PROT_READ | PROT_WRITE) == 0);
  m = mremap(m, 2 * pagina, 4 * pagina, MREMAP_MAYMOVE);
  CONFERIR(m != MAP_FAILED && m[0] == 0x5a && m[3 * pagina] == 0);
  CONFERIR(munmap(m, 4 * pagina) == 0);
  CONFERIR(mmap(NULL, 0, PROT_READ, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0) == MAP_FAILED);
  CONFERIR(errno == EINVAL);
  return NULL;
}

const struct caso kMemoria[] = {
    {"memória: alocador", alocador},
    {"memória: mapeamentos", mapeamentos},
    {NULL, NULL},
};
