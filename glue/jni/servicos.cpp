// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O registro de serviços do processo (Degrau B, B.3; ADR 0010): o objeto de contexto do binder, que
// o ServiceManager do framework pede a BinderInternal.getContextObject e que o ServiceManagerProxy
// pede a getNativeServiceManager, é o IServiceManager Java do Runtime
// (services/.../RegistroDeServicos.kt), instalado uma vez pelo próprio registro.

#include <nativehelper/JNIHelp.h>
#include <utils/Timers.h>

#include <atomic>
#include <mutex>

#include "cola.h"

namespace apkruntime {
namespace {

std::mutex gTrava;
jobject gRegistro = nullptr;

jobject Registro(JNIEnv* env) {
  std::lock_guard<std::mutex> trava(gTrava);
  if (gRegistro == nullptr) {
    jniThrowException(env, "java/lang/IllegalStateException",
                      "registro de serviços do Runtime não instalado no processo");
    return nullptr;
  }
  return env->NewLocalRef(gRegistro);
}

jobject BinderInternal_getContextObject(JNIEnv* env, jclass) { return Registro(env); }

// O que o GcWatcher do framework avisa a cada coleta de lixo. No Android, o libbinder anota o
// instante e zera a contagem de referências a binders de outros processos criadas desde a última
// coleta (que, passando de um limite, pede uma coleta). No Runtime todo binder está no processo
// (ADR 0010), e não há referência a binder de outro processo para contar: fica o instante.
std::atomic<int64_t> gUltimaColeta{0};

void BinderInternal_handleGc(JNIEnv*, jclass) {
  gUltimaColeta.store(systemTime(SYSTEM_TIME_MONOTONIC) / 1'000'000, std::memory_order_relaxed);
}

jobject ServiceManagerProxy_getNativeServiceManager(JNIEnv* env, jobject) { return Registro(env); }

const JNINativeMethod kMetodosDoBinderInternal[] = {
    {"getContextObject", "()Landroid/os/IBinder;",
     reinterpret_cast<void*>(BinderInternal_getContextObject)},
    {"handleGc", "()V", reinterpret_cast<void*>(BinderInternal_handleGc)},
};

const JNINativeMethod kMetodosDoProxy[] = {
    {"getNativeServiceManager", "()Landroid/os/IBinder;",
     reinterpret_cast<void*>(ServiceManagerProxy_getNativeServiceManager)},
};

}  // namespace

int RegistrarServicos(JNIEnv* env) {
  if (jniRegisterNativeMethods(env, "com/android/internal/os/BinderInternal",
                               kMetodosDoBinderInternal, NELEM(kMetodosDoBinderInternal)) < 0) {
    return JNI_ERR;
  }
  return jniRegisterNativeMethods(env, "android/os/ServiceManagerProxy", kMetodosDoProxy,
                                  NELEM(kMetodosDoProxy));
}

}  // namespace apkruntime

// Nativo de apkruntime.servicos.RegistroDeServicos, resolvido pelo nome no carregador de classes
// do Runtime.
extern "C" JNIEXPORT void JNICALL Java_apkruntime_servicos_RegistroDeServicos_instalarNoProcesso(
    JNIEnv* env, jclass, jobject registro) {
  std::lock_guard<std::mutex> trava(apkruntime::gTrava);
  if (apkruntime::gRegistro != nullptr) {
    jniThrowException(env, "java/lang/IllegalStateException",
                      "registro de serviços do Runtime já instalado no processo");
    return;
  }
  apkruntime::gRegistro = env->NewGlobalRef(registro);
}
