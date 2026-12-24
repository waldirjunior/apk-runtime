// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Nativos de android.view.InputEventReceiver do Runtime: o receptor de eventos de entrada da
// janela, no lugar do android_view_InputEventReceiver.cpp, que lê do canal pelo InputConsumer do
// libinput.
//
// Com o hospedeiro de janela (Degrau 1, D1.6; ADR 0014), os eventos vêm da fila de eventos da
// janela, observada na fila de mensagens da thread de interface, já com o canal da janela do app a
// que cada um vai (crates/host, hospedeiro/janelas.rs), e chegam ao receptor dela sem passar pelo
// canal: o toque como MotionEvent de um dedo na tela, a rolagem como a da roda de um mouse, a tecla
// como KeyEvent, e o foco por
// onFocusEvent. Como no Android, os MOVE se acumulam num lote, com histórico, que a janela consome
// uma vez por quadro (onBatchedInputEventPending e consumeBatchedInputEvents), e outro evento
// entrega antes o lote em aberto. O que não é do receptor (o tamanho da janela, o texto do teclado)
// vai ao ouvinte de apkruntime.servicos.Hospedeiro, na mesma ordem. Sem o hospedeiro (o dalvikvm),
// o receptor observa o canal, em que ninguém publica: um evento nele é defeito e falha pelo nome.

#include <android_view_KeyEvent.h>
#include <android_view_MotionEvent.h>
#include <attestation/HmacKeyManager.h>
#include <host/entrada.h>
#include <host/hospedeiro.h>
#include <input/Input.h>
#include <log/log.h>
#include <nativehelper/JNIHelp.h>
#include <nativehelper/ScopedLocalRef.h>

#include <map>
#include <memory>
#include <utility>

#include "cola.h"

namespace apkruntime {
namespace {

using android::MotionEvent;
using android::PointerCoords;

// Os eventos da fila, os do ALooper.
constexpr int32_t kEntrada = 1;
constexpr int32_t kErro = 4;
constexpr int32_t kDesligado = 8;

// O dispositivo da tela de toque, o de apkruntime.servicos.TelaDeToque.
constexpr int32_t kTelaDeToque = 1;
// O mouse, o de apkruntime.servicos.Mouse.
constexpr int32_t kMouse = 2;
// O sinal, fora dos do Android, do KeyEvent de um atalho de edição com o Comando do macOS, que
// chega ao app com o Ctrl. Também em apkruntime.webview.VistaDaPagina.
constexpr int32_t kDoComando = 0x00100000;
// Quanto o Android rola por unidade do eixo da roda, em dp: config_verticalScrollFactor e
// config_horizontalScrollFactor do framework-res.
constexpr float kDpPorUnidadeDaRoda = 64.0f;
constexpr float kDpiDeUmDp = 160.0f;
// O teclado virtual do Android, KeyCharacterMap.VIRTUAL_KEYBOARD.
constexpr int32_t kTecladoVirtual = -1;

struct {
  jmethodID dispatchInputEvent;
  jmethodID onFocusEvent;
  jmethodID onBatchedInputEventPending;
} gJava;

struct Receptor {
  jweak receptor;
  jobject fila;
  // A própria cópia do canal, porque o InputChannel da janela pode ser solto antes.
  host_canal* canal = nullptr;
  std::unique_ptr<MotionEvent> lote;
  bool lote_avisado = false;
  jint sequencia = 0;
  // O receptor pode ser descartado pelo tratamento de um evento que ele mesmo entregou.
  bool descartado = false;
};

// O que o long do Java guarda. Quem entrega um evento segura outra referência.
using Referencia = std::shared_ptr<Receptor>;

Referencia& R(jlong ptr) { return *reinterpret_cast<Referencia*>(ptr); }

// Os receptores das janelas do app com o hospedeiro, pelo identificador do canal, a fila de
// mensagens em que os eventos são observados e a janela com o foco. Só a thread de interface mexe.
struct {
  std::map<uint64_t, Referencia> receptores;
  jobject fila = nullptr;
  uint64_t com_foco = 0;
} gJanelas;

PointerCoords Coordenadas(const host_evento& toque) {
  PointerCoords coordenadas;
  coordenadas.clear();
  coordenadas.setAxisValue(AMOTION_EVENT_AXIS_X, toque.x);
  coordenadas.setAxisValue(AMOTION_EVENT_AXIS_Y, toque.y);
  coordenadas.setAxisValue(AMOTION_EVENT_AXIS_PRESSURE, 1.0f);
  return coordenadas;
}

std::unique_ptr<MotionEvent> NovoToque(const host_evento& toque) {
  android::PointerProperties dedo;
  dedo.clear();
  dedo.id = 0;
  dedo.toolType = android::ToolType::FINGER;
  const PointerCoords coordenadas = Coordenadas(toque);
  android::ftl::Flags<android::MotionFlag> sinais;
  if (toque.acao == AMOTION_EVENT_ACTION_CANCEL) sinais |= android::MotionFlag::CANCELED;
  const android::ui::Transform identidade;
  android::ui::Transform para_a_janela;
  para_a_janela.set(-toque.origem_x, -toque.origem_y);
  auto evento = std::make_unique<MotionEvent>();
  evento->initialize(android::InputEvent::nextId(), kTelaDeToque, AINPUT_SOURCE_TOUCHSCREEN,
                     android::ui::LogicalDisplayId::DEFAULT, android::INVALID_HMAC, toque.acao, 0,
                     sinais, AMOTION_EVENT_EDGE_FLAG_NONE, AMETA_NONE, 0,
                     android::MotionClassification::NONE, para_a_janela, 1.0f, 1.0f,
                     android::AMOTION_EVENT_INVALID_CURSOR_POSITION,
                     android::AMOTION_EVENT_INVALID_CURSOR_POSITION, identidade, toque.desceu_em_ns,
                     toque.instante_ns, 1, &dedo, &coordenadas);
  return evento;
}

// A rolagem como a da roda de um mouse, com os eixos na fração que o app volta a multiplicar pelo
// fator dele: para cima e para a direita são positivos no Android, e o conteúdo anda ao contrário
// da direita.
std::unique_ptr<MotionEvent> NovaRolagem(const host_evento& rolagem) {
  host_tela tela;
  LOG_ALWAYS_FATAL_IF(!host_hospedeiro_tela(&tela), "rolagem sem hospedeiro de janela");
  const float px_por_unidade =
      kDpPorUnidadeDaRoda * static_cast<float>(tela.densidade_dpi) / kDpiDeUmDp;
  android::PointerProperties ponteiro;
  ponteiro.clear();
  ponteiro.id = 0;
  ponteiro.toolType = android::ToolType::MOUSE;
  PointerCoords coordenadas;
  coordenadas.clear();
  coordenadas.setAxisValue(AMOTION_EVENT_AXIS_X, rolagem.x);
  coordenadas.setAxisValue(AMOTION_EVENT_AXIS_Y, rolagem.y);
  coordenadas.setAxisValue(AMOTION_EVENT_AXIS_VSCROLL,
                           static_cast<float>(rolagem.baixo_px) / px_por_unidade);
  coordenadas.setAxisValue(AMOTION_EVENT_AXIS_HSCROLL,
                           static_cast<float>(-rolagem.direita_px) / px_por_unidade);
  const android::ui::Transform identidade;
  android::ui::Transform para_a_janela;
  para_a_janela.set(-rolagem.origem_x, -rolagem.origem_y);
  auto evento = std::make_unique<MotionEvent>();
  evento->initialize(android::InputEvent::nextId(), kMouse, AINPUT_SOURCE_MOUSE,
                     android::ui::LogicalDisplayId::DEFAULT, android::INVALID_HMAC,
                     AMOTION_EVENT_ACTION_SCROLL, 0, {}, AMOTION_EVENT_EDGE_FLAG_NONE,
                     rolagem.modificadoras, 0, android::MotionClassification::NONE, para_a_janela,
                     1.0f, 1.0f, rolagem.x, rolagem.y, identidade, rolagem.instante_ns,
                     rolagem.instante_ns, 1, &ponteiro, &coordenadas);
  return evento;
}

void Entregar(JNIEnv* env, Receptor& r, jobject receptor, std::unique_ptr<MotionEvent> evento) {
  ScopedLocalRef<jobject> java =
      android::android_view_MotionEvent_obtainFromNative(env, std::move(evento));
  env->CallVoidMethod(receptor, gJava.dispatchInputEvent, ++r.sequencia, java.get());
}

// Entrega os MOVE acumulados num evento só; falso sem nenhum.
bool EntregarLote(JNIEnv* env, Receptor& r, jobject receptor) {
  r.lote_avisado = false;
  if (r.lote == nullptr) return false;
  Entregar(env, r, receptor, std::move(r.lote));
  return true;
}

void EntregarTecla(JNIEnv* env, Receptor& r, jobject receptor, const host_evento& evento) {
  int32_t sinais = AKEY_EVENT_FLAG_FROM_SYSTEM;
  if (evento.cancelada) sinais |= AKEY_EVENT_FLAG_CANCELED;
  // Como o InputDispatcher: a primeira repetição de uma tecla apertada é o toque longo dela.
  if (evento.repeticao == 1) sinais |= AKEY_EVENT_FLAG_LONG_PRESS;
  if (evento.do_comando) sinais |= kDoComando;
  android::KeyEvent tecla;
  tecla.initialize(android::InputEvent::nextId(), kTecladoVirtual, AINPUT_SOURCE_KEYBOARD,
                   android::ui::LogicalDisplayId::DEFAULT, android::INVALID_HMAC, evento.acao,
                   sinais, evento.codigo, 0, evento.modificadoras, evento.repeticao,
                   evento.desceu_em_ns, evento.instante_ns);
  ScopedLocalRef<jobject> java = android::android_view_KeyEvent_obtainAsCopy(env, tecla);
  if (java.get() == nullptr) return;
  env->CallVoidMethod(receptor, gJava.dispatchInputEvent, ++r.sequencia, java.get());
}

void TratarDaJanela(JNIEnv* env, Receptor& r, const host_evento& evento) {
  ScopedLocalRef<jobject> receptor(env, env->NewLocalRef(r.receptor));
  if (receptor.get() == nullptr) return;
  if (evento.tipo == HOST_EVENTO_TOQUE && evento.acao == AMOTION_EVENT_ACTION_MOVE) {
    if (r.lote == nullptr) {
      r.lote = NovoToque(evento);
    } else {
      const PointerCoords coordenadas = Coordenadas(evento);
      r.lote->addSample(evento.instante_ns, &coordenadas, r.lote->getId());
    }
    return;
  }
  EntregarLote(env, r, receptor.get());
  if (env->ExceptionCheck() || r.descartado) return;
  switch (evento.tipo) {
    case HOST_EVENTO_TOQUE:
      Entregar(env, r, receptor.get(), NovoToque(evento));
      break;
    case HOST_EVENTO_ROLAGEM:
      Entregar(env, r, receptor.get(), NovaRolagem(evento));
      break;
    case HOST_EVENTO_TECLA:
      EntregarTecla(env, r, receptor.get(), evento);
      break;
    case HOST_EVENTO_FOCO:
      if (evento.acao != 0) {
        gJanelas.com_foco = evento.canal;
      } else if (gJanelas.com_foco == evento.canal) {
        gJanelas.com_foco = 0;
      }
      env->CallVoidMethod(receptor.get(), gJava.onFocusEvent, evento.acao != 0);
      break;
    default:
      LOG_ALWAYS_FATAL("evento de janela do app de tipo desconhecido: %d", evento.tipo);
  }
}

Referencia ReceptorDoCanal(uint64_t canal) {
  const auto achado = gJanelas.receptores.find(canal);
  return achado == gJanelas.receptores.end() ? nullptr : achado->second;
}

// O que não é de uma janela do app: vai ao ouvinte, e o texto que ele devolve como teclas, à janela
// com o foco.
void TratarDoOuvinte(JNIEnv* env, const host_evento& evento) {
  ScopedLocalRef<jobjectArray> teclas(env, AvisarOuvinteDaJanela(env, evento));
  if (teclas.get() == nullptr || env->ExceptionCheck()) return;
  const Referencia r = ReceptorDoCanal(gJanelas.com_foco);
  if (r == nullptr) return;
  ScopedLocalRef<jobject> receptor(env, env->NewLocalRef(r->receptor));
  if (receptor.get() == nullptr) return;
  const jsize quantas = env->GetArrayLength(teclas.get());
  for (jsize i = 0; i < quantas && !r->descartado && !env->ExceptionCheck(); i++) {
    ScopedLocalRef<jobject> tecla(env, env->GetObjectArrayElement(teclas.get(), i));
    env->CallVoidMethod(receptor.get(), gJava.dispatchInputEvent, ++r->sequencia, tecla.get());
  }
}

// Trata o que há na fila da janela do hospedeiro, na ordem. Para numa exceção do app, que a fila de
// mensagens lança na thread de interface, como o NativeInputEventReceiver; o resto espera a volta
// seguinte.
void TratarFila(JNIEnv* env) {
  host_evento evento;
  while (!env->ExceptionCheck() && !gJanelas.receptores.empty() && host_eventos_tirar(&evento)) {
    if (evento.canal == 0) {
      TratarDoOuvinte(env, evento);
    } else if (const Referencia r = ReceptorDoCanal(evento.canal); r != nullptr) {
      TratarDaJanela(env, *r, evento);
    }
    host_evento_liberar(&evento);
  }
}

int32_t QuandoHaEvento(void*, int32_t, int32_t) {
  JNIEnv* env = AmbienteDaThread();
  TratarFila(env);
  // O aviso de um lote pode abrir ou fechar janelas: vale a lista de antes dele.
  const std::map<uint64_t, Referencia> receptores = gJanelas.receptores;
  for (const auto& [canal, r] : receptores) {
    if (env->ExceptionCheck()) break;
    if (r->descartado || r->lote == nullptr || r->lote_avisado) continue;
    ScopedLocalRef<jobject> receptor(env, env->NewLocalRef(r->receptor));
    if (receptor.get() == nullptr) continue;
    r->lote_avisado = true;
    env->CallVoidMethod(receptor.get(), gJava.onBatchedInputEventPending,
                        static_cast<jint>(AINPUT_SOURCE_TOUCHSCREEN));
  }
  return gJanelas.receptores.empty() ? 0 : kEntrada;
}

int32_t QuandoHaEventoNoCanal(void*, int32_t descritor, int32_t eventos) {
  LOG_ALWAYS_FATAL_IF(eventos & kEntrada,
                      "InputEventReceiver: evento de entrada no canal %d, mas o Runtime não "
                      "publica eventos em canal",
                      descritor);
  ALOGW_IF(eventos & (kErro | kDesligado), "InputEventReceiver: o canal %d foi fechado", descritor);
  return 0;
}

// Começa a receber os eventos do canal, observando a fila da janela do hospedeiro com o primeiro
// receptor. Todas as janelas do app são da thread de interface dele.
bool ReceberDoHospedeiro(JNIEnv* env, const Referencia& r) {
  if (gJanelas.fila == nullptr) {
    if (!ObservarNaFila(env, r->fila, host_eventos_descritor(), kEntrada, QuandoHaEvento,
                        nullptr)) {
      return false;
    }
    gJanelas.fila = env->NewGlobalRef(r->fila);
  } else if (!env->IsSameObject(gJanelas.fila, r->fila)) {
    return false;
  }
  gJanelas.receptores[host_canal_identificador(r->canal)] = r;
  return true;
}

void PararDeReceberDoHospedeiro(JNIEnv* env, const Referencia& r) {
  gJanelas.receptores.erase(host_canal_identificador(r->canal));
  if (gJanelas.receptores.empty() && gJanelas.fila != nullptr) {
    ObservarNaFila(env, gJanelas.fila, host_eventos_descritor(), 0, nullptr, nullptr);
    env->DeleteGlobalRef(gJanelas.fila);
    gJanelas.fila = nullptr;
  }
}

bool ComHospedeiro() {
  host_tela tela;
  return host_hospedeiro_tela(&tela);
}

void Liberar(JNIEnv* env, Referencia* referencia) {
  Receptor& r = **referencia;
  r.descartado = true;
  env->DeleteWeakGlobalRef(r.receptor);
  env->DeleteGlobalRef(r.fila);
  host_canal_destruir(r.canal);
  delete referencia;
}

jlong nativeInit(JNIEnv* env, jclass, jobject receptor_fraco, jobject canal_java, jobject fila) {
  const host_canal* canal = CanalNativo(env, canal_java);
  if (canal == nullptr) {
    jniThrowRuntimeException(env, "InputChannel is not initialized.");
    return 0;
  }
  int32_t erro = 0;
  host_canal* copia = host_canal_duplicar(canal, &erro);
  if (copia == nullptr) {
    jniThrowExceptionFmt(env, "java/lang/RuntimeException",
                         "Failed to initialize input event receiver: errno %d", erro);
    return 0;
  }
  ScopedLocalRef<jclass> referencia_java(env, env->FindClass("java/lang/ref/Reference"));
  jmethodID get = env->GetMethodID(referencia_java.get(), "get", "()Ljava/lang/Object;");
  ScopedLocalRef<jobject> receptor(env, env->CallObjectMethod(receptor_fraco, get));
  auto* r = new Referencia(std::make_shared<Receptor>());
  (*r)->receptor = env->NewWeakGlobalRef(receptor.get());
  (*r)->fila = env->NewGlobalRef(fila);
  (*r)->canal = copia;
  const bool observada = ComHospedeiro() ? ReceberDoHospedeiro(env, *r)
                                         : ObservarNaFila(env, fila, host_canal_descritor(copia),
                                                          kEntrada, QuandoHaEventoNoCanal, r);
  if (!observada) {
    Liberar(env, r);
    jniThrowRuntimeException(env, "Failed to initialize input event receiver: no message queue");
    return 0;
  }
  return reinterpret_cast<jlong>(r);
}

void nativeDispose(JNIEnv* env, jclass, jlong ptr) {
  auto* r = reinterpret_cast<Referencia*>(ptr);
  if (ComHospedeiro()) {
    PararDeReceberDoHospedeiro(env, *r);
  } else {
    ObservarNaFila(env, (*r)->fila, host_canal_descritor((*r)->canal), 0, nullptr, nullptr);
  }
  Liberar(env, r);
}

// O fim do tratamento de um evento. No Android a resposta volta ao InputDispatcher, que a espera
// para acusar o app que não responde; o hospedeiro não espera resposta.
void nativeFinishInputEvent(JNIEnv*, jclass, jlong, jint, jboolean) {}

jboolean nativeConsumeBatchedInputEvents(JNIEnv* env, jclass, jlong ptr, jlong) {
  const Referencia r = R(ptr);
  ScopedLocalRef<jobject> receptor(env, env->NewLocalRef(r->receptor));
  if (receptor.get() == nullptr) return JNI_FALSE;
  TratarFila(env);
  if (r->descartado || env->ExceptionCheck()) return JNI_FALSE;
  return EntregarLote(env, *r, receptor.get()) ? JNI_TRUE : JNI_FALSE;
}

const JNINativeMethod kMetodos[] = {
    {"nativeInit",
     "(Ljava/lang/ref/WeakReference;Landroid/view/InputChannel;Landroid/os/MessageQueue;)J",
     reinterpret_cast<void*>(nativeInit)},
    {"nativeDispose", "(J)V", reinterpret_cast<void*>(nativeDispose)},
    {"nativeFinishInputEvent", "(JIZ)V", reinterpret_cast<void*>(nativeFinishInputEvent)},
    {"nativeConsumeBatchedInputEvents", "(JJ)Z",
     reinterpret_cast<void*>(nativeConsumeBatchedInputEvents)},
};

}  // namespace

int RegistrarReceptorDeEntrada(JNIEnv* env) {
  if (jniRegisterNativeMethods(env, "android/view/InputEventReceiver", kMetodos, NELEM(kMetodos)) <
      0) {
    return JNI_ERR;
  }
  jclass receptor = env->FindClass("android/view/InputEventReceiver");
  if (receptor == nullptr) return JNI_ERR;
  gJava.dispatchInputEvent =
      env->GetMethodID(receptor, "dispatchInputEvent", "(ILandroid/view/InputEvent;)V");
  gJava.onFocusEvent = env->GetMethodID(receptor, "onFocusEvent", "(Z)V");
  gJava.onBatchedInputEventPending =
      env->GetMethodID(receptor, "onBatchedInputEventPending", "(I)V");
  return env->ExceptionCheck() ? JNI_ERR : 0;
}

}  // namespace apkruntime
