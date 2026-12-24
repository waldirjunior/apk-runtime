// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Nativos de android.os.Process sobre a camada de hospedeiro (crates/host; ADR 0010). A prioridade
// da thread que chama vira a classe de serviço do macOS (Degrau 1: o HandlerThread a define ao
// começar). Os demais nativos da classe (grupos de processo e cgroups, prioridade de outra thread,
// leitura do /proc, uid e gid por nome) não são registrados e falham com UnsatisfiedLinkError, com
// o nome do método. De android.app.ActivityThread, o pedido de devolver memória ao sistema que o
// framework faz depois de destruir ou recriar uma Activity.

#include <host/binder.h>
#include <nativehelper/JNIHelp.h>
#include <nativehelper/ScopedUtfChars.h>
#include <sys/sysctl.h>

#include "cola.h"

namespace apkruntime {
namespace {

void Process_setArgV0Native(JNIEnv* env, jclass, jstring nome) {
  ScopedUtfChars utf8(env, nome);
  if (utf8.c_str() != nullptr) host_processo_definir_nome_da_thread(utf8.c_str());
}

void Process_sendSignal(JNIEnv*, jclass, jint pid, jint sinal) {
  // Como o libandroid_runtime: sem pid válido não envia, e a falha do envio não volta ao Java.
  if (pid > 0) host_processo_enviar_sinal(pid, sinal);
}

// Como o android_util_Process.cpp: o errno da falha vira exceção (permissão negada vira
// SecurityException, o resto IllegalArgumentException).
void Process_setThreadPriority(JNIEnv* env, jclass, jint prioridade) {
  constexpr int32_t kEaccesDoAndroid = 13;
  constexpr int32_t kEpermDoAndroid = 1;
  const int32_t erro = host_processo_definir_prioridade_da_thread(prioridade);
  if (erro == kEaccesDoAndroid || erro == kEpermDoAndroid) {
    jniThrowExceptionFmt(env, "java/lang/SecurityException", "prioridade %d da thread negada",
                         prioridade);
  } else if (erro != 0) {
    jniThrowExceptionFmt(env, "java/lang/IllegalArgumentException",
                         "prioridade %d da thread recusada: errno %d do Android", prioridade, erro);
  }
}

// A CPU de todas as threads do processo desde o início, em milissegundos.
jlong Process_getElapsedCpuTime(JNIEnv*, jclass) {
  return static_cast<jlong>(clock_gettime_nsec_np(CLOCK_PROCESS_CPUTIME_ID) / 1000000);
}

// A memória do Mac, em bytes, e a parte dela que o macOS ainda entrega sem apertar os processos.
jlong Process_getTotalMemory(JNIEnv*, jclass) {
  uint64_t total = 0;
  size_t tamanho = sizeof(total);
  sysctlbyname("hw.memsize", &total, &tamanho, nullptr, 0);
  return static_cast<jlong>(total);
}

jlong Process_getFreeMemory(JNIEnv* env, jclass classe) {
  int livre_por_cento = 0;
  size_t tamanho = sizeof(livre_por_cento);
  sysctlbyname("kern.memorystatus_level", &livre_por_cento, &tamanho, nullptr, 0);
  return Process_getTotalMemory(env, classe) / 100 * livre_por_cento;
}

void ActivityThread_nPurgePendingResources(JNIEnv*, jobject) { host_processo_devolver_memoria(); }

const JNINativeMethod kMetodosDoActivityThread[] = {
    {"nPurgePendingResources", "()V",
     reinterpret_cast<void*>(ActivityThread_nPurgePendingResources)},
};

const JNINativeMethod kMetodos[] = {
    {"getElapsedCpuTime", "()J", reinterpret_cast<void*>(Process_getElapsedCpuTime)},
    {"getFreeMemory", "()J", reinterpret_cast<void*>(Process_getFreeMemory)},
    {"getTotalMemory", "()J", reinterpret_cast<void*>(Process_getTotalMemory)},
    {"setThreadPriority", "(I)V", reinterpret_cast<void*>(Process_setThreadPriority)},
    {"setArgV0Native", "(Ljava/lang/String;)V", reinterpret_cast<void*>(Process_setArgV0Native)},
    {"sendSignal", "(II)V", reinterpret_cast<void*>(Process_sendSignal)},
    {"sendSignalQuiet", "(II)V", reinterpret_cast<void*>(Process_sendSignal)},
};

}  // namespace

int RegistrarActivityThread(JNIEnv* env) {
  return jniRegisterNativeMethods(env, "android/app/ActivityThread", kMetodosDoActivityThread,
                                  NELEM(kMetodosDoActivityThread));
}

int RegistrarProcesso(JNIEnv* env) {
  return jniRegisterNativeMethods(env, "android/os/Process", kMetodos, NELEM(kMetodos));
}

}  // namespace apkruntime
