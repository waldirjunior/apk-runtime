// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Os nativos da chave mestra do cofre de chaves (apkruntime.servicos.ChaveMestra, ADR 0030).

#define __STDC_WANT_LIB_EXT1__ 1
#include <host/cofre.h>
#include <jni.h>
#include <nativehelper/JNIHelp.h>
#include <string.h>

extern "C" JNIEXPORT jbyteArray JNICALL
Java_apkruntime_servicos_ChaveMestra_tirarDoHospedeiro(JNIEnv* env, jclass) {
  uint8_t chave[HOST_COFRE_TAMANHO_DA_CHAVE];
  char erro[512];
  if (host_cofre_tirar_chave(chave, erro, sizeof(erro)) != 0) {
    jniThrowException(env, "java/lang/IllegalStateException", erro);
    return nullptr;
  }
  jbyteArray copia = env->NewByteArray(sizeof(chave));
  if (copia != nullptr) {
    env->SetByteArrayRegion(copia, 0, sizeof(chave), reinterpret_cast<const jbyte*>(chave));
  }
  memset_s(chave, sizeof(chave), 0, sizeof(chave));
  return copia;
}
