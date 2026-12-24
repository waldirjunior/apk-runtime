#include <stdint.h>
#include <stdio.h>
#include <sys/mman.h>
#include <unistd.h>
int main(void) {
  uint64_t livre = 0, maior = 0, corrida = 0;
  for (uint64_t a = 0x10000; a < 0x100000000ull; a += 0x1000000) {
    uint64_t q = a & ~0xffffffull;
    if (!q) q = 0x1000000;
    void* p = mmap((void*)q, 0x1000000, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (p == (void*)q) {
      livre += 16;
      corrida += 16;
      if (corrida > maior) maior = corrida;
      *(int*)p = 1;
      munmap(p, 0x1000000);
    } else {
      if (p != MAP_FAILED) munmap(p, 0x1000000);
      corrida = 0;
    }
  }
  printf("abaixo de 4 GiB: %llu MiB livres, maior trecho %llu MiB; pagina %ld\n", livre, maior,
         sysconf(_SC_PAGESIZE));
}
