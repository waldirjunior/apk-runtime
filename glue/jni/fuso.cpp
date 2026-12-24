// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Nativos de apkruntime.servicos.Fuso (Degrau 5), resolvidos pelo nome no carregador de classes do
// Runtime: o fuso horário do processo, que a camada de hospedeiro acompanha e que a libc das
// bibliotecas do app também usa.

#include <host/fuso.h>
#include <jni.h>
#include <nativehelper/ScopedUtfChars.h>

// Espera o fuso ser outro que o da versão. Devolve o nome dele e põe em nova a versão.
extern "C" JNIEXPORT jstring JNICALL Java_apkruntime_servicos_Fuso_nativeEsperar(JNIEnv* env,
                                                                                 jclass,
                                                                                 jlong versao,
                                                                                 jlongArray nova) {
  host_fuso fuso;
  host_fuso_esperar(static_cast<uint64_t>(versao), &fuso);
  const jlong lida = static_cast<jlong>(fuso.versao);
  env->SetLongArrayRegion(nova, 0, 1, &lida);
  return env->NewStringUTF(fuso.nome);
}

extern "C" JNIEXPORT jboolean JNICALL Java_apkruntime_servicos_Fuso_nativeSintetizar(JNIEnv* env,
                                                                                     jclass,
                                                                                     jstring nome) {
  ScopedUtfChars texto(env, nome);
  return host_fuso_sintetizar(texto.c_str()) ? JNI_TRUE : JNI_FALSE;
}
