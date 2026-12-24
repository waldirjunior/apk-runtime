// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Nativos de apkruntime.servicos.Idioma (Degrau 5), resolvidos pelo nome no carregador de classes
// do Runtime: os idiomas e o formato de hora do usuário, que a camada de hospedeiro acompanha.

#include <host/idioma.h>
#include <jni.h>
#include <nativehelper/ScopedUtfChars.h>

// Espera as preferências serem outras que as da versão. Devolve os idiomas, separados por vírgula,
// e põe em valores a versão e o formato de hora.
extern "C" JNIEXPORT jstring JNICALL Java_apkruntime_servicos_Idioma_nativeEsperar(
    JNIEnv* env, jclass, jlong versao, jlongArray valores) {
  host_idioma idioma;
  host_idioma_esperar(static_cast<uint64_t>(versao), &idioma);
  const jlong lidos[] = {static_cast<jlong>(idioma.versao), idioma.hora};
  env->SetLongArrayRegion(valores, 0, 2, lidos);
  return env->NewStringUTF(idioma.idiomas);
}

extern "C" JNIEXPORT jboolean JNICALL
Java_apkruntime_servicos_Idioma_nativeSintetizar(JNIEnv* env, jclass, jstring idiomas, jint hora) {
  ScopedUtfChars texto(env, idiomas);
  return host_idioma_sintetizar(texto.c_str(), hora) ? JNI_TRUE : JNI_FALSE;
}
