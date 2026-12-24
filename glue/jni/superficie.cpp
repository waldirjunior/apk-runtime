// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A superfície da janela do app no Runtime (Degrau 1, ADR 0014 e ADR 0015): a ANativeWindow em que
// o libhwui desenha, os nativos de android.view.Surface que o caminho chama e os de
// android.graphics.BLASTBufferQueue, no lugar do android_view_Surface.cpp de hospedeiro (feito para
// o Surface de mentira do libhostgraphics) e do android_graphics_BLASTBufferQueue.cpp, que fala com
// o SurfaceFlinger pelo libgui.
//
// A ANativeWindow do Runtime estende o android::Surface do libhostgraphics, que é o tipo que o JNI
// do libhwui espera no objeto nativo do Surface Java, e sobrescreve tudo o que a janela faz: os
// buffers são os da superfície da janela do hospedeiro (host/hospedeiro.h), em RGBA, que o pipeline
// de CPU do libhwui tira a cada quadro (patches/frameworks/base/0003) e entrega à janela. Operação
// que o Runtime não atende é recusada com o código dela no log.
//
// O BLASTBufferQueue do Runtime liga a camada da janela (o SurfaceControl do relayout) à
// superfície: no Android ele põe cada buffer numa transação aplicada ao SurfaceFlinger; aqui o
// buffer vai direto à janela, e as transações do framework seguem pela composição (composicao.cpp).
// A ordem das transações vale por construção: cada uma é aplicada na hora, na thread que a aplica,
// e nenhuma fica pendente, então o token de ordem e o retorno de transação travada não têm o que
// fazer.

// O gui/Surface.h do libhostgraphics usa nsecs_t sem incluir o utils/Timers.h, que vem antes.
// clang-format off
#include <utils/Timers.h>
// clang-format on
#include <android/native_window_jni.h>
#include <gui/Surface.h>
#include <host/composicao.h>
#include <host/hospedeiro.h>
#include <log/log.h>
#include <nativehelper/JNIHelp.h>
#include <system/graphics-base-v1.0.h>
#include <system/window.h>
#include <ui/ANativeObjectBase.h>
#include <unistd.h>

#include <algorithm>
#include <array>
#include <atomic>
#include <cerrno>
#include <cstdarg>
#include <mutex>
#include <optional>
#include <utility>
#include <vector>

#include "cola.h"

namespace apkruntime {
namespace {

using android::sp;

struct {
  jclass classe;
  jmethodID construtor;
  jfieldID objetoNativo;
  jfieldID trava;
} gSurface;

jmethodID gAoEsperarSoltura;
std::atomic<uint64_t> gPixelsRedesenhados{0};

// O dono das referências fortes que os objetos Surface do Java guardam.
const int kDonoJava = 0;

class BufferNativo
    : public android::ANativeObjectBase<ANativeWindowBuffer, BufferNativo, android::RefBase> {
 public:
  explicit BufferNativo(uint32_t indice) : indice_(indice) {
    format = HAL_PIXEL_FORMAT_RGBA_8888;
    usage = 0;
  }

  void Preencher(const host_buffer& b) {
    width = static_cast<int>(b.largura);
    height = static_cast<int>(b.altura);
    stride = static_cast<int>(b.linha_bytes / 4);
    reserved[0] = b.pixels;
  }

  uint32_t indice() const { return indice_; }

 private:
  ~BufferNativo() override = default;
  const uint32_t indice_;
};

class SuperficieNativa : public android::Surface {
 public:
  SuperficieNativa(host_superficie* superficie, uint64_t camada, uint32_t largura, uint32_t altura,
                   uint32_t densidade)
      : android::Surface(nullptr),
        superficie_(superficie),
        camada_(camada),
        largura_(largura),
        altura_(altura),
        densidade_(densidade) {
    ANativeWindow::setSwapInterval = GanchoDeIntervalo;
    ANativeWindow::dequeueBuffer_DEPRECATED = GanchoObsoletoDeTirar;
    ANativeWindow::lockBuffer_DEPRECATED = GanchoObsoleto;
    ANativeWindow::queueBuffer_DEPRECATED = GanchoObsoleto;
    ANativeWindow::cancelBuffer_DEPRECATED = GanchoObsoleto;
    ANativeWindow::queueBuffer = GanchoDeEntregar;
    ANativeWindow::cancelBuffer = GanchoDeDevolver;
    const_cast<int&>(ANativeWindow::minSwapInterval) = 0;
    const_cast<int&>(ANativeWindow::maxSwapInterval) = 1;
    for (uint32_t i = 0; i < buffers_.size(); i++) buffers_[i] = sp<BufferNativo>::make(i);
  }

  // A camada, o tamanho e a densidade dos próximos buffers. Como no BLASTBufferQueue, vale no
  // próximo buffer tirado: o RenderThread pode estar com um do tamanho anterior.
  void Redimensionar(uint64_t camada, uint32_t largura, uint32_t altura, uint32_t densidade) {
    std::lock_guard<std::mutex> trava(trava_);
    trocar_ = trocar_ || camada != camada_ || largura != largura_ || altura != altura_ ||
              densidade != densidade_;
    camada_ = camada;
    largura_ = largura;
    altura_ = altura;
    densidade_ = densidade;
  }

  // O Surface.destroy do framework: nenhum buffer sai mais, e a superfície do hospedeiro acaba com
  // a volta do que está com o RenderThread, se há um.
  void Fechar() {
    std::lock_guard<std::mutex> trava(trava_);
    fechada_ = true;
    SoltarSeFechada();
  }

  // Guarda a transação para ser aplicada quando o quadro de número `quadro` for entregue, como o
  // BLASTBufferQueue faz com o buffer daquele quadro; se ele já foi entregue, aplica agora.
  void GuardarParaOQuadro(uint64_t quadro, host_transacao* transacao) {
    {
      std::lock_guard<std::mutex> trava(trava_);
      if (quadro >= proximoQuadro_) {
        pendentes_.emplace_back(quadro, transacao);
        return;
      }
    }
    Aplicar(transacao);
  }

  // Aplica já as transações guardadas até o quadro `quadro`, que não vai ser entregue.
  void AplicarAteOQuadro(uint64_t quadro) {
    std::vector<host_transacao*> guardadas;
    {
      std::lock_guard<std::mutex> trava(trava_);
      guardadas = TirarPendentesAte(quadro);
    }
    for (host_transacao* transacao : guardadas) Aplicar(transacao);
  }

  void DefinirEsperaDeSoltura(JNIEnv* env, jobject retorno) {
    std::lock_guard<std::mutex> trava(trava_);
    if (esperaDeSoltura_ != nullptr) env->DeleteGlobalRef(esperaDeSoltura_);
    esperaDeSoltura_ = retorno != nullptr ? env->NewGlobalRef(retorno) : nullptr;
  }

  int query(int what, int* value) const override {
    std::lock_guard<std::mutex> trava(trava_);
    switch (what) {
      case NATIVE_WINDOW_WIDTH:
      case NATIVE_WINDOW_DEFAULT_WIDTH:
        *value = static_cast<int>(largura_);
        return android::OK;
      case NATIVE_WINDOW_HEIGHT:
      case NATIVE_WINDOW_DEFAULT_HEIGHT:
        *value = static_cast<int>(altura_);
        return android::OK;
      case NATIVE_WINDOW_FORMAT:
        *value = HAL_PIXEL_FORMAT_RGBA_8888;
        return android::OK;
      case NATIVE_WINDOW_MIN_UNDEQUEUED_BUFFERS:
        *value = 1;
        return android::OK;
      case NATIVE_WINDOW_BUFFER_AGE:
        *value = static_cast<int>(idade_);
        return android::OK;
      case NATIVE_WINDOW_CONCRETE_TYPE:
        *value = NATIVE_WINDOW_SURFACE;
        return android::OK;
      case NATIVE_WINDOW_IS_VALID:
        *value = superficie_ != nullptr && !fechada_;
        return android::OK;
      case NATIVE_WINDOW_TRANSFORM_HINT:
        *value = 0;
        return android::OK;
      case NATIVE_WINDOW_CONSUMER_RUNNING_BEHIND:
        *value = 0;
        return android::OK;
      default:
        ALOGE("ANativeWindow do Runtime: consulta %d não atendida", what);
        return android::INVALID_OPERATION;
    }
  }

  int lock(ANativeWindow_Buffer*, ARect*) override {
    ALOGE("ANativeWindow do Runtime: lock (desenho por software no Surface) não atendido");
    return android::INVALID_OPERATION;
  }

  int unlockAndPost() override {
    ALOGE("ANativeWindow do Runtime: unlockAndPost (desenho por software no Surface) não atendido");
    return android::INVALID_OPERATION;
  }

 protected:
  ~SuperficieNativa() override {
    for (auto& [quadro, transacao] : pendentes_) host_transacao_destruir(transacao);
    if (superficie_ != nullptr) host_superficie_destruir(superficie_);
    if (esperaDeSoltura_ != nullptr) AmbienteDaThread()->DeleteGlobalRef(esperaDeSoltura_);
  }

  int dequeueBuffer(ANativeWindowBuffer** buffer, int* fenceFd) override {
    jobject esperaDeSoltura = nullptr;
    int64_t espera = 0;
    {
      std::lock_guard<std::mutex> trava(trava_);
      if (superficie_ == nullptr || fechada_) return -EINVAL;
      const nsecs_t inicio = systemTime(SYSTEM_TIME_MONOTONIC);
      host_buffer tirado;
      int32_t erro = TrocarSuperficie();
      if (erro != 0) return -erro;
      erro = host_superficie_tirar(superficie_, prazo_, &tirado);
      ultimoInicioDeTirar_ = inicio;
      ultimaDuracaoDeTirar_ = systemTime(SYSTEM_TIME_MONOTONIC) - inicio;
      if (erro != 0) return -erro;
      sp<BufferNativo>& nativo = buffers_.at(tirado.indice);
      nativo->Preencher(tirado);
      idade_ = tirado.idade;
      tirado_ = nativo.get();
      *buffer = nativo.get();
      if (fenceFd != nullptr) *fenceFd = -1;
      espera = tirado.espera_ns;
      if (espera > 0 && esperaDeSoltura_ != nullptr) {
        esperaDeSoltura = AmbienteDaThread()->NewLocalRef(esperaDeSoltura_);
      }
    }
    if (esperaDeSoltura != nullptr) {
      JNIEnv* env = AmbienteDaThread();
      env->CallVoidMethod(esperaDeSoltura, gAoEsperarSoltura, static_cast<jlong>(espera));
      env->DeleteLocalRef(esperaDeSoltura);
    }
    return android::OK;
  }

  int queueBuffer(ANativeWindowBuffer* buffer, int fenceFd) override {
    if (fenceFd >= 0) close(fenceFd);
    std::vector<host_transacao*> doQuadro;
    int32_t erro;
    {
      std::lock_guard<std::mutex> trava(trava_);
      if (buffer != tirado_) return -EINVAL;
      const nsecs_t inicio = systemTime(SYSTEM_TIME_MONOTONIC);
      erro = host_superficie_entregar(superficie_, tirado_->indice());
      ultimaDuracaoDeEntregar_ = systemTime(SYSTEM_TIME_MONOTONIC) - inicio;
      tirado_ = nullptr;
      if (erro == 0) {
        doQuadro = TirarPendentesAte(proximoQuadro_++);
        gPixelsRedesenhados += redesenhados_.value_or(uint64_t{largura_} * altura_);
      }
      redesenhados_.reset();
      SoltarSeFechada();
    }
    for (host_transacao* transacao : doQuadro) Aplicar(transacao);
    return erro == 0 ? android::OK : -erro;
  }

  int cancelBuffer(ANativeWindowBuffer* buffer, int fenceFd) override {
    if (fenceFd >= 0) close(fenceFd);
    std::lock_guard<std::mutex> trava(trava_);
    if (buffer != tirado_) return -EINVAL;
    const int32_t erro = host_superficie_devolver(superficie_, tirado_->indice());
    tirado_ = nullptr;
    SoltarSeFechada();
    return erro == 0 ? android::OK : -erro;
  }

  int perform(int operation, va_list args) override {
    std::lock_guard<std::mutex> trava(trava_);
    switch (operation) {
      case NATIVE_WINDOW_SET_BUFFER_COUNT: {
        const size_t pedido = va_arg(args, size_t);
        if (pedido > HOST_MAXIMO_DE_BUFFERS) {
          ALOGE("ANativeWindow do Runtime: %zu buffers pedidos, o máximo é %d", pedido,
                HOST_MAXIMO_DE_BUFFERS);
          return android::BAD_VALUE;
        }
        return android::OK;
      }
      case NATIVE_WINDOW_SET_DEQUEUE_TIMEOUT:
        prazo_ = va_arg(args, int64_t);
        return android::OK;
      case NATIVE_WINDOW_GET_LAST_DEQUEUE_START:
        *va_arg(args, int64_t*) = ultimoInicioDeTirar_;
        return android::OK;
      case NATIVE_WINDOW_GET_LAST_DEQUEUE_DURATION:
        *va_arg(args, int64_t*) = ultimaDuracaoDeTirar_;
        return android::OK;
      case NATIVE_WINDOW_GET_LAST_QUEUE_DURATION:
        *va_arg(args, int64_t*) = ultimaDuracaoDeEntregar_;
        return android::OK;
      case NATIVE_WINDOW_GET_NEXT_FRAME_ID:
        *va_arg(args, uint64_t*) = proximoQuadro_;
        return android::OK;
      // Buffer de tamanho diferente do da janela não é esticado: a camada da janela mostra o
      // buffer a partir do canto de cima, sem escala.
      case NATIVE_WINDOW_SET_SCALING_MODE:
        if (va_arg(args, int) != NATIVE_WINDOW_SCALING_MODE_FREEZE) {
          ALOGE("ANativeWindow do Runtime: só o modo de escala FREEZE é atendido");
          return android::BAD_VALUE;
        }
        return android::OK;
      case NATIVE_WINDOW_SET_SURFACE_DAMAGE: {
        const auto* partes = va_arg(args, const android_native_rect_t*);
        const size_t quantas = va_arg(args, size_t);
        if (quantas == 0) {
          redesenhados_.reset();
          return android::OK;
        }
        redesenhados_ = 0;
        for (size_t i = 0; i < quantas; i++) {
          *redesenhados_ += static_cast<uint64_t>(partes[i].right - partes[i].left) *
                            static_cast<uint64_t>(partes[i].bottom - partes[i].top);
        }
        return android::OK;
      }
      // A linha do tempo do quadro serve ao rastreio de quadros do SurfaceFlinger, que o Runtime
      // não tem: não há o que guardar.
      case NATIVE_WINDOW_SET_FRAME_TIMELINE_INFO:
        return android::OK;
      default:
        ALOGE("ANativeWindow do Runtime: operação %d não atendida", operation);
        return android::INVALID_OPERATION;
    }
  }

  int setSwapInterval(int) override { return android::OK; }

 private:
  // Tira da fila as transações guardadas até o quadro `quadro`, na ordem em que chegaram.
  std::vector<host_transacao*> TirarPendentesAte(uint64_t quadro) {
    std::vector<host_transacao*> tiradas;
    auto fim = std::stable_partition(pendentes_.begin(), pendentes_.end(),
                                     [quadro](const auto& p) { return p.first > quadro; });
    for (auto it = fim; it != pendentes_.end(); ++it) tiradas.push_back(it->second);
    pendentes_.erase(fim, pendentes_.end());
    return tiradas;
  }

  void SoltarSeFechada() {
    if (!fechada_ || tirado_ != nullptr || superficie_ == nullptr) return;
    host_superficie_destruir(superficie_);
    superficie_ = nullptr;
  }

  // Põe no lugar da superfície do hospedeiro a do tamanho pedido, se mudou; devolve 0 ou o errno.
  int32_t TrocarSuperficie() {
    if (!trocar_ || tirado_ != nullptr) return 0;
    host_superficie_destruir(superficie_);
    int32_t erro = 0;
    superficie_ = host_superficie_criar(camada_, largura_, altura_, densidade_, &erro);
    if (superficie_ == nullptr) {
      ALOGE("superfície de %ux%u não criada: errno %d", largura_, altura_, erro);
      return erro;
    }
    trocar_ = false;
    return 0;
  }

  // Aplica e destrói uma transação guardada; a recusa vai para o log, porque quem entrega o quadro
  // (o RenderThread) não tem a quem devolvê-la.
  static void Aplicar(host_transacao* transacao) {
    char* recusa = host_transacao_aplicar(transacao);
    if (recusa != nullptr) {
      ALOGE("transação guardada para o quadro recusada: %s", recusa);
      host_composicao_liberar_mensagem(recusa);
    }
    host_transacao_destruir(transacao);
  }

  static SuperficieNativa* De(ANativeWindow* janela) {
    return static_cast<SuperficieNativa*>(getSelf(janela));
  }

  // Cada entrega vai à janela no quadro seguinte do Choreographer: os intervalos 0 e 1 dão o mesmo.
  static int GanchoDeIntervalo(ANativeWindow* janela, int intervalo) {
    return De(janela)->setSwapInterval(intervalo);
  }

  static int GanchoDeEntregar(ANativeWindow* janela, ANativeWindowBuffer* buffer, int fence) {
    return De(janela)->queueBuffer(buffer, fence);
  }

  static int GanchoDeDevolver(ANativeWindow* janela, ANativeWindowBuffer* buffer, int fence) {
    return De(janela)->cancelBuffer(buffer, fence);
  }

  static int GanchoObsoletoDeTirar(ANativeWindow*, ANativeWindowBuffer**) {
    ALOGE("ANativeWindow do Runtime: dequeueBuffer sem cerca (obsoleto) não atendido");
    return android::INVALID_OPERATION;
  }

  static int GanchoObsoleto(ANativeWindow*, ANativeWindowBuffer*) {
    ALOGE("ANativeWindow do Runtime: operação de buffer sem cerca (obsoleta) não atendida");
    return android::INVALID_OPERATION;
  }

  mutable std::mutex trava_;
  host_superficie* superficie_;
  uint64_t camada_;
  uint32_t largura_;
  uint32_t altura_;
  uint32_t densidade_;
  // O tamanho ou a densidade pedidos são outros que os da superfície do hospedeiro.
  bool trocar_ = false;
  bool fechada_ = false;
  std::array<sp<BufferNativo>, HOST_MAXIMO_DE_BUFFERS> buffers_;
  BufferNativo* tirado_ = nullptr;
  uint32_t idade_ = 0;
  int64_t prazo_ = 4'000'000'000;
  nsecs_t ultimoInicioDeTirar_ = 0;
  nsecs_t ultimaDuracaoDeTirar_ = 0;
  nsecs_t ultimaDuracaoDeEntregar_ = 0;
  // O número do próximo quadro entregue, como o do BufferQueue: o primeiro é 1.
  uint64_t proximoQuadro_ = 1;
  // A área que mudou no quadro tirado; vazia, a janela inteira.
  std::optional<uint64_t> redesenhados_;
  std::vector<std::pair<uint64_t, host_transacao*>> pendentes_;
  jobject esperaDeSoltura_ = nullptr;
};

jobject NovoSurfaceJava(JNIEnv* env, const sp<SuperficieNativa>& superficie) {
  jobject objeto = env->NewObject(gSurface.classe, gSurface.construtor,
                                  reinterpret_cast<jlong>(superficie.get()));
  if (objeto != nullptr) superficie->incStrong(&kDonoJava);
  return objeto;
}

// android.view.Surface

jboolean Surface_nativeIsValid(JNIEnv*, jclass, jlong objeto) {
  return objeto != 0 ? JNI_TRUE : JNI_FALSE;
}

void Surface_nativeRelease(JNIEnv*, jclass, jlong objeto) {
  reinterpret_cast<SuperficieNativa*>(objeto)->decStrong(&kDonoJava);
}

// O Java solta a referência dele logo depois, pelo nativeRelease.
void Surface_nativeDestroy(JNIEnv*, jclass, jlong objeto) {
  reinterpret_cast<SuperficieNativa*>(objeto)->Fechar();
}

const JNINativeMethod kMetodosDoSurface[] = {
    {"nativeIsValid", "(J)Z", reinterpret_cast<void*>(Surface_nativeIsValid)},
    {"nativeRelease", "(J)V", reinterpret_cast<void*>(Surface_nativeRelease)},
    {"nativeDestroy", "(J)V", reinterpret_cast<void*>(Surface_nativeDestroy)},
};

// android.graphics.BLASTBufferQueue

struct FilaDeBuffers {
  host_camada* camada = nullptr;
  uint32_t largura = 0;
  uint32_t altura = 0;
  sp<SuperficieNativa> superficie;
  jobject esperaDeSoltura = nullptr;
};

FilaDeBuffers* F(jlong ptr) { return reinterpret_cast<FilaDeBuffers*>(ptr); }

uint32_t DensidadeDaTela() {
  host_tela tela;
  LOG_ALWAYS_FATAL_IF(!host_hospedeiro_tela(&tela), "superfície sem hospedeiro de janela");
  return tela.densidade_dpi;
}

void LancarRecusaDaSuperficie(JNIEnv* env, int32_t erro) {
  jniThrowExceptionFmt(env, "java/lang/IllegalStateException",
                       "superfície da janela recusada pelo hospedeiro: errno %d do Android", erro);
}

jlong BLASTBufferQueue_nativeCreate(JNIEnv*, jclass, jstring, jboolean) {
  return reinterpret_cast<jlong>(new FilaDeBuffers());
}

void BLASTBufferQueue_nativeDestroy(JNIEnv* env, jclass, jlong ptr) {
  FilaDeBuffers* fila = F(ptr);
  if (fila->camada != nullptr) host_camada_liberar(fila->camada);
  if (fila->esperaDeSoltura != nullptr) env->DeleteGlobalRef(fila->esperaDeSoltura);
  delete fila;
}

void BLASTBufferQueue_nativeUpdate(JNIEnv*, jclass, jlong ptr, jlong camada, jlong largura,
                                   jlong altura, jint) {
  FilaDeBuffers* fila = F(ptr);
  if (fila->camada != nullptr) host_camada_liberar(fila->camada);
  fila->camada = host_camada_copiar(reinterpret_cast<host_camada*>(camada));
  fila->largura = static_cast<uint32_t>(largura);
  fila->altura = static_cast<uint32_t>(altura);
  if (fila->superficie != nullptr) {
    fila->superficie->Redimensionar(host_camada_identificador(fila->camada), fila->largura,
                                    fila->altura, DensidadeDaTela());
  }
}

jboolean BLASTBufferQueue_nativeIsSameSurfaceControl(JNIEnv*, jclass, jlong ptr, jlong camada) {
  const FilaDeBuffers* fila = F(ptr);
  return fila->camada != nullptr &&
                 host_camada_identificador(fila->camada) ==
                     host_camada_identificador(reinterpret_cast<host_camada*>(camada))
             ? JNI_TRUE
             : JNI_FALSE;
}

jobject BLASTBufferQueue_nativeGetSurface(JNIEnv* env, jclass, jlong ptr, jboolean) {
  FilaDeBuffers* fila = F(ptr);
  if (fila->superficie == nullptr) {
    int32_t erro = 0;
    const uint32_t densidade = DensidadeDaTela();
    const uint64_t camada = host_camada_identificador(fila->camada);
    host_superficie* superficie =
        host_superficie_criar(camada, fila->largura, fila->altura, densidade, &erro);
    if (superficie == nullptr) {
      LancarRecusaDaSuperficie(env, erro);
      return nullptr;
    }
    fila->superficie =
        sp<SuperficieNativa>::make(superficie, camada, fila->largura, fila->altura, densidade);
    fila->superficie->DefinirEsperaDeSoltura(env, fila->esperaDeSoltura);
  }
  return NovoSurfaceJava(env, fila->superficie);
}

// Junta as operações da transação numa transação guardada para o quadro dado.
void BLASTBufferQueue_nativeMergeWithNextTransaction(JNIEnv* env, jclass, jlong ptr,
                                                     jlong transacao, jlong quadro) {
  host_transacao* guardada = host_transacao_criar();
  host_transacao_juntar(guardada, reinterpret_cast<host_transacao*>(transacao));
  FilaDeBuffers* fila = F(ptr);
  if (fila->superficie != nullptr) {
    fila->superficie->GuardarParaOQuadro(static_cast<uint64_t>(quadro), guardada);
    return;
  }
  char* recusa = host_transacao_aplicar(guardada);
  host_transacao_destruir(guardada);
  if (recusa != nullptr) {
    jniThrowException(env, "java/lang/IllegalStateException", recusa);
    host_composicao_liberar_mensagem(recusa);
  }
}

// O framework chama quando o quadro não produziu buffer: sem isto, as transações dele esperariam
// para sempre.
void BLASTBufferQueue_nativeApplyPendingTransactions(JNIEnv*, jclass, jlong ptr, jlong quadro) {
  FilaDeBuffers* fila = F(ptr);
  if (fila->superficie != nullptr) {
    fila->superficie->AplicarAteOQuadro(static_cast<uint64_t>(quadro));
  }
}

void BLASTBufferQueue_nativeSetApplyToken(JNIEnv*, jclass, jlong, jobject) {}

void BLASTBufferQueue_nativeSetTransactionHangCallback(JNIEnv*, jclass, jlong, jobject) {}

void BLASTBufferQueue_nativeSetWaitForBufferReleaseCallback(JNIEnv* env, jclass, jlong ptr,
                                                            jobject retorno) {
  FilaDeBuffers* fila = F(ptr);
  if (fila->esperaDeSoltura != nullptr) env->DeleteGlobalRef(fila->esperaDeSoltura);
  fila->esperaDeSoltura = retorno != nullptr ? env->NewGlobalRef(retorno) : nullptr;
  if (fila->superficie != nullptr) fila->superficie->DefinirEsperaDeSoltura(env, retorno);
}

const JNINativeMethod kMetodosDaFila[] = {
    {"nativeCreate", "(Ljava/lang/String;Z)J",
     reinterpret_cast<void*>(BLASTBufferQueue_nativeCreate)},
    {"nativeDestroy", "(J)V", reinterpret_cast<void*>(BLASTBufferQueue_nativeDestroy)},
    {"nativeUpdate", "(JJJJI)V", reinterpret_cast<void*>(BLASTBufferQueue_nativeUpdate)},
    {"nativeIsSameSurfaceControl", "(JJ)Z",
     reinterpret_cast<void*>(BLASTBufferQueue_nativeIsSameSurfaceControl)},
    {"nativeGetSurface", "(JZ)Landroid/view/Surface;",
     reinterpret_cast<void*>(BLASTBufferQueue_nativeGetSurface)},
    {"nativeMergeWithNextTransaction", "(JJJ)V",
     reinterpret_cast<void*>(BLASTBufferQueue_nativeMergeWithNextTransaction)},
    {"nativeApplyPendingTransactions", "(JJ)V",
     reinterpret_cast<void*>(BLASTBufferQueue_nativeApplyPendingTransactions)},
    {"nativeSetApplyToken", "(JLandroid/os/IBinder;)V",
     reinterpret_cast<void*>(BLASTBufferQueue_nativeSetApplyToken)},
    {"nativeSetTransactionHangCallback",
     "(JLandroid/graphics/BLASTBufferQueue$TransactionHangCallback;)V",
     reinterpret_cast<void*>(BLASTBufferQueue_nativeSetTransactionHangCallback)},
    {"nativeSetWaitForBufferReleaseCallback",
     "(JLandroid/graphics/BLASTBufferQueue$WaitForBufferReleaseCallback;)V",
     reinterpret_cast<void*>(BLASTBufferQueue_nativeSetWaitForBufferReleaseCallback)},
};

}  // namespace

uint64_t PixelsRedesenhados() { return gPixelsRedesenhados; }

int RegistrarSuperficie(JNIEnv* env) {
  jclass surface = env->FindClass("android/view/Surface");
  if (surface == nullptr) return JNI_ERR;
  gSurface.classe = static_cast<jclass>(env->NewGlobalRef(surface));
  gSurface.construtor = env->GetMethodID(surface, "<init>", "(J)V");
  gSurface.objetoNativo = env->GetFieldID(surface, "mNativeObject", "J");
  gSurface.trava = env->GetFieldID(surface, "mLock", "Ljava/lang/Object;");
  jclass espera = env->FindClass("android/graphics/BLASTBufferQueue$WaitForBufferReleaseCallback");
  if (espera == nullptr) return JNI_ERR;
  gAoEsperarSoltura = env->GetMethodID(espera, "onWaitForBufferRelease", "(J)V");
  if (gSurface.construtor == nullptr || gSurface.objetoNativo == nullptr ||
      gSurface.trava == nullptr || gAoEsperarSoltura == nullptr) {
    return JNI_ERR;
  }
  if (jniRegisterNativeMethods(env, "android/view/Surface", kMetodosDoSurface,
                               NELEM(kMetodosDoSurface)) < 0) {
    return JNI_ERR;
  }
  return jniRegisterNativeMethods(env, "android/graphics/BLASTBufferQueue", kMetodosDaFila,
                                  NELEM(kMetodosDaFila));
}

}  // namespace apkruntime

// A ANativeWindow do objeto nativo de um Surface Java, com uma referência a mais para quem pede;
// o HardwareRenderer do libhwui a procura pelo nome no libandroid_runtime.
extern "C" JNIEXPORT ANativeWindow* ANativeWindow_fromSurface(JNIEnv* env, jobject surface) {
  using apkruntime::gSurface;
  jobject trava = env->GetObjectField(surface, gSurface.trava);
  ANativeWindow* janela = nullptr;
  if (env->MonitorEnter(trava) == JNI_OK) {
    auto* superficie =
        reinterpret_cast<android::Surface*>(env->GetLongField(surface, gSurface.objetoNativo));
    if (superficie != nullptr) {
      janela = superficie;
      ANativeWindow_acquire(janela);
    }
    env->MonitorExit(trava);
  }
  env->DeleteLocalRef(trava);
  return janela;
}
