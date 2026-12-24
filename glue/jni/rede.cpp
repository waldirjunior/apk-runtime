// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Nativos de apkruntime.servicos.Rede (Degrau 6, ADR 0042), resolvidos pelo nome no carregador de
// classes do Runtime: a rede do processo, que a camada de hospedeiro acompanha e que a libc de
// fachada também consulta.

#include <host/rede.h>
#include <jni.h>
#include <nativehelper/ScopedUtfChars.h>
#include <stdio.h>
#include <string.h>

// Espera a rede ser outra que a da versão. Devolve o nome da interface e, depois de um espaço, os
// endereços nela, ou nulo sem rede; em valores, a versão, o número da rede, o transporte e se ela é
// tarifada.
extern "C" JNIEXPORT jstring JNICALL
Java_apkruntime_servicos_Rede_nativeEsperar(JNIEnv* env, jclass, jlong versao, jlongArray valores) {
  host_rede rede;
  host_rede_esperar(static_cast<uint64_t>(versao), &rede);
  const jlong lidos[] = {static_cast<jlong>(rede.versao), rede.numero, rede.transporte,
                         rede.tarifada ? 1 : 0};
  env->SetLongArrayRegion(valores, 0, 4, lidos);
  if (!rede.ha_rede) return nullptr;
  char textos[sizeof(rede.interface) + sizeof(rede.enderecos)];
  snprintf(textos, sizeof(textos), "%s %s", rede.interface, rede.enderecos);
  return env->NewStringUTF(textos);
}

extern "C" JNIEXPORT jboolean JNICALL Java_apkruntime_servicos_Rede_nativeSintetizar(
    JNIEnv* env, jclass, jstring interface, jint transporte, jboolean tarifada, jstring enderecos) {
  if (interface == nullptr) return host_rede_sintetizar(nullptr) ? JNI_TRUE : JNI_FALSE;
  ScopedUtfChars nome(env, interface);
  ScopedUtfChars nela(env, enderecos);
  host_rede rede = {};
  rede.transporte = transporte;
  rede.tarifada = tarifada == JNI_TRUE;
  strlcpy(rede.interface, nome.c_str(), sizeof(rede.interface));
  strlcpy(rede.enderecos, nela.c_str(), sizeof(rede.enderecos));
  return host_rede_sintetizar(&rede) ? JNI_TRUE : JNI_FALSE;
}

extern "C" JNIEXPORT void JNICALL Java_apkruntime_servicos_Rede_nativeNegarInternet(JNIEnv*,
                                                                                    jclass) {
  host_rede_negar_internet();
}
