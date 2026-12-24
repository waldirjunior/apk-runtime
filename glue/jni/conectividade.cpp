// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// libframework-connectivity-tiramisu-jni do Runtime: a biblioteca de JNI do módulo de
// conectividade que o android.net.TrafficStats carrega ao ser iniciado. No Android, os nativos dela
// marcam sockets para a contagem de tráfego por uid, sobre os mapas de eBPF do kernel Linux. O
// Runtime não conta tráfego por uid: a biblioteca carrega e não registra nativo nenhum, e cada um
// falha pelo nome (UnsatisfiedLinkError) se o caminho o chamar.

#include <jni.h>

extern "C" jint JNI_OnLoad(JavaVM*, void*) { return JNI_VERSION_1_6; }
