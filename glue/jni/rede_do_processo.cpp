// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// libframework-connectivity-jni do Runtime: os nativos de android.net.NetworkUtils, do módulo de
// conectividade, com que o ConnectivityManager e o Network ligam o processo ou um socket a uma
// rede. No Android, quem guarda a ligação é o netd. O Runtime tem uma rede por vez (ADR 0042):
// ligar à de agora dá certo e não muda por onde os dados passam, e ligar a qualquer outra falha,
// como com uma rede que já caiu. Os demais nativos da classe não são registrados e falham pelo nome
// (UnsatisfiedLinkError).

#include <host/rede.h>
#include <jni.h>
#include <nativehelper/JNIHelp.h>

#include <atomic>

namespace {

// NETWORK_UNSPECIFIED de <android/multinetwork.h>.
constexpr jlong kNenhumaRede = 0;
// O ENONET do Linux, que o Java mostra como "a máquina não está na rede".
constexpr jint kForaDaRede = 64;

std::atomic<jlong> gRedeDoProcesso = kNenhumaRede;

// Se é a rede de agora, pela identificação de Network.getNetworkHandle: o número dela nos 32 bits
// altos.
bool EhADeAgora(jlong rede) {
  host_rede agora;
  host_rede_esperar(0, &agora);
  return agora.ha_rede && static_cast<uint64_t>(rede) >> 32 == agora.numero;
}

jlong NetworkUtils_getBoundNetworkHandleForProcess(JNIEnv*, jclass) { return gRedeDoProcesso; }

jboolean NetworkUtils_bindProcessToNetworkHandle(JNIEnv*, jclass, jlong rede) {
  if (rede != kNenhumaRede && !EhADeAgora(rede)) return JNI_FALSE;
  gRedeDoProcesso = rede;
  return JNI_TRUE;
}

jint NetworkUtils_bindSocketToNetworkHandle(JNIEnv*, jclass, jobject, jlong rede) {
  return rede == kNenhumaRede || EhADeAgora(rede) ? 0 : -kForaDaRede;
}

const JNINativeMethod kMetodos[] = {
    {"getBoundNetworkHandleForProcess", "()J",
     reinterpret_cast<void*>(NetworkUtils_getBoundNetworkHandleForProcess)},
    {"bindProcessToNetworkHandle", "(J)Z",
     reinterpret_cast<void*>(NetworkUtils_bindProcessToNetworkHandle)},
    {"bindSocketToNetworkHandle", "(Ljava/io/FileDescriptor;J)I",
     reinterpret_cast<void*>(NetworkUtils_bindSocketToNetworkHandle)},
};

}  // namespace

extern "C" jint JNI_OnLoad(JavaVM* vm, void*) {
  JNIEnv* env = nullptr;
  if (vm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_6) != JNI_OK) return JNI_ERR;
  if (jniRegisterNativeMethods(env, "android/net/NetworkUtils", kMetodos, NELEM(kMetodos)) < 0) {
    return JNI_ERR;
  }
  return JNI_VERSION_1_6;
}
