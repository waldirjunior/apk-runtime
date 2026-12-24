// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Threads, atributos, valores por thread, política e máscara de sinais de <pthread.h>.

#include <errno.h>
#include <pthread.h>
#include <sched.h>
#include <signal.h>
#include <stdint.h>
#include <string.h>
#include <unistd.h>

#include "casos.h"

int __cxa_thread_atexit_impl(void (*)(void*), void*, void*);
extern void* __dso_handle;

static void* devolver_o_dobro(void* n) { return (void*)((uintptr_t)n * 2); }

static void* tamanho_da_pilha(void* sem_uso) {
  (void)sem_uso;
  pthread_attr_t a;
  void* base = NULL;
  size_t tamanho = 0;
  if (pthread_getattr_np(pthread_self(), &a) != 0) return NULL;
  pthread_attr_getstack(&a, &base, &tamanho);
  pthread_attr_destroy(&a);
  const char* aqui = (const char*)&tamanho;
  return aqui >= (char*)base && aqui < (char*)base + tamanho ? (void*)tamanho : NULL;
}

CASO(criacao) {
  pthread_t t;
  void* retorno = NULL;
  CONFERIR(pthread_create(&t, NULL, devolver_o_dobro, (void*)21) == 0);
  CONFERIR(!pthread_equal(t, pthread_self()) && pthread_equal(pthread_self(), pthread_self()));
  CONFERIR(pthread_join(t, &retorno) == 0 && (uintptr_t)retorno == 42);
  pthread_attr_t a;
  size_t guarda = 0;
  CONFERIR(pthread_attr_init(&a) == 0 && pthread_attr_setstacksize(&a, 100) == EINVAL);
  CONFERIR(pthread_attr_setstacksize(&a, 4 << 20) == 0);
  CONFERIR(pthread_attr_getguardsize(&a, &guarda) == 0 && guarda == (size_t)getpagesize());
  CONFERIR(pthread_create(&t, &a, tamanho_da_pilha, NULL) == 0 && pthread_attr_destroy(&a) == 0);
  CONFERIR(pthread_join(t, &retorno) == 0 && (uintptr_t)retorno >= (4 << 20) - 65536);
  CONFERIR(pthread_create(&t, NULL, devolver_o_dobro, NULL) == 0 && pthread_detach(t) == 0);
  CONFERIR(pthread_join(pthread_self(), NULL) == EDEADLK && sched_yield() == 0);
  return NULL;
}

static pthread_key_t gChave;
static uintptr_t gDestruido;
static uintptr_t gDoCpp;

static void destruir(void* valor) { gDestruido = (uintptr_t)valor; }
static void destruir_do_cpp(void* valor) { gDoCpp = (uintptr_t)valor; }

static void* usar_a_chave(void* valor) {
  if (pthread_getspecific(gChave) != NULL) return NULL;
  pthread_setspecific(gChave, valor);
  __cxa_thread_atexit_impl(destruir_do_cpp, (char*)valor + 1, &__dso_handle);
  return pthread_getspecific(gChave);
}

CASO(valores_por_thread) {
  pthread_t t;
  void* retorno = NULL;
  CONFERIR(pthread_key_create(&gChave, destruir) == 0);
  CONFERIR(pthread_create(&t, NULL, usar_a_chave, (void*)7) == 0 && pthread_join(t, &retorno) == 0);
  CONFERIR((uintptr_t)retorno == 7 && gDestruido == 7 && gDoCpp == 8);
  CONFERIR(pthread_getspecific(gChave) == NULL && pthread_key_delete(gChave) == 0);
  CONFERIR(pthread_setspecific(gChave, &t) == EINVAL);
  return NULL;
}

CASO(nome_politica_e_sinais) {
  CONFERIR(pthread_setname_np(pthread_self(), "conforme") == 0);
  CONFERIR(pthread_setname_np(pthread_self(), "nome_longo_demais") == ERANGE);
  int politica = -1;
  struct sched_param p = {-1};
  CONFERIR(pthread_getschedparam(pthread_self(), &politica, &p) == 0);
  CONFERIR(politica == SCHED_OTHER && p.sched_priority == 0);
  CONFERIR(pthread_setschedparam(pthread_self(), SCHED_OTHER, &p) == 0);
  p.sched_priority = 10;
  CONFERIR(pthread_setschedparam(pthread_self(), SCHED_FIFO, &p) == EPERM);
  // O conjunto do Android em 64 bits tem 64 sinais; o SIGUSR1 é o 10.
  union {
    sigset_t conjunto;
    uint64_t bits;
  } nova = {.bits = 1UL << 9}, antiga, atual;
  CONFERIR(pthread_sigmask(SIG_BLOCK, &nova.conjunto, &antiga.conjunto) == 0);
  CONFERIR(pthread_sigmask(SIG_SETMASK, &antiga.conjunto, &atual.conjunto) == 0);
  CONFERIR(atual.bits == (antiga.bits | nova.bits));
  CONFERIR(pthread_kill(pthread_self(), 0) == 0 && pthread_kill(pthread_self(), 999) == EINVAL);
  return NULL;
}

const struct caso kThreads[] = {
    {"threads: criação", criacao},
    {"threads: valores por thread", valores_por_thread},
    {"threads: nome, política e sinais", nome_politica_e_sinais},
    {NULL, NULL},
};
