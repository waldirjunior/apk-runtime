// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Travas, condições, execução única e semáforos, com os objetos no tamanho e nos inicializadores do
// Android: 40, 48, 56, 4 e 16 bytes.

#include <errno.h>
#include <pthread.h>
#include <semaphore.h>
#include <time.h>

#include "casos.h"

_Static_assert(sizeof(pthread_mutex_t) == 40 && sizeof(pthread_cond_t) == 48, "do Android");
_Static_assert(sizeof(pthread_rwlock_t) == 56 && sizeof(sem_t) == 16, "do Android");
_Static_assert(sizeof(pthread_once_t) == 4, "do Android");

static pthread_mutex_t gTrava = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t gCondicao = PTHREAD_COND_INITIALIZER;
static pthread_rwlock_t gLeitores = PTHREAD_RWLOCK_INITIALIZER;
static pthread_once_t gUmaVez = PTHREAD_ONCE_INIT;
static sem_t gSemaforo;
static int gContador;
static int gPronto;
static int gVezes;

static void* somar(void* sem_uso) {
  for (int i = 0; i < 20000; i++) {
    pthread_mutex_lock(&gTrava);
    gContador++;
    pthread_mutex_unlock(&gTrava);
  }
  return sem_uso;
}

CASO(travas) {
  pthread_t t[4];
  for (int i = 0; i < 4; i++) CONFERIR(pthread_create(&t[i], NULL, somar, NULL) == 0);
  for (int i = 0; i < 4; i++) CONFERIR(pthread_join(t[i], NULL) == 0);
  CONFERIR(gContador == 80000);
  CONFERIR(pthread_mutex_lock(&gTrava) == 0 && pthread_mutex_trylock(&gTrava) == EBUSY);
  CONFERIR(pthread_mutex_unlock(&gTrava) == 0);
  pthread_mutexattr_t a;
  pthread_mutex_t m;
  CONFERIR(pthread_mutexattr_init(&a) == 0);
  CONFERIR(pthread_mutexattr_settype(&a, PTHREAD_MUTEX_RECURSIVE) == 0);
  CONFERIR(pthread_mutex_init(&m, &a) == 0 && pthread_mutex_lock(&m) == 0);
  CONFERIR(pthread_mutex_lock(&m) == 0 && pthread_mutex_trylock(&m) == 0);
  CONFERIR(pthread_mutex_unlock(&m) == 0 && pthread_mutex_unlock(&m) == 0);
  CONFERIR(pthread_mutex_unlock(&m) == 0 && pthread_mutex_unlock(&m) == EPERM);
  CONFERIR(pthread_mutex_destroy(&m) == 0);
  CONFERIR(pthread_mutexattr_settype(&a, PTHREAD_MUTEX_ERRORCHECK) == 0);
  CONFERIR(pthread_mutex_init(&m, &a) == 0 && pthread_mutex_lock(&m) == 0);
  CONFERIR(pthread_mutex_lock(&m) == EDEADLK && pthread_mutex_unlock(&m) == 0);
  CONFERIR(pthread_mutex_destroy(&m) == 0 && pthread_mutexattr_destroy(&a) == 0);
  return NULL;
}

static void* avisar(void* todos) {
  pthread_mutex_lock(&gTrava);
  gPronto++;
  if (todos != NULL) {
    pthread_cond_broadcast(&gCondicao);
  } else {
    pthread_cond_signal(&gCondicao);
  }
  pthread_mutex_unlock(&gTrava);
  return NULL;
}

CASO(condicoes) {
  pthread_t t;
  for (int volta = 1; volta <= 2; volta++) {
    CONFERIR(pthread_mutex_lock(&gTrava) == 0);
    CONFERIR(pthread_create(&t, NULL, avisar, volta == 2 ? &t : NULL) == 0);
    while (gPronto < volta) CONFERIR(pthread_cond_wait(&gCondicao, &gTrava) == 0);
    CONFERIR(pthread_mutex_unlock(&gTrava) == 0 && pthread_join(t, NULL) == 0);
  }
  pthread_cond_t c;
  struct timespec prazo;
  CONFERIR(pthread_cond_init(&c, NULL) == 0 && clock_gettime(CLOCK_REALTIME, &prazo) == 0);
  prazo.tv_nsec += 1000000;
  if (prazo.tv_nsec >= 1000000000) {
    prazo.tv_sec++;
    prazo.tv_nsec -= 1000000000;
  }
  CONFERIR(pthread_mutex_lock(&gTrava) == 0);
  CONFERIR(pthread_cond_timedwait(&c, &gTrava, &prazo) == ETIMEDOUT);
  CONFERIR(pthread_mutex_unlock(&gTrava) == 0 && pthread_cond_destroy(&c) == 0);
  return NULL;
}

CASO(leitores_e_escritor) {
  CONFERIR(pthread_rwlock_rdlock(&gLeitores) == 0 && pthread_rwlock_rdlock(&gLeitores) == 0);
  CONFERIR(pthread_rwlock_unlock(&gLeitores) == 0 && pthread_rwlock_unlock(&gLeitores) == 0);
  pthread_rwlock_t r;
  CONFERIR(pthread_rwlock_init(&r, NULL) == 0 && pthread_rwlock_wrlock(&r) == 0);
  CONFERIR(pthread_rwlock_wrlock(&r) == EDEADLK && pthread_rwlock_rdlock(&r) == EDEADLK);
  CONFERIR(pthread_rwlock_unlock(&r) == 0 && pthread_rwlock_unlock(&r) == EPERM);
  CONFERIR(pthread_rwlock_destroy(&r) == 0);
  return NULL;
}

static void contar_uma_vez(void) { gVezes++; }

CASO(uma_vez) {
  CONFERIR(pthread_once(&gUmaVez, contar_uma_vez) == 0);
  CONFERIR(pthread_once(&gUmaVez, contar_uma_vez) == 0 && gVezes == 1);
  return NULL;
}

static void* postar(void* sem_uso) {
  sem_post(&gSemaforo);
  return sem_uso;
}

CASO(semaforos) {
  pthread_t t;
  CONFERIR(sem_init(&gSemaforo, 0, 1) == 0 && sem_wait(&gSemaforo) == 0);
  CONFERIR(pthread_create(&t, NULL, postar, NULL) == 0 && sem_wait(&gSemaforo) == 0);
  CONFERIR(pthread_join(t, NULL) == 0 && sem_destroy(&gSemaforo) == 0);
  CONFERIR(sem_init(&gSemaforo, 0, 0x80000000u) == -1 && errno == EINVAL);
  return NULL;
}

const struct caso kSincronia[] = {
    {"sincronia: travas", travas},
    {"sincronia: condições", condicoes},
    {"sincronia: leitores e escritor", leitores_e_escritor},
    {"sincronia: uma vez", uma_vez},
    {"sincronia: semáforos", semaforos},
    {NULL, NULL},
};
