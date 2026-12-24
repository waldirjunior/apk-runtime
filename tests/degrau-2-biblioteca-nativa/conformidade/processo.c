// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O processo, o sistema que ele vê, as chamadas pelo número, os sinais, o tempo e os saltos.

#include <asm/hwcap.h>
#include <errno.h>
#include <limits.h>
#include <linux/futex.h>
#include <linux/random.h>
#include <locale.h>
#include <pthread.h>
#include <sched.h>
#include <setjmp.h>
#include <signal.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <sys/auxv.h>
#include <sys/prctl.h>
#include <sys/resource.h>
#include <sys/syscall.h>
#include <sys/system_properties.h>
#include <sys/time.h>
#include <sys/uio.h>
#include <sys/utsname.h>
#include <syslog.h>
#include <time.h>
#include <unistd.h>

#include "casos.h"

int* __errno(void);

CASO(identidade) {
  CONFERIR(getpid() > 0 && getuid() >= 10000 && gettid() > 0);
  errno = 77;
  CONFERIR(*__errno() == 77 && __errno() == &errno);
  CONFERIR(getenv("CONFORMIDADE_NAO_EXISTE") == NULL && getenv("PATH") != NULL);
  struct utsname u;
  CONFERIR(uname(&u) == 0 && strcmp(u.sysname, "Linux") == 0);
  CONFERIR(strcmp(u.machine, "aarch64") == 0);
  struct rusage uso;
  CONFERIR(getrusage(RUSAGE_SELF, &uso) == 0 && uso.ru_maxrss > 1024);
  CONFERIR(getrusage(99, &uso) == -1 && errno == EINVAL);
  char nome[16];
  CONFERIR(prctl(PR_SET_NAME, "conformidade_longa") == 0 && prctl(PR_GET_NAME, nome) == 0);
  CONFERIR(strcmp(nome, "conformidade_lo") == 0);
  return NULL;
}

CASO(limites_e_cpu) {
  CONFERIR(sysconf(_SC_PAGE_SIZE) == 16384 && sysconf(_SC_NPROCESSORS_ONLN) >= 1);
  CONFERIR(getauxval(AT_PAGESZ) == 16384);
  const unsigned long recursos = getauxval(AT_HWCAP);
  CONFERIR((recursos & (HWCAP_FP | HWCAP_ASIMD | HWCAP_AES | HWCAP_CRC32 | HWCAP_ATOMICS)) ==
           (HWCAP_FP | HWCAP_ASIMD | HWCAP_AES | HWCAP_CRC32 | HWCAP_ATOMICS));
  // Sem kernel que emule a leitura de ID_AA64*_EL1, o Runtime não a anuncia.
  CONFERIR((recursos & HWCAP_CPUID) == 0);
  errno = 0;
  CONFERIR(getauxval(9999) == 0 && errno == ENOENT);
  return NULL;
}

// A de conformidade.rs responde a esta propriedade e a nenhuma outra.
CASO(propriedades) {
  char valor[PROP_VALUE_MAX] = "antes";
  CONFERIR(__system_property_get("ro.arch", valor) == 5 && strcmp(valor, "arm64") == 0);
  CONFERIR(__system_property_get("nao.existe", valor) == 0 && valor[0] == '\0');
  return NULL;
}

CASO(chamadas_pelo_numero) {
  CONFERIR(syscall(SYS_gettid) == gettid());
  unsigned cpu = UINT_MAX;
  CONFERIR(syscall(SYS_getcpu, &cpu, NULL, NULL) == 0 && cpu < 1024);
  unsigned char bytes[32] = {0};
  CONFERIR(syscall(SYS_getrandom, bytes, sizeof(bytes), GRND_NONBLOCK) == sizeof(bytes));
  int palavra = 3;
  CONFERIR(syscall(SYS_futex, &palavra, FUTEX_WAIT_PRIVATE, 4, NULL) == -1 && errno == EAGAIN);
  const struct timespec prazo = {0, 1000000};
  CONFERIR(syscall(SYS_futex, &palavra, FUTEX_WAIT_PRIVATE, 3, &prazo) == -1);
  CONFERIR(errno == ETIMEDOUT);
  CONFERIR(syscall(SYS_futex, &palavra, FUTEX_WAKE_PRIVATE, 1) == 0);
  // O desenrolador de pilha do C++ pergunta assim se um endereço pode ser lido.
  CONFERIR(syscall(SYS_rt_sigprocmask, ~0, &palavra - 1, NULL, 8UL) == -1 && errno == EINVAL);
  CONFERIR(syscall(SYS_rt_sigprocmask, ~0, 16L, NULL, 8UL) == -1 && errno == EFAULT);
  char destino[6];
  const struct iovec aqui = {destino, sizeof(destino)};
  const struct iovec la = {(void*)"outra", 6};
  CONFERIR(syscall(SYS_process_vm_readv, getpid(), &aqui, 1UL, &la, 1UL, 0UL) == 6);
  CONFERIR(strcmp(destino, "outra") == 0);
  CONFERIR(syscall(9999) == -1 && errno == ENOSYS);
  return NULL;
}

static int gPalavra;

static void* esperar_na_palavra(void* resultado) {
  *(long*)resultado = syscall(SYS_futex, &gPalavra, FUTEX_WAIT_PRIVATE, 0, NULL);
  return NULL;
}

// Cada FUTEX_WAKE acorda uma das duas, conta a que acordou e deixa a outra dormindo.
CASO(futex_acorda_quem_espera) {
  pthread_t threads[2];
  long resultados[2] = {-1, -1};
  for (int i = 0; i < 2; i++) {
    CONFERIR(pthread_create(&threads[i], NULL, esperar_na_palavra, &resultados[i]) == 0);
  }
  for (int acordadas = 0; acordadas < 2;) {
    const long agora = syscall(SYS_futex, &gPalavra, FUTEX_WAKE_PRIVATE, 1);
    CONFERIR(agora == 0 || agora == 1);
    acordadas += (int)agora;
    sched_yield();
  }
  CONFERIR(syscall(SYS_futex, &gPalavra, FUTEX_WAKE_PRIVATE, INT_MAX) == 0);
  CONFERIR(pthread_join(threads[0], NULL) == 0 && pthread_join(threads[1], NULL) == 0);
  CONFERIR(resultados[0] == 0 && resultados[1] == 0);
  return NULL;
}

static volatile sig_atomic_t gSinal;
static void* volatile gContexto;

static void ao_receber(int sinal, siginfo_t* informacao, void* contexto) {
  gSinal = informacao->si_signo == sinal ? sinal : -1;
  gContexto = contexto;
}

// SIGPROF é 27 nos dois sistemas; SIGURG é 23 no Android e 16 no macOS.
CASO(sinais) {
  struct sigaction nova = {.sa_sigaction = ao_receber, .sa_flags = SA_SIGINFO | SA_RESTART};
  struct sigaction antiga;
  CONFERIR(sigfillset(&nova.sa_mask) == 0 && sigemptyset(&nova.sa_mask) == 0);
  CONFERIR(sigaction(SIGURG, &nova, &antiga) == 0 && antiga.sa_handler == SIG_DFL);
  CONFERIR(raise(SIGURG) == 0 && gSinal == SIGURG && gContexto != NULL);
  CONFERIR(sigaction(SIGURG, &antiga, &nova) == 0 && nova.sa_sigaction == ao_receber);
  CONFERIR(sigaction(SIGKILL, &antiga, NULL) == -1 && errno == EINVAL);
  return NULL;
}

CASO(tempo) {
  struct timespec antes;
  struct timespec depois;
  CONFERIR(clock_gettime(CLOCK_MONOTONIC, &antes) == 0);
  CONFERIR(nanosleep(&(struct timespec){0, 2000000}, NULL) == 0);
  CONFERIR(clock_gettime(CLOCK_MONOTONIC, &depois) == 0);
  CONFERIR((depois.tv_sec - antes.tv_sec) * 1000000000LL + depois.tv_nsec - antes.tv_nsec >=
           2000000);
  CONFERIR(clock_gettime(CLOCK_BOOTTIME, &antes) == 0 && clock_gettime(99, &antes) == -1);
  struct timeval agora;
  CONFERIR(gettimeofday(&agora, NULL) == 0);
  const time_t segundos = time(NULL);
  CONFERIR(segundos >= agora.tv_sec && segundos <= agora.tv_sec + 1);
  tzset();
  struct tm partes;
  const time_t momento = 1000000000;
  CONFERIR(localtime_r(&momento, &partes) == &partes && partes.tm_year == 101);
  CONFERIR(partes.tm_mon == 8 && partes.tm_min == 46 && partes.tm_sec == 40);
  locale_t c = newlocale(LC_ALL_MASK, "C", NULL);
  const struct tm data = {
      .tm_year = 124, .tm_mon = 1, .tm_mday = 29, .tm_hour = 13, .tm_wday = 4, .tm_yday = 59};
  char t[64];
  CONFERIR(strftime_l(t, sizeof(t), "%Y-%m-%d %H %a %b %j %p", &data, c) == 28);
  CONFERIR(strcmp(t, "2024-02-29 13 Thu Feb 060 PM") == 0);
  freelocale(c);
  return NULL;
}

__attribute__((noinline)) static void voltar(jmp_buf ponto, int valor) { longjmp(ponto, valor); }
__attribute__((noinline)) static void voltar_sem_mascara(jmp_buf ponto) { _longjmp(ponto, 0); }

CASO(saltos) {
  jmp_buf ponto;
  volatile int passagens = 0;
  volatile double real = 1.5;
  const int valor = setjmp(ponto);
  if (valor < 3) {
    passagens++;
    real *= 2;
    voltar(ponto, valor + 1);
  }
  CONFERIR(valor == 3 && passagens == 3 && real == 12.0);
  if (_setjmp(ponto) == 0) voltar_sem_mascara(ponto);
  return NULL;
}

// Escrevem no log, com a prioridade traduzida.
CASO(registro_do_sistema) {
  openlog("conformidade", LOG_PID, LOG_USER);
  syslog(LOG_WARNING, "aviso %d", 5);
  closelog();
  return NULL;
}

const struct caso kProcesso[] = {
    {"processo: identidade", identidade},
    {"processo: limites e CPU", limites_e_cpu},
    {"processo: propriedades", propriedades},
    {"processo: chamadas pelo número", chamadas_pelo_numero},
    {"processo: futex com quem espera", futex_acorda_quem_espera},
    {"processo: sinais", sinais},
    {"processo: tempo", tempo},
    {"processo: saltos", saltos},
    {"processo: registro do sistema", registro_do_sistema},
    {NULL, NULL},
};
