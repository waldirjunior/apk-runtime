// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Nativos de android.view.InputChannel do Runtime (Degrau B, B.6): o canal pelo qual o serviço de
// janelas liga a janela aos eventos de entrada, sobre os canais da camada de hospedeiro
// (crates/host), no lugar do android_view_InputChannel.cpp, que usa o libinput. O serviço de
// janelas abre o par e entrega à janela o lado dela. Os eventos não passam pelo canal: o receptor
// da janela (receptor_de_entrada.cpp) os recebe da fila de eventos do hospedeiro. Os nativos que
// levam o canal por Parcel não são registrados, porque o serviço de janelas roda no processo do app
// e o canal não cruza processo.

#include <host/entrada.h>
#include <nativehelper/JNIHelp.h>
#include <nativehelper/ScopedLocalRef.h>
#include <nativehelper/ScopedUtfChars.h>

#include <memory>

#include "cola.h"

namespace apkruntime {
namespace {

// O Binder que identifica a janela para o serviço de entrada: um por par, o mesmo nos dois lados e
// nas cópias deles, até a última sair.
using Ficha = std::shared_ptr<_jobject>;

Ficha NovaFicha(JNIEnv* env) {
  ScopedLocalRef<jclass> binder(env, env->FindClass("android/os/Binder"));
  if (binder.get() == nullptr) return nullptr;
  jmethodID construtor = env->GetMethodID(binder.get(), "<init>", "()V");
  ScopedLocalRef<jobject> ficha(env, env->NewObject(binder.get(), construtor));
  if (ficha.get() == nullptr) return nullptr;
  return Ficha(env->NewGlobalRef(ficha.get()),
               [](jobject global) { AmbienteDaThread()->DeleteGlobalRef(global); });
}

// O objeto nativo do InputChannel. Como o NativeInputChannel do Android, o dispose solta o canal e
// o objeto fica até o finalizador.
struct ObjetoDoCanal {
  host_canal* canal;
  Ficha ficha;
};

ObjetoDoCanal* C(jlong ptr) { return reinterpret_cast<ObjetoDoCanal*>(ptr); }

void SoltarCanal(ObjetoDoCanal* c) {
  if (c->canal != nullptr) host_canal_destruir(c->canal);
  c->canal = nullptr;
}

void LiberarCanal(void* canal) {
  SoltarCanal(static_cast<ObjetoDoCanal*>(canal));
  delete static_cast<ObjetoDoCanal*>(canal);
}

jlongArray InputChannel_nativeOpenInputChannelPair(JNIEnv* env, jclass, jstring nome_java) {
  ScopedUtfChars nome(env, nome_java);
  host_canal* sistema = nullptr;
  host_canal* janela = nullptr;
  const int32_t erro = host_canal_par(nome.c_str(), &sistema, &janela);
  if (erro != 0) {
    jniThrowExceptionFmt(env, "java/lang/RuntimeException",
                         "Could not open input channel pair : errno %d", erro);
    return nullptr;
  }
  const Ficha ficha = NovaFicha(env);
  jlongArray par = ficha == nullptr ? nullptr : env->NewLongArray(2);
  if (par == nullptr) {
    host_canal_destruir(sistema);
    host_canal_destruir(janela);
    return nullptr;
  }
  const jlong canais[] = {reinterpret_cast<jlong>(new ObjetoDoCanal{sistema, ficha}),
                          reinterpret_cast<jlong>(new ObjetoDoCanal{janela, ficha})};
  env->SetLongArrayRegion(par, 0, 2, canais);
  return par;
}

jlong InputChannel_nativeGetFinalizer(JNIEnv*, jclass) {
  return reinterpret_cast<jlong>(&LiberarCanal);
}

void InputChannel_nativeDispose(JNIEnv*, jobject, jlong ptr) { SoltarCanal(C(ptr)); }

jlong InputChannel_nativeDup(JNIEnv* env, jobject, jlong ptr) {
  ObjetoDoCanal* c = C(ptr);
  if (c == nullptr || c->canal == nullptr) {
    jniThrowRuntimeException(env, "InputChannel has no valid NativeInputChannel");
    return 0;
  }
  int32_t erro = 0;
  host_canal* copia = host_canal_duplicar(c->canal, &erro);
  if (copia == nullptr) {
    jniThrowExceptionFmt(env, "java/lang/RuntimeException",
                         "Could not duplicate input channel: errno %d", erro);
    return 0;
  }
  return reinterpret_cast<jlong>(new ObjetoDoCanal{copia, c->ficha});
}

jobject InputChannel_nativeGetToken(JNIEnv* env, jobject, jlong ptr) {
  const ObjetoDoCanal* c = C(ptr);
  return c == nullptr ? nullptr : env->NewLocalRef(c->ficha.get());
}

jfieldID gPonteiroDoCanal;

const JNINativeMethod kCanal[] = {
    {"nativeOpenInputChannelPair", "(Ljava/lang/String;)[J",
     reinterpret_cast<void*>(InputChannel_nativeOpenInputChannelPair)},
    {"nativeGetFinalizer", "()J", reinterpret_cast<void*>(InputChannel_nativeGetFinalizer)},
    {"nativeDispose", "(J)V", reinterpret_cast<void*>(InputChannel_nativeDispose)},
    {"nativeDup", "(J)J", reinterpret_cast<void*>(InputChannel_nativeDup)},
    {"nativeGetToken", "(J)Landroid/os/IBinder;",
     reinterpret_cast<void*>(InputChannel_nativeGetToken)},
};

}  // namespace

const host_canal* CanalNativo(JNIEnv* env, jobject canal_java) {
  const ObjetoDoCanal* c = C(env->GetLongField(canal_java, gPonteiroDoCanal));
  return c == nullptr ? nullptr : c->canal;
}

int RegistrarCanalDeEntrada(JNIEnv* env) {
  // Os nativos antes das procuras: procurar um campo inicia a classe, e o inicializador dela chama
  // nativeGetFinalizer.
  if (jniRegisterNativeMethods(env, "android/view/InputChannel", kCanal, NELEM(kCanal)) < 0) {
    return JNI_ERR;
  }
  jclass canal = env->FindClass("android/view/InputChannel");
  if (canal == nullptr) return JNI_ERR;
  gPonteiroDoCanal = env->GetFieldID(canal, "mPtr", "J");
  return gPonteiroDoCanal == nullptr ? JNI_ERR : 0;
}

}  // namespace apkruntime
