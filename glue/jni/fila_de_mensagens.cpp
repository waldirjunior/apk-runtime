// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Nativos de android.os.MessageQueue sobre a espera da camada de hospedeiro (crates/host, kqueue no
// macOS; ADR 0010), no lugar do NativeMessageQueue do libandroid_runtime, que usa o Looper do
// libutils sobre epoll.

#include <host/fila.h>
#include <log/log.h>
#include <nativehelper/JNIHelp.h>

#include <atomic>
#include <unordered_map>
#include <utility>
#include <vector>

#include "cola.h"

namespace apkruntime {
namespace {

struct Tratador {
  TratadorDeDescritor funcao;
  void* contexto;
};

struct FilaNativa {
  host_fila* fila;
  std::atomic<bool> esperando{false};
  // Os descritores observados por código nativo, como o Looper::addFd do libutils; os demais são
  // do Java (dispatchEvents). Só a thread dona da fila mexe neles.
  std::unordered_map<int32_t, Tratador> tratadores;
};

FilaNativa* F(jlong ptr) { return reinterpret_cast<FilaNativa*>(ptr); }

jmethodID gDispatchEvents;

jlong MessageQueue_nativeInit(JNIEnv* env, jclass) {
  int32_t erro = 0;
  host_fila* fila = host_fila_criar(&erro);
  if (fila == nullptr) {
    jniThrowExceptionFmt(env, "java/lang/RuntimeException",
                         "Unable to allocate native queue: errno %d", erro);
    return 0;
  }
  return reinterpret_cast<jlong>(new FilaNativa{fila});
}

void MessageQueue_nativeDestroy(JNIEnv*, jclass, jlong ptr) {
  host_fila_destruir(F(ptr)->fila);
  delete F(ptr);
}

void Anotar(void* contexto, int32_t descritor, int32_t eventos) {
  static_cast<std::vector<std::pair<int32_t, int32_t>>*>(contexto)->emplace_back(descritor,
                                                                                 eventos);
}

void MessageQueue_nativePollOnce(JNIEnv* env, jobject fila_java, jlong ptr, jint prazo_ms) {
  FilaNativa* f = F(ptr);
  std::vector<std::pair<int32_t, int32_t>> prontos;
  f->esperando.store(true, std::memory_order_release);
  const int32_t erro = host_fila_esperar(f->fila, prazo_ms, Anotar, &prontos);
  f->esperando.store(false, std::memory_order_release);
  LOG_ALWAYS_FATAL_IF(erro != 0, "espera da fila de mensagens falhou: errno %d", erro);
  for (const auto& [descritor, eventos] : prontos) {
    // Como o NativeMessageQueue: quem trata devolve os eventos que quer continuar observando.
    const auto tratador = f->tratadores.find(descritor);
    jint novos;
    if (tratador != f->tratadores.end()) {
      const Tratador t = tratador->second;
      novos = t.funcao(t.contexto, descritor, eventos);
      if (novos == 0) f->tratadores.erase(descritor);
    } else {
      novos = env->CallIntMethod(fila_java, gDispatchEvents, descritor, eventos);
    }
    if (env->ExceptionCheck()) return;
    const int32_t erro_ao_observar = host_fila_observar(f->fila, descritor, novos);
    LOG_ALWAYS_FATAL_IF(erro_ao_observar != 0,
                        "observar o descritor %d na fila de mensagens falhou: errno %d", descritor,
                        erro_ao_observar);
  }
}

void MessageQueue_nativeWake(JNIEnv*, jclass, jlong ptr) {
  const int32_t erro = host_fila_acordar(F(ptr)->fila);
  LOG_ALWAYS_FATAL_IF(erro != 0, "acordar a fila de mensagens falhou: errno %d", erro);
}

jboolean MessageQueue_nativeIsPolling(JNIEnv*, jclass, jlong ptr) {
  return F(ptr)->esperando.load(std::memory_order_acquire) ? JNI_TRUE : JNI_FALSE;
}

void MessageQueue_nativeSetFileDescriptorEvents(JNIEnv* env, jclass, jlong ptr, jint descritor,
                                                jint eventos) {
  const int32_t erro = host_fila_observar(F(ptr)->fila, descritor, eventos);
  if (erro != 0) {
    jniThrowExceptionFmt(env, "java/lang/RuntimeException",
                         "Unable to watch file descriptor %d: errno %d", descritor, erro);
  }
}

const JNINativeMethod kMetodos[] = {
    {"nativeInit", "()J", reinterpret_cast<void*>(MessageQueue_nativeInit)},
    {"nativeDestroy", "(J)V", reinterpret_cast<void*>(MessageQueue_nativeDestroy)},
    {"nativePollOnce", "(JI)V", reinterpret_cast<void*>(MessageQueue_nativePollOnce)},
    {"nativeWake", "(J)V", reinterpret_cast<void*>(MessageQueue_nativeWake)},
    {"nativeIsPolling", "(J)Z", reinterpret_cast<void*>(MessageQueue_nativeIsPolling)},
    {"nativeSetFileDescriptorEvents", "(JII)V",
     reinterpret_cast<void*>(MessageQueue_nativeSetFileDescriptorEvents)},
};

jfieldID gPonteiro;

}  // namespace

bool ObservarNaFila(JNIEnv* env, jobject fila_java, int32_t descritor, int32_t eventos,
                    TratadorDeDescritor funcao, void* contexto) {
  FilaNativa* f = F(env->GetLongField(fila_java, gPonteiro));
  if (f == nullptr) return false;
  if (host_fila_observar(f->fila, descritor, eventos) != 0) return false;
  if (eventos == 0) {
    f->tratadores.erase(descritor);
  } else {
    f->tratadores[descritor] = Tratador{funcao, contexto};
  }
  return true;
}

int RegistrarFilaDeMensagens(JNIEnv* env) {
  jclass classe = env->FindClass("android/os/MessageQueue");
  if (classe == nullptr) return JNI_ERR;
  gPonteiro = env->GetFieldID(classe, "mPtr", "J");
  if (gPonteiro == nullptr) return JNI_ERR;
  gDispatchEvents = env->GetMethodID(classe, "dispatchEvents", "(II)I");
  if (gDispatchEvents == nullptr) return JNI_ERR;
  return jniRegisterNativeMethods(env, "android/os/MessageQueue", kMetodos, NELEM(kMetodos));
}

}  // namespace apkruntime
