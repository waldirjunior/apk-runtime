// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Nativos de android.view.KeyCharacterMap do Runtime (Degrau B, B.6; ADR 0010): o mapa de
// caracteres de teclado, lido de um arquivo .kcm pela camada de hospedeiro (crates/host), no lugar
// do android_view_KeyCharacterMap.cpp, que usa o KeyCharacterMap do libinput. Só o que o caminho
// chama é registrado: o descarte, o tipo do teclado, o caractere, o rótulo e o número de uma tecla
// e as teclas que dão um texto (Degrau 1, D1.7). Os demais falham pelo nome; os de Parcel não
// existem, porque o serviço input entrega o mapa no mesmo processo. O serviço input carrega o mapa
// do teclado virtual por apkruntime.servicos.TecladoVirtual.carregarMapa, que cria o
// KeyCharacterMap como o android_view_KeyCharacterMap_create do Android.

#include <android_view_KeyEvent.h>
#include <attestation/HmacKeyManager.h>
#include <host/entrada.h>
#include <input/Input.h>
#include <nativehelper/JNIHelp.h>
#include <nativehelper/ScopedLocalRef.h>
#include <nativehelper/ScopedUtfChars.h>
#include <utils/Timers.h>

#include <vector>

#include "cola.h"

namespace apkruntime {
namespace {

host_mapa_de_teclas* M(jlong ptr) { return reinterpret_cast<host_mapa_de_teclas*>(ptr); }

// KeyCharacterMap.VIRTUAL_KEYBOARD.
constexpr int32_t kTecladoVirtual = -1;

jclass gClasse;
jmethodID gConstrutor;

void KeyCharacterMap_nativeDispose(JNIEnv*, jclass, jlong ptr) {
  host_mapa_de_teclas_destruir(M(ptr));
}

jint KeyCharacterMap_nativeGetKeyboardType(JNIEnv*, jclass, jlong ptr) {
  return host_mapa_de_teclas_tipo(M(ptr));
}

jchar KeyCharacterMap_nativeGetCharacter(JNIEnv*, jclass, jlong ptr, jint codigo, jint meta) {
  return host_mapa_de_teclas_caractere(M(ptr), codigo, meta);
}

jchar KeyCharacterMap_nativeGetDisplayLabel(JNIEnv*, jclass, jlong ptr, jint codigo) {
  return host_mapa_de_teclas_rotulo(M(ptr), codigo);
}

jchar KeyCharacterMap_nativeGetNumber(JNIEnv*, jclass, jlong ptr, jint codigo) {
  return host_mapa_de_teclas_numero(M(ptr), codigo);
}

// As teclas que digitam o texto, com as modificadoras apertadas e soltas em volta de cada uma, ou
// nulo se o teclado não tem tecla para um dos caracteres.
jobjectArray KeyCharacterMap_nativeGetEvents(JNIEnv* env, jclass, jlong ptr, jcharArray texto) {
  std::vector<jchar> caracteres(static_cast<size_t>(env->GetArrayLength(texto)));
  env->GetCharArrayRegion(texto, 0, static_cast<jsize>(caracteres.size()), caracteres.data());
  std::vector<host_tecla_do_texto> teclas;
  const bool tem_todas = host_mapa_de_teclas_do_texto(
      M(ptr), caracteres.data(), caracteres.size(),
      [](void* contexto, host_tecla_do_texto tecla) {
        static_cast<std::vector<host_tecla_do_texto>*>(contexto)->push_back(tecla);
      },
      &teclas);
  if (!tem_todas) return nullptr;
  ScopedLocalRef<jclass> classe(env, env->FindClass("android/view/KeyEvent"));
  jobjectArray eventos =
      env->NewObjectArray(static_cast<jsize>(teclas.size()), classe.get(), nullptr);
  if (eventos == nullptr) return nullptr;
  const nsecs_t agora = systemTime(SYSTEM_TIME_MONOTONIC);
  for (size_t i = 0; i < teclas.size(); i++) {
    android::KeyEvent tecla;
    tecla.initialize(android::InputEvent::nextId(), kTecladoVirtual, AINPUT_SOURCE_KEYBOARD,
                     android::ui::LogicalDisplayId::INVALID, android::INVALID_HMAC,
                     teclas[i].desce ? AKEY_EVENT_ACTION_DOWN : AKEY_EVENT_ACTION_UP, 0,
                     teclas[i].codigo, 0, teclas[i].modificadoras, 0, agora, agora);
    ScopedLocalRef<jobject> java = android::android_view_KeyEvent_obtainAsCopy(env, tecla);
    if (java.get() == nullptr) return nullptr;
    env->SetObjectArrayElement(eventos, static_cast<jsize>(i), java.get());
  }
  return eventos;
}

const JNINativeMethod kMetodos[] = {
    {"nativeDispose", "(J)V", reinterpret_cast<void*>(KeyCharacterMap_nativeDispose)},
    {"nativeGetKeyboardType", "(J)I",
     reinterpret_cast<void*>(KeyCharacterMap_nativeGetKeyboardType)},
    {"nativeGetCharacter", "(JII)C", reinterpret_cast<void*>(KeyCharacterMap_nativeGetCharacter)},
    {"nativeGetDisplayLabel", "(JI)C",
     reinterpret_cast<void*>(KeyCharacterMap_nativeGetDisplayLabel)},
    {"nativeGetNumber", "(JI)C", reinterpret_cast<void*>(KeyCharacterMap_nativeGetNumber)},
    {"nativeGetEvents", "(J[C)[Landroid/view/KeyEvent;",
     reinterpret_cast<void*>(KeyCharacterMap_nativeGetEvents)},
};

}  // namespace

int RegistrarMapaDeTeclas(JNIEnv* env) {
  if (jniRegisterNativeMethods(env, "android/view/KeyCharacterMap", kMetodos, NELEM(kMetodos)) <
      0) {
    return JNI_ERR;
  }
  ScopedLocalRef<jclass> classe(env, env->FindClass("android/view/KeyCharacterMap"));
  if (classe.get() == nullptr) return JNI_ERR;
  gClasse = static_cast<jclass>(env->NewGlobalRef(classe.get()));
  gConstrutor = env->GetMethodID(gClasse, "<init>", "(J)V");
  return gConstrutor == nullptr ? JNI_ERR : 0;
}

}  // namespace apkruntime

// O mapa lido de `conteudo`, num KeyCharacterMap; IllegalArgumentException com o arquivo e a
// linha se o leitor recusar o mapa.
extern "C" JNIEXPORT jobject JNICALL Java_apkruntime_servicos_TecladoVirtual_carregarMapa(
    JNIEnv* env, jclass, jstring nome_java, jbyteArray conteudo) {
  ScopedUtfChars nome(env, nome_java);
  const jsize tamanho = env->GetArrayLength(conteudo);
  jbyte* bytes = env->GetByteArrayElements(conteudo, nullptr);
  char* erro = nullptr;
  host_mapa_de_teclas* mapa = host_mapa_de_teclas_ler(
      nome.c_str(), reinterpret_cast<const uint8_t*>(bytes), static_cast<size_t>(tamanho), &erro);
  env->ReleaseByteArrayElements(conteudo, bytes, JNI_ABORT);
  if (mapa == nullptr) {
    jniThrowException(env, "java/lang/IllegalArgumentException", erro);
    host_mapa_de_teclas_liberar_erro(erro);
    return nullptr;
  }
  jobject objeto =
      env->NewObject(apkruntime::gClasse, apkruntime::gConstrutor, reinterpret_cast<jlong>(mapa));
  if (objeto == nullptr) host_mapa_de_teclas_destruir(mapa);
  return objeto;
}
