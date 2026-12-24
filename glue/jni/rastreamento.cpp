// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Nativos de android.os.Trace, das categorias de android.os.PerfettoTrace e do produtor e das
// fontes de dados de android.tracing.perfetto com o rastreamento desligado (ADR 0010): o
// comportamento de um aparelho sem rastreador ligado. Nenhuma marca nem categoria está ativa, e o
// Java só registra evento quando está; os nativos de evento não têm a quem entregar e não fazem
// nada. A categoria e a fonte de dados existem como objetos nativos, com o nome e o registro; sem
// rastreador, nenhuma sessão começa, e a fonte nunca recebe instância.

#include <nativehelper/JNIHelp.h>
#include <nativehelper/ScopedUtfChars.h>

#include <string>

#include "cola.h"

namespace apkruntime {
namespace {

jboolean Trace_nativeIsTagEnabled(jlong) { return JNI_FALSE; }

void Trace_definir(JNIEnv*, jclass, jboolean) {}

void Trace_marca(JNIEnv*, jclass, jlong, jstring) {}

void Trace_fim(JNIEnv*, jclass, jlong) {}

void Trace_contador(JNIEnv*, jclass, jlong, jstring, jlong) {}

void Trace_assincrono(JNIEnv*, jclass, jlong, jstring, jint) {}

void Trace_assincronoNaTrilha(JNIEnv*, jclass, jlong, jstring, jstring, jint) {}

void Trace_instanteNaTrilha(JNIEnv*, jclass, jlong, jstring, jstring) {}

struct Categoria {
  std::string nome;
  bool registrada = false;
};

Categoria* C(jlong ptr) { return reinterpret_cast<Categoria*>(ptr); }

void DestruirCategoria(void* categoria) { delete static_cast<Categoria*>(categoria); }

jlong Categoria_native_init(JNIEnv* env, jclass, jstring nome, jstring, jstring) {
  ScopedUtfChars utf8(env, nome);
  if (utf8.c_str() == nullptr) return 0;
  return reinterpret_cast<jlong>(new Categoria{utf8.c_str()});
}

jlong Categoria_native_delete() { return reinterpret_cast<jlong>(&DestruirCategoria); }

void Categoria_native_register(jlong ptr) { C(ptr)->registrada = true; }

void Categoria_native_unregister(jlong ptr) { C(ptr)->registrada = false; }

jboolean Categoria_native_is_enabled(jlong) { return JNI_FALSE; }

// Sem rastreador, nenhum evento é montado: os dados extras de evento da categoria são a própria
// categoria, que o Java só passa de volta ao nativo quando a categoria está ativa.
jlong Categoria_native_get_extra_ptr(jlong ptr) { return ptr; }

const JNINativeMethod kMetodosDaCategoria[] = {
    {"native_init", "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;)J",
     reinterpret_cast<void*>(Categoria_native_init)},
    // @CriticalNative
    {"native_delete", "()J", reinterpret_cast<void*>(Categoria_native_delete)},
    // @CriticalNative
    {"native_register", "(J)V", reinterpret_cast<void*>(Categoria_native_register)},
    // @CriticalNative
    {"native_unregister", "(J)V", reinterpret_cast<void*>(Categoria_native_unregister)},
    // @CriticalNative
    {"native_is_enabled", "(J)Z", reinterpret_cast<void*>(Categoria_native_is_enabled)},
    // @CriticalNative
    {"native_get_extra_ptr", "(J)J", reinterpret_cast<void*>(Categoria_native_get_extra_ptr)},
};

// O objeto de dados extras de um evento (PerfettoTrackEventExtra). O Java cria um por thread só
// quando monta evento de categoria ativa; a classe pede a função de liberação ao ser iniciada.
struct DadosDeEvento {};

void DestruirDadosDeEvento(void* dados) { delete static_cast<DadosDeEvento*>(dados); }

jlong DadosDeEvento_native_init() { return reinterpret_cast<jlong>(new DadosDeEvento()); }

jlong DadosDeEvento_native_delete() { return reinterpret_cast<jlong>(&DestruirDadosDeEvento); }

const JNINativeMethod kMetodosDosDadosDeEvento[] = {
    // @CriticalNative
    {"native_init", "()J", reinterpret_cast<void*>(DadosDeEvento_native_init)},
    // @CriticalNative
    {"native_delete", "()J", reinterpret_cast<void*>(DadosDeEvento_native_delete)},
};

// O produtor do Perfetto no processo: no Android, conecta-se ao serviço de rastreamento quando ele
// estiver no ar; o Runtime não tem esse serviço.
void Produtor_init(JNIEnv*, jclass, jint, jint) {}

struct FonteDeDados {
  std::string nome;
  bool registrada = false;
};

void DestruirFonteDeDados(void* fonte) { delete static_cast<FonteDeDados*>(fonte); }

jlong FonteDeDados_nativeCreate(JNIEnv* env, jclass, jobject, jstring nome) {
  ScopedUtfChars utf8(env, nome);
  if (utf8.c_str() == nullptr) return 0;
  return reinterpret_cast<jlong>(new FonteDeDados{utf8.c_str()});
}

jlong FonteDeDados_nativeGetFinalizer(JNIEnv*, jclass) {
  return reinterpret_cast<jlong>(&DestruirFonteDeDados);
}

void FonteDeDados_nativeRegisterDataSource(JNIEnv*, jclass, jlong ptr, jint, jboolean, jboolean) {
  reinterpret_cast<FonteDeDados*>(ptr)->registrada = true;
}

const JNINativeMethod kMetodosDoProdutor[] = {
    {"nativePerfettoProducerInit", "(II)V", reinterpret_cast<void*>(Produtor_init)},
};

const JNINativeMethod kMetodosDaFonteDeDados[] = {
    {"nativeCreate", "(Landroid/tracing/perfetto/DataSource;Ljava/lang/String;)J",
     reinterpret_cast<void*>(FonteDeDados_nativeCreate)},
    {"nativeGetFinalizer", "()J", reinterpret_cast<void*>(FonteDeDados_nativeGetFinalizer)},
    {"nativeRegisterDataSource", "(JIZZ)V",
     reinterpret_cast<void*>(FonteDeDados_nativeRegisterDataSource)},
};

const JNINativeMethod kMetodos[] = {
    // @CriticalNative
    {"nativeIsTagEnabled", "(J)Z", reinterpret_cast<void*>(Trace_nativeIsTagEnabled)},
    {"nativeSetAppTracingAllowed", "(Z)V", reinterpret_cast<void*>(Trace_definir)},
    {"nativeSetTracingEnabled", "(Z)V", reinterpret_cast<void*>(Trace_definir)},
    {"nativeTraceBegin", "(JLjava/lang/String;)V", reinterpret_cast<void*>(Trace_marca)},
    {"nativeTraceEnd", "(J)V", reinterpret_cast<void*>(Trace_fim)},
    {"nativeTraceCounter", "(JLjava/lang/String;J)V", reinterpret_cast<void*>(Trace_contador)},
    {"nativeAsyncTraceBegin", "(JLjava/lang/String;I)V", reinterpret_cast<void*>(Trace_assincrono)},
    {"nativeAsyncTraceEnd", "(JLjava/lang/String;I)V", reinterpret_cast<void*>(Trace_assincrono)},
    {"nativeAsyncTraceForTrackBegin", "(JLjava/lang/String;Ljava/lang/String;I)V",
     reinterpret_cast<void*>(Trace_assincronoNaTrilha)},
    {"nativeAsyncTraceForTrackEnd", "(JLjava/lang/String;I)V",
     reinterpret_cast<void*>(Trace_assincrono)},
    {"nativeInstant", "(JLjava/lang/String;)V", reinterpret_cast<void*>(Trace_marca)},
    {"nativeInstantForTrack", "(JLjava/lang/String;Ljava/lang/String;)V",
     reinterpret_cast<void*>(Trace_instanteNaTrilha)},
};

}  // namespace

int RegistrarRastreamento(JNIEnv* env) {
  if (jniRegisterNativeMethods(env, "android/os/Trace", kMetodos, NELEM(kMetodos)) < 0) {
    return JNI_ERR;
  }
  if (jniRegisterNativeMethods(env, "android/os/PerfettoTrace$Category", kMetodosDaCategoria,
                               NELEM(kMetodosDaCategoria)) < 0) {
    return JNI_ERR;
  }
  if (jniRegisterNativeMethods(env, "android/tracing/perfetto/Producer", kMetodosDoProdutor,
                               NELEM(kMetodosDoProdutor)) < 0 ||
      jniRegisterNativeMethods(env, "android/tracing/perfetto/DataSource", kMetodosDaFonteDeDados,
                               NELEM(kMetodosDaFonteDeDados)) < 0) {
    return JNI_ERR;
  }
  return jniRegisterNativeMethods(env, "android/os/PerfettoTrackEventExtra",
                                  kMetodosDosDadosDeEvento, NELEM(kMetodosDosDadosDeEvento));
}

}  // namespace apkruntime
