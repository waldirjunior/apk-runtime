// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Nativos de android.os.incremental.IncrementalManager sem o sistema de arquivos incremental
// (incfs) do kernel Linux, que o macOS não tem (Degrau B, B.4): é o que o libincfs responde num
// kernel sem incfs. Nenhum arquivo é incremental, e não há assinatura v4 guardada no sistema de
// arquivos.

#include <nativehelper/JNIHelp.h>

#include "cola.h"

namespace apkruntime {
namespace {

jboolean IncrementalManager_nativeIsEnabled(JNIEnv*, jclass) { return JNI_FALSE; }

jboolean IncrementalManager_nativeIsV2Available(JNIEnv*, jclass) { return JNI_FALSE; }

jboolean IncrementalManager_nativeIsIncrementalPath(JNIEnv*, jclass, jstring) { return JNI_FALSE; }

jboolean IncrementalManager_nativeIsIncrementalFd(JNIEnv*, jclass, jint) { return JNI_FALSE; }

jbyteArray IncrementalManager_nativeUnsafeGetFileSignature(JNIEnv*, jclass, jstring) {
  return nullptr;
}

constexpr jint kEnodata = 61;
constexpr jint kEopnotsupp = 95;

jint VerityUtils_enableFsverityNative(JNIEnv*, jclass, jstring) { return -kEopnotsupp; }

jint VerityUtils_enableFsverityForFdNative(JNIEnv*, jclass, jint) { return -kEopnotsupp; }

jint VerityUtils_measureFsverityNative(JNIEnv*, jclass, jstring, jbyteArray) { return -kEnodata; }

jint VerityUtils_statxForFsverityNative(JNIEnv*, jclass, jstring) { return 0; }

const JNINativeMethod kMetodosDoVerity[] = {
    {"enableFsverityNative", "(Ljava/lang/String;)I",
     reinterpret_cast<void*>(VerityUtils_enableFsverityNative)},
    {"enableFsverityForFdNative", "(I)I",
     reinterpret_cast<void*>(VerityUtils_enableFsverityForFdNative)},
    {"measureFsverityNative", "(Ljava/lang/String;[B)I",
     reinterpret_cast<void*>(VerityUtils_measureFsverityNative)},
    {"statxForFsverityNative", "(Ljava/lang/String;)I",
     reinterpret_cast<void*>(VerityUtils_statxForFsverityNative)},
};

const JNINativeMethod kMetodos[] = {
    {"nativeIsEnabled", "()Z", reinterpret_cast<void*>(IncrementalManager_nativeIsEnabled)},
    {"nativeIsV2Available", "()Z", reinterpret_cast<void*>(IncrementalManager_nativeIsV2Available)},
    {"nativeIsIncrementalPath", "(Ljava/lang/String;)Z",
     reinterpret_cast<void*>(IncrementalManager_nativeIsIncrementalPath)},
    {"nativeIsIncrementalFd", "(I)Z",
     reinterpret_cast<void*>(IncrementalManager_nativeIsIncrementalFd)},
    {"nativeUnsafeGetFileSignature", "(Ljava/lang/String;)[B",
     reinterpret_cast<void*>(IncrementalManager_nativeUnsafeGetFileSignature)},
};

}  // namespace

int RegistrarSistemaDeArquivos(JNIEnv* env) {
  if (jniRegisterNativeMethods(env, "android/os/incremental/IncrementalManager", kMetodos,
                               NELEM(kMetodos)) < 0) {
    return JNI_ERR;
  }
  return jniRegisterNativeMethods(env, "com/android/internal/security/VerityUtils",
                                  kMetodosDoVerity, NELEM(kMetodosDoVerity));
}

}  // namespace apkruntime
