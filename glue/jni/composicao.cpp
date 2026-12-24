// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Nativos de android.view.SurfaceControl do Runtime (Degrau B, B.6, ADR 0013; Degrau 1, ADR 0015):
// as camadas e as transações, sobre a composição da camada de hospedeiro (crates/host), no lugar do
// android_view_SurfaceControl.cpp, que fala com o SurfaceFlinger pelo libgui. O objeto nativo de um
// SurfaceControl é uma referência à camada; copiar dá outra referência à mesma camada, e o
// finalizador do framework libera a referência. Só o que o caminho chama é registrado: criar,
// copiar e identificar a camada da janela, a dica de transformação, as flags, as transações e, para
// a lupa de texto (android.widget.Magnifier), a sessão de superfícies e soltar a camada presa à da
// janela. Os demais nativos não são registrados e falham pelo nome. As propriedades de sobreposição
// (android.hardware.OverlayProperties), que dizem o que o compositor mostra sem converter, são as
// padrão do AOSP (OverlayProperties.getDefault, o android_hardware_OverlayProperties.cpp): RGBA
// 8888 em sRGB.

#include <host/composicao.h>
#include <log/log.h>
#include <nativehelper/JNIHelp.h>
#include <nativehelper/ScopedUtfChars.h>
#include <system/graphics-base-v1.0.h>

#include "cola.h"

namespace apkruntime {
namespace {

host_transacao* T(jlong ptr) { return reinterpret_cast<host_transacao*>(ptr); }

host_camada* C(jlong ptr) { return reinterpret_cast<host_camada*>(ptr); }

void DestruirTransacao(void* transacao) {
  host_transacao_destruir(static_cast<host_transacao*>(transacao));
}

void LiberarCamada(void* camada) { host_camada_liberar(static_cast<host_camada*>(camada)); }

void LancarRecusa(JNIEnv* env, char* recusa) {
  jniThrowException(env, "java/lang/IllegalArgumentException", recusa);
  host_composicao_liberar_mensagem(recusa);
}

jlong nativeCreate(JNIEnv* env, jclass, jobject, jstring nome, jint largura, jint altura, jint,
                   jint flags, jlong pai, jobject) {
  ScopedUtfChars texto(env, nome);
  if (texto.c_str() == nullptr) return 0;
  char* recusa = nullptr;
  host_camada* camada = host_camada_criar(texto.c_str(), static_cast<uint32_t>(largura),
                                          static_cast<uint32_t>(altura),
                                          static_cast<uint32_t>(flags), pai != 0, &recusa);
  if (camada == nullptr) LancarRecusa(env, recusa);
  return reinterpret_cast<jlong>(camada);
}

jlong nativeCopyFromSurfaceControl(JNIEnv*, jclass, jlong camada) {
  return camada != 0 ? reinterpret_cast<jlong>(host_camada_copiar(C(camada))) : 0;
}

jlong nativeGetHandle(JNIEnv*, jclass, jlong camada) {
  return static_cast<jlong>(host_camada_identificador(C(camada)));
}

jlong nativeGetNativeSurfaceControlFinalizer(JNIEnv*, jclass) {
  return reinterpret_cast<jlong>(&LiberarCamada);
}

// A dica de transformação do buffer, que o ViewRootImpl grava a cada relayout no SurfaceControl da
// janela. Sem superfície, o objeto nativo é nulo, e o Android não faz nada, como aqui.
void nativeSetTransformHint(JNIEnv*, jclass, jlong camada, jint dica) {
  if (camada != 0) host_camada_definir_dica_de_transformacao(C(camada), dica);
}

jlong nativeCreateTransaction(JNIEnv*, jclass) {
  return reinterpret_cast<jlong>(host_transacao_criar());
}

jlong nativeGetNativeTransactionFinalizer(JNIEnv*, jclass) {
  return reinterpret_cast<jlong>(&DestruirTransacao);
}

void nativeApplyTransaction(JNIEnv* env, jclass, jlong transacao, jboolean, jboolean) {
  char* recusa = host_transacao_aplicar(T(transacao));
  if (recusa != nullptr) {
    jniThrowException(env, "java/lang/IllegalStateException", recusa);
    host_composicao_liberar_mensagem(recusa);
  }
}

void nativeMergeTransaction(JNIEnv*, jclass, jlong transacao, jlong outra) {
  host_transacao_juntar(T(transacao), T(outra));
}

struct {
  jclass estatisticas;
  jmethodID novasEstatisticas;
  jmethodID aceitar;
} gConclusao;

// O ouvinte de conclusão de uma transação (o Consumer<TransactionStats> do framework), chamado na
// thread que aplica a transação com o instante da aplicação e sem cerca de apresentação: o Runtime
// não tem cerca de apresentação, e a SyncFence vazia é o que o Android dá num aparelho sem ela.
void ChamarOuvinte(void* contexto, int64_t instante_ns) {
  JNIEnv* env = AmbienteDaThread();
  jobject estatisticas = env->NewObject(gConclusao.estatisticas, gConclusao.novasEstatisticas,
                                        static_cast<jlong>(instante_ns), jlong{0});
  if (estatisticas != nullptr) {
    env->CallVoidMethod(static_cast<jobject>(contexto), gConclusao.aceitar, estatisticas);
    env->DeleteLocalRef(estatisticas);
  }
  if (env->ExceptionCheck()) {
    ALOGE("ouvinte de conclusão de transação lançou exceção");
    env->ExceptionDescribe();
    env->ExceptionClear();
  }
}

void LiberarOuvinte(void* contexto) {
  AmbienteDaThread()->DeleteGlobalRef(static_cast<jobject>(contexto));
}

void nativeAddTransactionCompletedListener(JNIEnv* env, jclass, jlong transacao, jobject ouvinte) {
  host_transacao_ao_concluir(T(transacao), ChamarOuvinte, LiberarOuvinte,
                             env->NewGlobalRef(ouvinte));
}

void nativeClearTransaction(JNIEnv*, jclass, jlong transacao) {
  host_transacao_limpar(T(transacao));
}

// No Android, tira da transação o que quem a mandou não tem permissão de pedir (as operações de
// sistema, como as de sobreposição confiável). As operações que o Runtime atende são todas das que
// um app pode pedir: não há o que tirar.
void nativeSanitize(JNIEnv*, jclass, jlong, jint, jint) {}

// O finalizador das SyncFence do framework. O Runtime não cria cerca: toda SyncFence que ele dá é
// vazia, sem objeto nativo, e o registro do framework não chama o finalizador para ela.
void LiberarCerca(void*) {
  LOG_ALWAYS_FATAL("cerca nativa liberada, mas o Runtime não cria cerca");
}

jlong SyncFence_nGetDestructor(JNIEnv*, jclass) { return reinterpret_cast<jlong>(&LiberarCerca); }

const JNINativeMethod kMetodosDaCerca[] = {
    {"nGetDestructor", "()J", reinterpret_cast<void*>(SyncFence_nGetDestructor)},
};

void nativeSetExtendedRangeBrightness(JNIEnv*, jclass, jlong transacao, jlong camada, jfloat atual,
                                      jfloat desejado) {
  host_transacao_definir_brilho_estendido(T(transacao), C(camada), atual, desejado);
}

void nativeSetFlags(JNIEnv*, jclass, jlong transacao, jlong camada, jint flags, jint mascara) {
  host_transacao_definir_flags(T(transacao), C(camada), static_cast<uint32_t>(flags),
                               static_cast<uint32_t>(mascara));
}

void nativeReparent(JNIEnv*, jclass, jlong transacao, jlong camada, jlong pai) {
  host_transacao_definir_pai(T(transacao), C(camada), pai != 0);
}

// O ViewRootImpl recorta a camada de limites da janela ao criá-la, para o SurfaceView. O pedido
// entra na transação e só é recusado se ela for aplicada: sem este nativo, o erro de ligação
// derrubaria o app que tem um SurfaceView.
void nativeSetWindowCrop(JNIEnv*, jclass, jlong transacao, jlong camada, jint, jint, jint, jint) {
  host_transacao_recortar(T(transacao), C(camada));
}

// A sessão com o SurfaceFlinger, que no Android dá as camadas a um processo. A composição do
// Runtime é do próprio processo: a sessão é só um objeto que o framework cria e destrói.
struct SessaoDeSuperficies {};

jlong SurfaceSession_nativeCreate(JNIEnv*, jclass) {
  return reinterpret_cast<jlong>(new SessaoDeSuperficies);
}

void SurfaceSession_nativeDestroy(JNIEnv*, jclass, jlong sessao) {
  delete reinterpret_cast<SessaoDeSuperficies*>(sessao);
}

const JNINativeMethod kMetodosDaSessao[] = {
    {"nativeCreate", "()J", reinterpret_cast<void*>(SurfaceSession_nativeCreate)},
    {"nativeDestroy", "(J)V", reinterpret_cast<void*>(SurfaceSession_nativeDestroy)},
};

struct PropriedadesDeSobreposicao {
  int32_t formato;
  int32_t padrao;
  int32_t transferencia;
  int32_t faixa;
  bool espacos_misturados;
};

PropriedadesDeSobreposicao* S(jlong ptr) {
  return reinterpret_cast<PropriedadesDeSobreposicao*>(ptr);
}

void DestruirPropriedades(void* propriedades) {
  delete static_cast<PropriedadesDeSobreposicao*>(propriedades);
}

jlong OverlayProperties_nGetDestructor(JNIEnv*, jclass) {
  return reinterpret_cast<jlong>(&DestruirPropriedades);
}

jlong OverlayProperties_nCreateDefault(JNIEnv*, jclass) {
  return reinterpret_cast<jlong>(
      new PropriedadesDeSobreposicao{HAL_PIXEL_FORMAT_RGBA_8888, HAL_DATASPACE_STANDARD_BT709,
                                     HAL_DATASPACE_TRANSFER_SRGB, HAL_DATASPACE_RANGE_FULL, true});
}

jboolean OverlayProperties_nIsCombinationSupported(JNIEnv*, jclass, jlong ptr, jint espaco,
                                                   jint formato) {
  const PropriedadesDeSobreposicao* p = S(ptr);
  const bool aceita = formato == p->formato &&
                      (espaco & HAL_DATASPACE_STANDARD_MASK) == p->padrao &&
                      (espaco & HAL_DATASPACE_TRANSFER_MASK) == p->transferencia &&
                      (espaco & HAL_DATASPACE_RANGE_MASK) == p->faixa;
  return aceita ? JNI_TRUE : JNI_FALSE;
}

jboolean OverlayProperties_nSupportMixedColorSpaces(JNIEnv*, jclass, jlong ptr) {
  return S(ptr)->espacos_misturados ? JNI_TRUE : JNI_FALSE;
}

const JNINativeMethod kMetodosDeSobreposicao[] = {
    {"nGetDestructor", "()J", reinterpret_cast<void*>(OverlayProperties_nGetDestructor)},
    {"nCreateDefault", "()J", reinterpret_cast<void*>(OverlayProperties_nCreateDefault)},
    {"nIsCombinationSupported", "(JII)Z",
     reinterpret_cast<void*>(OverlayProperties_nIsCombinationSupported)},
    {"nSupportMixedColorSpaces", "(J)Z",
     reinterpret_cast<void*>(OverlayProperties_nSupportMixedColorSpaces)},
};

const JNINativeMethod kMetodos[] = {
    {"nativeCreate", "(Landroid/view/SurfaceSession;Ljava/lang/String;IIIIJLandroid/os/Parcel;)J",
     reinterpret_cast<void*>(nativeCreate)},
    {"nativeCopyFromSurfaceControl", "(J)J", reinterpret_cast<void*>(nativeCopyFromSurfaceControl)},
    {"nativeGetHandle", "(J)J", reinterpret_cast<void*>(nativeGetHandle)},
    {"nativeGetNativeSurfaceControlFinalizer", "()J",
     reinterpret_cast<void*>(nativeGetNativeSurfaceControlFinalizer)},
    {"nativeCreateTransaction", "()J", reinterpret_cast<void*>(nativeCreateTransaction)},
    {"nativeGetNativeTransactionFinalizer", "()J",
     reinterpret_cast<void*>(nativeGetNativeTransactionFinalizer)},
    {"nativeApplyTransaction", "(JZZ)V", reinterpret_cast<void*>(nativeApplyTransaction)},
    {"nativeMergeTransaction", "(JJ)V", reinterpret_cast<void*>(nativeMergeTransaction)},
    {"nativeSetTransformHint", "(JI)V", reinterpret_cast<void*>(nativeSetTransformHint)},
    {"nativeSetFlags", "(JJII)V", reinterpret_cast<void*>(nativeSetFlags)},
    {"nativeReparent", "(JJJ)V", reinterpret_cast<void*>(nativeReparent)},
    {"nativeSetWindowCrop", "(JJIIII)V", reinterpret_cast<void*>(nativeSetWindowCrop)},
    {"nativeAddTransactionCompletedListener", "(JLjava/util/function/Consumer;)V",
     reinterpret_cast<void*>(nativeAddTransactionCompletedListener)},
    {"nativeClearTransaction", "(J)V", reinterpret_cast<void*>(nativeClearTransaction)},
    {"nativeSanitize", "(JII)V", reinterpret_cast<void*>(nativeSanitize)},
    {"nativeSetExtendedRangeBrightness", "(JJFF)V",
     reinterpret_cast<void*>(nativeSetExtendedRangeBrightness)},
};

}  // namespace

int RegistrarComposicao(JNIEnv* env) {
  jclass estatisticas = env->FindClass("android/view/SurfaceControl$TransactionStats");
  jclass consumidor = env->FindClass("java/util/function/Consumer");
  if (estatisticas == nullptr || consumidor == nullptr) return JNI_ERR;
  gConclusao.estatisticas = static_cast<jclass>(env->NewGlobalRef(estatisticas));
  gConclusao.novasEstatisticas = env->GetMethodID(estatisticas, "<init>", "(JJ)V");
  gConclusao.aceitar = env->GetMethodID(consumidor, "accept", "(Ljava/lang/Object;)V");
  if (gConclusao.novasEstatisticas == nullptr || gConclusao.aceitar == nullptr) return JNI_ERR;
  if (jniRegisterNativeMethods(env, "android/hardware/OverlayProperties", kMetodosDeSobreposicao,
                               NELEM(kMetodosDeSobreposicao)) < 0 ||
      jniRegisterNativeMethods(env, "android/hardware/SyncFence", kMetodosDaCerca,
                               NELEM(kMetodosDaCerca)) < 0 ||
      jniRegisterNativeMethods(env, "android/view/SurfaceSession", kMetodosDaSessao,
                               NELEM(kMetodosDaSessao)) < 0) {
    return JNI_ERR;
  }
  return jniRegisterNativeMethods(env, "android/view/SurfaceControl", kMetodos, NELEM(kMetodos));
}

}  // namespace apkruntime
