// Carrega uma .so x86_64 do Android num processo x86_64 do macOS (Rosetta), com a leitura do
// canário (mov r64, fs:[0x28], 9 bytes) trocada por mov r64, [rip+d] e um nop de 2 bytes. O lado do
// hospedeiro que chama a biblioteca e o que ela chama de volta usam a convenção Win64 (ms_abi).
#include <dlfcn.h>
#include <fcntl.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>

typedef struct {
  unsigned char i[16];
  uint16_t tipo, maq;
  uint32_t v;
  uint64_t ent, ph, sh;
  uint32_t fl;
  uint16_t eh, phs, phn, shs, shn, shx;
} Eh;
typedef struct {
  uint32_t t, f;
  uint64_t off, va, pa, fs, ms, al;
} Ph;
typedef struct {
  int64_t tag;
  uint64_t v;
} Dyn;
typedef struct {
  uint32_t nome;
  uint8_t info, outro;
  uint16_t sec;
  uint64_t valor, tam;
} Sym;
typedef struct {
  uint64_t off, info;
  int64_t ad;
} Rela;

static uint8_t* B;
static Sym* S;
static char* T;
static size_t NS;
static int volta;  // quantas vezes a biblioteca chamou o hospedeiro
static int errno_do_app;
static int* errno_app(void) { return &errno_do_app; }
__attribute__((ms_abi)) static void encher_win64(void* p, uint64_t n, double conferir) {
  volta += conferir == 1.5;
  memset(p, 0x5a, n);
}
static void encher(void* p, size_t n) { encher_win64(p, n, 1.5); }
static const char* nome(void) { return "teste"; }
static uint32_t sorteio(void) { return 7; }
static void falha_do_canario(void) {
  puts("canario corrompido");
  _exit(3);
}
static void sem_simbolo(void) {
  puts("simbolo ausente chamado");
  _exit(4);
}

static void* externo(const char* n) {
  if (!strcmp(n, "__stack_chk_fail")) return (void*)falha_do_canario;
  if (!strcmp(n, "__errno")) return (void*)errno_app;
  if (n[0] == '_' && n[1] == '_') return (void*)sem_simbolo;
  void* p = dlsym(RTLD_DEFAULT, n);
  return p ? p : (void*)sem_simbolo;
}
static void* achar(const char* n) {
  for (size_t i = 0; i < NS; i++)
    if (S[i].sec && !strcmp(T + S[i].nome, n)) return B + S[i].valor;
  printf("nao achei %s\n", n);
  exit(2);
}
static void caiu(int s) {
  (void)s;
  const char m[] = "caiu: SIGSEGV na leitura de fs:[0x28]\n";
  write(1, m, sizeof m - 1);
  _exit(11);
}

int main(int c, char** v) {
  int trocar = c < 3;
  signal(SIGSEGV, caiu);
  signal(SIGBUS, caiu);
  setvbuf(stdout, 0, _IONBF, 0);
  int fd = open(v[1], O_RDONLY);
  struct stat st;
  fstat(fd, &st);
  uint8_t* a = mmap(0, st.st_size, PROT_READ, MAP_PRIVATE, fd, 0);
  Eh* e = (Eh*)a;
  Ph* p = (Ph*)(a + e->ph);
  uint64_t fim = 0;
  Dyn* d = 0;
  for (int i = 0; i < e->phn; i++)
    if (p[i].t == 1 && p[i].va + p[i].ms > fim) fim = p[i].va + p[i].ms;
  uint64_t can = (fim + 0xfff) & ~0xfffull;
  B = mmap(0, can + 4096, PROT_READ | PROT_WRITE | PROT_EXEC, MAP_PRIVATE | MAP_ANON, -1, 0);
  *(uint64_t*)(B + can) = 0x1122334455667700ull;
  int n = 0;
  for (int i = 0; i < e->phn; i++) {
    if (p[i].t == 2) d = (Dyn*)(B + p[i].va);
    if (p[i].t != 1) continue;
    memcpy(B + p[i].va, a + p[i].off, p[i].fs);
    if (!(p[i].f & 1) || !trocar) continue;
    uint8_t* q = B + p[i].va;
    for (uint64_t k = 0; k + 9 <= p[i].fs; k++)
      if (q[k] == 0x64 && (q[k + 1] & 0xfb) == 0x48 && q[k + 2] == 0x8b && (q[k + 3] & 0xc7) == 4 &&
          q[k + 4] == 0x25 && *(uint32_t*)(q + k + 5) == 0x28) {
        uint8_t rex = q[k + 1], m = q[k + 3];
        int32_t dist = (int32_t)(B + can - (q + k + 7));
        q[k] = rex;
        q[k + 1] = 0x8b;
        q[k + 2] = (m & 0x38) | 5;
        memcpy(q + k + 3, &dist, 4);
        q[k + 7] = 0x66;
        q[k + 8] = 0x90;
        n++;
      }
  }
  Rela *r = 0, *j = 0;
  uint64_t rn = 0, jn = 0;
  void (**ini)(void) = 0;
  uint64_t in = 0;
  uint32_t* gnu = 0;
  for (; d->tag; d++) switch (d->tag) {
      case 5:
        T = (char*)B + d->v;
        break;
      case 6:
        S = (Sym*)(B + d->v);
        break;
      case 7:
        r = (Rela*)(B + d->v);
        break;
      case 8:
        rn = d->v / 24;
        break;
      case 23:
        j = (Rela*)(B + d->v);
        break;
      case 2:
        jn = d->v / 24;
        break;
      case 25:
        ini = (void*)(B + d->v);
        break;
      case 27:
        in = d->v / 8;
        break;
      case 0x6ffffef5:
        gnu = (uint32_t*)(B + d->v);
        break;
    }
  NS = ((uint64_t)((uint8_t*)T - (uint8_t*)S)) / 24;
  if (NS > 100000) NS = gnu[1];
  for (int l = 0; l < 2; l++)
    for (uint64_t i = 0; i < (l ? jn : rn); i++) {
      Rela* x = (l ? j : r) + i;
      Sym* s = S + (x->info >> 32);
      uint64_t* alvo = (uint64_t*)(B + x->off);
      if ((uint32_t)x->info == 8)
        *alvo = (uint64_t)B + x->ad;
      else
        *alvo = (s->sec ? (uint64_t)B + s->valor : (uint64_t)externo(T + s->nome)) + x->ad;
    }
  for (uint64_t i = 0; i < in; i++)
    if (ini[i] && ini[i] != (void*)-1) ini[i]();
  printf("canarios trocados: %d\n", n);
  static void* impl[6];
  impl[0] = (void*)nome;
  impl[1] = (void*)sorteio;
  impl[4] = (void*)encher;
  ((int (*)(void*))achar("randombytes_set_implementation"))(impl);
  uint8_t h[32], k[32];
  char hex[65];
  ((int (*)(uint8_t*, const char*, unsigned long long))achar("crypto_hash_sha256"))(h, "abc", 3);
  for (int i = 0; i < 32; i++) sprintf(hex + 2 * i, "%02x", h[i]);
  printf("sha256(abc) = %s\n", hex);
  int ok = !strcmp(hex, "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
  ((void (*)(void*, size_t))achar("randombytes_buf"))(k, 32);
  ok &= k[0] == 0x5a && k[31] == 0x5a && volta == 1;
  uint8_t pub[32], sec[64], sig[64];
  unsigned long long sl;
  ((int (*)(void*, void*))achar("crypto_sign_keypair"))(pub, sec);
  ((int (*)(void*, void*, const void*, unsigned long long, const void*))achar(
      "crypto_sign_detached"))(sig, &sl, "ola", 3, sec);
  int bom = ((int (*)(const void*, const void*, unsigned long long, const void*))achar(
      "crypto_sign_verify_detached"))(sig, "ola", 3, pub);
  sig[5] ^= 1;
  int ruim = ((int (*)(const void*, const void*, unsigned long long, const void*))achar(
      "crypto_sign_verify_detached"))(sig, "ola", 3, pub);
  ok &= bom == 0 && ruim == -1;
  printf("retorno pela Win64: %d; assinatura ed25519 confere: %d, alterada recusada: %d\n%s\n",
         volta, bom == 0, ruim == -1, ok ? "PASSOU" : "FALHOU");
  return !ok;
}
