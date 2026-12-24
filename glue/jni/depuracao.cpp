// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Nativos de com.android.internal.os.DebugStore sobre o registro de depuração da camada de
// hospedeiro (crates/host): os eventos do ciclo de vida que o framework guarda para o diagnóstico
// de travamento, com o uptimeMillis do processo como instante.

#include <host/depuracao.h>
#include <nativehelper/JNIHelp.h>
#include <nativehelper/ScopedLocalRef.h>
#include <nativehelper/ScopedUtfChars.h>
#include <utils/SystemClock.h>

#include <string>
#include <vector>

#include "cola.h"

namespace apkruntime {
namespace {

jmethodID gTamanho;
jmethodID gElemento;

// As strings de uma java.util.List<String>, e os ponteiros C para elas; vazio com exceção pendente
// se a lista não pôde ser lida.
struct Dados {
  std::vector<std::string> textos;
  std::vector<const char*> ponteiros;
};

bool LerDados(JNIEnv* env, jobject lista, Dados* dados) {
  if (lista == nullptr) return true;
  const jint quantos = env->CallIntMethod(lista, gTamanho);
  if (env->ExceptionCheck()) return false;
  dados->textos.reserve(quantos);
  for (jint i = 0; i < quantos; ++i) {
    ScopedLocalRef<jobject> item(env, env->CallObjectMethod(lista, gElemento, i));
    if (env->ExceptionCheck()) return false;
    if (item.get() == nullptr) {
      dados->textos.emplace_back("null");
      continue;
    }
    ScopedUtfChars utf8(env, static_cast<jstring>(item.get()));
    if (utf8.c_str() == nullptr) return false;
    dados->textos.emplace_back(utf8.c_str());
  }
  for (const std::string& texto : dados->textos) dados->ponteiros.push_back(texto.c_str());
  return true;
}

jlong DebugStore_beginEventNative(JNIEnv* env, jclass, jstring nome, jobject lista) {
  ScopedUtfChars utf8(env, nome);
  Dados dados;
  if (utf8.c_str() == nullptr || !LerDados(env, lista, &dados)) return 0;
  return static_cast<jlong>(host_depuracao_iniciar(
      utf8.c_str(), dados.ponteiros.data(), dados.ponteiros.size(), android::uptimeMillis()));
}

void DebugStore_endEventNative(JNIEnv* env, jclass, jlong id, jobject lista) {
  Dados dados;
  if (!LerDados(env, lista, &dados)) return;
  host_depuracao_encerrar(static_cast<uint64_t>(id), dados.ponteiros.data(), dados.ponteiros.size(),
                          android::uptimeMillis());
}

void DebugStore_recordEventNative(JNIEnv* env, jclass, jstring nome, jobject lista) {
  ScopedUtfChars utf8(env, nome);
  Dados dados;
  if (utf8.c_str() == nullptr || !LerDados(env, lista, &dados)) return;
  host_depuracao_registrar(utf8.c_str(), dados.ponteiros.data(), dados.ponteiros.size(),
                           android::uptimeMillis());
}

const JNINativeMethod kMetodos[] = {
    {"beginEventNative", "(Ljava/lang/String;Ljava/util/List;)J",
     reinterpret_cast<void*>(DebugStore_beginEventNative)},
    {"endEventNative", "(JLjava/util/List;)V", reinterpret_cast<void*>(DebugStore_endEventNative)},
    {"recordEventNative", "(Ljava/lang/String;Ljava/util/List;)V",
     reinterpret_cast<void*>(DebugStore_recordEventNative)},
};

}  // namespace

int RegistrarDepuracao(JNIEnv* env) {
  ScopedLocalRef<jclass> lista(env, env->FindClass("java/util/List"));
  gTamanho = env->GetMethodID(lista.get(), "size", "()I");
  gElemento = env->GetMethodID(lista.get(), "get", "(I)Ljava/lang/Object;");
  return jniRegisterNativeMethods(env, "com/android/internal/os/DebugStore", kMetodos,
                                  NELEM(kMetodos));
}

}  // namespace apkruntime
