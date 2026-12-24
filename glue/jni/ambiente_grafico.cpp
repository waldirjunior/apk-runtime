// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Nativos de android.os.GraphicsEnvironment (Degrau B, B.5). No Android, eles configuram o
// carregador de drivers de GPU do libgraphicsenv: as pastas de camadas de depuração, o driver
// atualizável, o ANGLE e as estatísticas que o GpuService coleta. O Runtime desenha com o Skia na
// CPU (o pipeline SkiaCpu do libhwui) e não carrega driver de EGL nem de Vulkan, nem camada: é o
// comportamento de um aparelho sem driver de GPU atualizável, sem ANGLE e sem coleta de
// estatísticas da GPU. Os caminhos e os dados que o Java entrega não têm carregador que os leia.

#include <android-base/properties.h>
#include <nativehelper/JNIHelp.h>

#include "cola.h"

namespace apkruntime {
namespace {

// No Android, o processo é depurável se o zygote o marcou assim (app depurável, PR_SET_DUMPABLE)
// ou se a plataforma é depurável (ro.debuggable); o Runtime só tem a segunda.
jboolean isDebuggable(JNIEnv*, jclass) {
  return android::base::GetBoolProperty("ro.debuggable", false) ? JNI_TRUE : JNI_FALSE;
}

void setLayerPaths(JNIEnv*, jclass, jobject, jstring) {}

void setGpuStats(JNIEnv*, jclass, jstring, jstring, jlong, jlong, jstring, jint) {}

void nativeSetAngleInfo(JNIEnv*, jclass, jstring, jboolean, jstring, jobjectArray) {}

// O aviso de que uma Activity está sendo lançada, que libera o envio das estatísticas da GPU ao
// GpuService; o Runtime não coleta essas estatísticas.
void hintActivityLaunch(JNIEnv*, jclass) {}

const JNINativeMethod kMetodos[] = {
    {"isDebuggable", "()Z", reinterpret_cast<void*>(isDebuggable)},
    {"setLayerPaths", "(Ljava/lang/ClassLoader;Ljava/lang/String;)V",
     reinterpret_cast<void*>(setLayerPaths)},
    {"setGpuStats", "(Ljava/lang/String;Ljava/lang/String;JJLjava/lang/String;I)V",
     reinterpret_cast<void*>(setGpuStats)},
    {"nativeSetAngleInfo", "(Ljava/lang/String;ZLjava/lang/String;[Ljava/lang/String;)V",
     reinterpret_cast<void*>(nativeSetAngleInfo)},
    {"hintActivityLaunch", "()V", reinterpret_cast<void*>(hintActivityLaunch)},
};

}  // namespace

int RegistrarAmbienteGrafico(JNIEnv* env) {
  return jniRegisterNativeMethods(env, "android/os/GraphicsEnvironment", kMetodos, NELEM(kMetodos));
}

}  // namespace apkruntime
