// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// libstats_jni do Runtime: o nativo de android.util.StatsLog, que no Android manda o átomo de
// estatística ao statsd pelo socket dele. O Runtime não coleta estatísticas e não tem statsd; o
// átomo é descartado, como no Android quando o statsd não está no ar (o libstatssocket conta a
// perda e o Java não recebe erro).

#include <jni.h>
#include <nativehelper/JNIHelp.h>

namespace {

void StatsLog_writeImpl(JNIEnv*, jclass, jbyteArray, jint, jint) {}

const JNINativeMethod kMetodos[] = {
    {"writeImpl", "([BII)V", reinterpret_cast<void*>(StatsLog_writeImpl)},
};

}  // namespace

extern "C" jint JNI_OnLoad(JavaVM* vm, void*) {
  JNIEnv* env = nullptr;
  if (vm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_6) != JNI_OK) return JNI_ERR;
  if (jniRegisterNativeMethods(env, "android/util/StatsLog", kMetodos, NELEM(kMetodos)) < 0) {
    return JNI_ERR;
  }
  return JNI_VERSION_1_6;
}
