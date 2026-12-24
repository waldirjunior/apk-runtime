// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Nativos de android.view.DisplayEventReceiver do Runtime (Degrau B, B.6): o vsync do display, que
// o Choreographer pede a cada quadro, sobre o relógio de quadros da camada de hospedeiro
// (crates/host), no lugar do android_view_DisplayEventReceiver.cpp, que recebe os eventos do
// SurfaceFlinger pelo libgui. O descritor do relógio é observado na fila de mensagens da thread do
// receptor, como o DisplayEventDispatcher do Android observa o canal de eventos no Looper, e o
// quadro chega ao Java por dispatchVsync, com os dados do vsync preenchidos como lá; os do último
// vsync saem do mesmo relógio. O id do vsync é o número do período desde a origem do relógio. O
// display do Runtime não tem conexão, troca de modo nem limite de taxa: só o vsync é entregue.

#include <host/hospedeiro.h>
#include <host/quadros.h>
#include <log/log.h>
#include <nativehelper/JNIHelp.h>
#include <nativehelper/ScopedLocalRef.h>

#include <atomic>

#include "cola.h"

namespace apkruntime {
namespace {

// O período do quadro do display do Runtime: o da tela em que a janela está, com o hospedeiro de
// janela (Degrau 1); sem ele, 60 Hz, a taxa do display fixo de apkruntime.servicos.Tela.
int64_t PeriodoDoDisplay() {
  host_tela tela;
  return host_hospedeiro_tela(&tela) ? tela.periodo_ns : int64_t{1'000'000'000 / 60};
}
constexpr int64_t kDisplayFisico = 0;

struct {
  jclass dados;
  jclass linha;
  jmethodID novosDados;
  jmethodID novaLinha;
  jmethodID dispatchVsync;
  jfieldID preferredFrameTimelineIndex;
  jfieldID frameTimelinesLength;
  jfieldID frameInterval;
  jfieldID numberQueuedBuffers;
  jfieldID frameTimelines;
  jfieldID vsyncId;
  jfieldID expectedPresentationTime;
  jfieldID deadline;
} gJava;

struct Receptor {
  host_relogio* relogio;
  jweak receptor;
  jweak dados;
  // O finalizador pode rodar em qualquer thread; quem libera é a thread da fila.
  std::atomic<bool> descartado{false};
};

void Entregar(JNIEnv* env, Receptor* r, int64_t instante_ns, uint32_t numero) {
  const int64_t periodo_ns = host_relogio_periodo_ns(r->relogio);
  ScopedLocalRef<jobject> receptor(env, env->NewLocalRef(r->receptor));
  ScopedLocalRef<jobject> dados(env, env->NewLocalRef(r->dados));
  if (receptor.get() == nullptr || dados.get() == nullptr) return;
  env->SetIntField(dados.get(), gJava.preferredFrameTimelineIndex, 0);
  env->SetIntField(dados.get(), gJava.frameTimelinesLength, 1);
  env->SetLongField(dados.get(), gJava.frameInterval, periodo_ns);
  env->SetIntField(dados.get(), gJava.numberQueuedBuffers, 0);
  ScopedLocalRef<jobjectArray> linhas(
      env, static_cast<jobjectArray>(env->GetObjectField(dados.get(), gJava.frameTimelines)));
  ScopedLocalRef<jobject> linha(env, env->GetObjectArrayElement(linhas.get(), 0));
  env->SetLongField(linha.get(), gJava.vsyncId, instante_ns / periodo_ns);
  env->SetLongField(linha.get(), gJava.expectedPresentationTime, instante_ns + periodo_ns);
  env->SetLongField(linha.get(), gJava.deadline, instante_ns + periodo_ns);
  env->CallVoidMethod(receptor.get(), gJava.dispatchVsync, instante_ns, kDisplayFisico,
                      static_cast<jint>(numero));
}

void Liberar(JNIEnv* env, Receptor* r) {
  env->DeleteWeakGlobalRef(r->receptor);
  env->DeleteWeakGlobalRef(r->dados);
  host_relogio_destruir(r->relogio);
  delete r;
}

int32_t QuandoPronto(void* contexto, int32_t, int32_t) {
  Receptor* r = static_cast<Receptor*>(contexto);
  JNIEnv* env = AmbienteDaThread();
  if (r->descartado.load(std::memory_order_acquire)) {
    Liberar(env, r);
    return 0;
  }
  int64_t instante_ns = 0;
  uint32_t numero = 0;
  const int32_t lido = host_relogio_ler(r->relogio, &instante_ns, &numero);
  LOG_ALWAYS_FATAL_IF(lido < 0, "relógio de quadros: errno %d", -lido);
  if (lido == 1) Entregar(env, r, instante_ns, numero);
  return 1;
}

void Descartar(void* contexto) {
  Receptor* r = static_cast<Receptor*>(contexto);
  r->descartado.store(true, std::memory_order_release);
  const int32_t erro = host_relogio_sinalizar(r->relogio);
  LOG_ALWAYS_FATAL_IF(erro != 0, "relógio de quadros: errno %d", erro);
}

jlong nativeInit(JNIEnv* env, jclass, jobject receptor, jobject dados, jobject fila, jint, jint,
                 jlong) {
  int32_t erro = 0;
  host_relogio* relogio = host_relogio_criar(PeriodoDoDisplay(), &erro);
  if (relogio == nullptr) {
    jniThrowExceptionFmt(env, "java/lang/RuntimeException",
                         "Failed to initialize display event receiver: errno %d", erro);
    return 0;
  }
  jclass referencia = env->FindClass("java/lang/ref/Reference");
  jmethodID get = env->GetMethodID(referencia, "get", "()Ljava/lang/Object;");
  ScopedLocalRef<jobject> objeto(env, env->CallObjectMethod(receptor, get));
  ScopedLocalRef<jobject> dados_objeto(env, env->CallObjectMethod(dados, get));
  auto* r = new Receptor{relogio, env->NewWeakGlobalRef(objeto.get()),
                         env->NewWeakGlobalRef(dados_objeto.get())};
  if (!ObservarNaFila(env, fila, host_relogio_descritor(relogio), 1, QuandoPronto, r)) {
    Liberar(env, r);
    jniThrowException(env, "java/lang/RuntimeException",
                      "Failed to initialize display event receiver: no message queue");
    return 0;
  }
  return reinterpret_cast<jlong>(r);
}

// Os dados do último vsync, que o Choreographer pede quando um quadro atrasa mais que um período:
// a linha do tempo do quadro seguinte a ele, como a do dispatchVsync.
jobject nativeGetLatestVsyncEventData(JNIEnv* env, jclass, jlong ptr) {
  const host_relogio* relogio = reinterpret_cast<Receptor*>(ptr)->relogio;
  const int64_t periodo_ns = host_relogio_periodo_ns(relogio);
  const int64_t instante_ns = host_relogio_ultimo_vsync_ns(relogio);
  ScopedLocalRef<jobjectArray> linhas(env, env->NewObjectArray(1, gJava.linha, nullptr));
  if (linhas.get() == nullptr) return nullptr;
  ScopedLocalRef<jobject> linha(env, env->NewObject(gJava.linha, gJava.novaLinha,
                                                    static_cast<jlong>(instante_ns / periodo_ns),
                                                    static_cast<jlong>(instante_ns + periodo_ns),
                                                    static_cast<jlong>(instante_ns + periodo_ns)));
  if (linha.get() == nullptr) return nullptr;
  env->SetObjectArrayElement(linhas.get(), 0, linha.get());
  return env->NewObject(gJava.dados, gJava.novosDados, linhas.get(), 0, 1, periodo_ns, 0);
}

jlong nativeGetDisplayEventReceiverFinalizer(JNIEnv*, jclass) {
  return reinterpret_cast<jlong>(&Descartar);
}

void nativeScheduleVsync(JNIEnv* env, jclass, jlong ptr) {
  const int32_t erro =
      host_relogio_agendar(reinterpret_cast<Receptor*>(ptr)->relogio, PeriodoDoDisplay());
  if (erro != 0) {
    jniThrowExceptionFmt(env, "java/lang/RuntimeException",
                         "Failed to schedule next vertical sync pulse: errno %d", erro);
  }
}

const JNINativeMethod kMetodos[] = {
    {"nativeInit",
     "(Ljava/lang/ref/WeakReference;Ljava/lang/ref/WeakReference;Landroid/os/MessageQueue;IIJ)J",
     reinterpret_cast<void*>(nativeInit)},
    {"nativeGetDisplayEventReceiverFinalizer", "()J",
     reinterpret_cast<void*>(nativeGetDisplayEventReceiverFinalizer)},
    // @FastNative
    {"nativeScheduleVsync", "(J)V", reinterpret_cast<void*>(nativeScheduleVsync)},
    {"nativeGetLatestVsyncEventData", "(J)Landroid/view/DisplayEventReceiver$VsyncEventData;",
     reinterpret_cast<void*>(nativeGetLatestVsyncEventData)},
};

}  // namespace

int RegistrarReceptorDeQuadros(JNIEnv* env) {
  // Os nativos antes das procuras: procurar um método inicia a classe, e o inicializador dela chama
  // nativeGetDisplayEventReceiverFinalizer.
  if (jniRegisterNativeMethods(env, "android/view/DisplayEventReceiver", kMetodos,
                               NELEM(kMetodos)) < 0) {
    return JNI_ERR;
  }
  jclass receptor = env->FindClass("android/view/DisplayEventReceiver");
  jclass dados = env->FindClass("android/view/DisplayEventReceiver$VsyncEventData");
  jclass linha = env->FindClass("android/view/DisplayEventReceiver$VsyncEventData$FrameTimeline");
  if (receptor == nullptr || dados == nullptr || linha == nullptr) return JNI_ERR;
  gJava.dados = static_cast<jclass>(env->NewGlobalRef(dados));
  gJava.linha = static_cast<jclass>(env->NewGlobalRef(linha));
  gJava.novosDados = env->GetMethodID(
      dados, "<init>", "([Landroid/view/DisplayEventReceiver$VsyncEventData$FrameTimeline;IIJI)V");
  gJava.novaLinha = env->GetMethodID(linha, "<init>", "(JJJ)V");
  gJava.dispatchVsync = env->GetMethodID(receptor, "dispatchVsync", "(JJI)V");
  gJava.preferredFrameTimelineIndex = env->GetFieldID(dados, "preferredFrameTimelineIndex", "I");
  gJava.frameTimelinesLength = env->GetFieldID(dados, "frameTimelinesLength", "I");
  gJava.frameInterval = env->GetFieldID(dados, "frameInterval", "J");
  gJava.numberQueuedBuffers = env->GetFieldID(dados, "numberQueuedBuffers", "I");
  gJava.frameTimelines = env->GetFieldID(
      dados, "frameTimelines", "[Landroid/view/DisplayEventReceiver$VsyncEventData$FrameTimeline;");
  gJava.vsyncId = env->GetFieldID(linha, "vsyncId", "J");
  gJava.expectedPresentationTime = env->GetFieldID(linha, "expectedPresentationTime", "J");
  gJava.deadline = env->GetFieldID(linha, "deadline", "J");
  return env->ExceptionCheck() ? JNI_ERR : 0;
}

}  // namespace apkruntime
