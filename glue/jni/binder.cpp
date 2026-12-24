// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Nativos de android.os.Binder sem o driver de binder (ADR 0010): todo objeto binder está no
// próprio processo, e a identidade de chamada é a do processo, salvo o que o próprio código Java
// troca com clearCallingIdentity e restoreCallingIdentity. O estado de chamada (identidade,
// política de StrictMode, fonte de trabalho) é por thread, como o IPCThreadState do libbinder.

#include <host/binder.h>
#include <nativehelper/JNIHelp.h>

#include <atomic>

#include "cola.h"

namespace apkruntime {
namespace {

// Uma referência de Parcel a um objeto binder: referência global ao objeto Java e contagem de
// quantos Parcel a guardam.
struct ReferenciaJava {
  jobject objeto;
  std::atomic<int32_t> usos;
};

void Reter(uint64_t referencia) {
  reinterpret_cast<ReferenciaJava*>(referencia)->usos.fetch_add(1, std::memory_order_relaxed);
}

void Liberar(uint64_t referencia) {
  auto* r = reinterpret_cast<ReferenciaJava*>(referencia);
  if (r->usos.fetch_sub(1, std::memory_order_acq_rel) == 1) {
    AmbienteDaThread()->DeleteGlobalRef(r->objeto);
    delete r;
  }
}

constexpr int64_t kIdentidadeExplicita = int64_t{1} << 30;
// Como no IPCThreadState: sem fonte de trabalho definida.
constexpr int32_t kFonteDeTrabalhoIndefinida = -1;

struct EstadoDeChamada {
  int32_t uid = host_processo_uid();
  int32_t pid = host_processo_pid();
  bool identidade_explicita = false;
  int32_t politica_de_strict_mode = 0;
  int32_t fonte_de_trabalho = kFonteDeTrabalhoIndefinida;
  bool propagar_fonte_de_trabalho = false;
};

EstadoDeChamada& Estado() {
  thread_local EstadoDeChamada estado;
  return estado;
}

int64_t TokenDeIdentidade(const EstadoDeChamada& e) {
  int64_t token = (static_cast<int64_t>(e.uid) << 32) | static_cast<uint32_t>(e.pid);
  return e.identidade_explicita ? token | kIdentidadeExplicita : token;
}

jint Binder_getCallingPid() { return Estado().pid; }

jint Binder_getCallingUid() { return Estado().uid; }

jboolean Binder_isDirectlyHandlingTransactionNative() {
  // Chamada de serviço dentro do processo é chamada de método Java, nunca transação de binder.
  return JNI_FALSE;
}

jlong Binder_clearCallingIdentity() {
  EstadoDeChamada& e = Estado();
  int64_t token = TokenDeIdentidade(e);
  e.uid = host_processo_uid();
  e.pid = host_processo_pid();
  e.identidade_explicita = true;
  return token;
}

jboolean Binder_hasExplicitIdentity() {
  return Estado().identidade_explicita ? JNI_TRUE : JNI_FALSE;
}

void Binder_restoreCallingIdentity(jlong token) {
  EstadoDeChamada& e = Estado();
  e.uid = static_cast<int32_t>(token >> 32);
  e.pid = static_cast<int32_t>(token & 0xffffffff & ~kIdentidadeExplicita);
  e.identidade_explicita = (token & kIdentidadeExplicita) != 0;
}

void Binder_setThreadStrictModePolicy(jint politica) {
  Estado().politica_de_strict_mode = politica;
}

jint Binder_getThreadStrictModePolicy() { return Estado().politica_de_strict_mode; }

int64_t TokenDeFonteDeTrabalho(const EstadoDeChamada& e) {
  return (static_cast<int64_t>(e.propagar_fonte_de_trabalho) << 32) |
         static_cast<uint32_t>(e.fonte_de_trabalho);
}

jlong Binder_setCallingWorkSourceUid(jint uid) {
  EstadoDeChamada& e = Estado();
  int64_t token = TokenDeFonteDeTrabalho(e);
  e.fonte_de_trabalho = uid;
  e.propagar_fonte_de_trabalho = true;
  return token;
}

jint Binder_getCallingWorkSourceUid() { return Estado().fonte_de_trabalho; }

jlong Binder_clearCallingWorkSource() {
  EstadoDeChamada& e = Estado();
  int64_t token = TokenDeFonteDeTrabalho(e);
  e.fonte_de_trabalho = kFonteDeTrabalhoIndefinida;
  e.propagar_fonte_de_trabalho = false;
  return token;
}

void Binder_restoreCallingWorkSource(jlong token) {
  EstadoDeChamada& e = Estado();
  e.fonte_de_trabalho = static_cast<int32_t>(token);
  e.propagar_fonte_de_trabalho = ((token >> 32) & 1) != 0;
}

void Binder_flushPendingCommands(JNIEnv*, jclass) {
  // Sem driver de binder não há comando pendente para enviar.
}

// O objeto nativo de cada android.os.Binder. Sem driver, não há BBinder a criar: o objeto só marca
// que o Binder Java tem par nativo, para o registro de alocações nativas do Java.
struct ParNativo {};

void DestruirParNativo(ParNativo* par) { delete par; }

// Uma interface estável, como a do cofre de chaves, se declara compatível com processos de outra
// versão do sistema. Aqui os dois lados estão no mesmo processo.
void Binder_markVintfStability(JNIEnv*, jobject) {}

jlong Binder_getNativeBBinderHolder(JNIEnv*, jclass) {
  return reinterpret_cast<jlong>(new ParNativo());
}

jlong Binder_getNativeFinalizer(JNIEnv*, jclass) {
  return reinterpret_cast<jlong>(&DestruirParNativo);
}

const JNINativeMethod kMetodos[] = {
    // @CriticalNative
    {"getCallingPid", "()I", reinterpret_cast<void*>(Binder_getCallingPid)},
    // @CriticalNative
    {"getCallingUid", "()I", reinterpret_cast<void*>(Binder_getCallingUid)},
    // @CriticalNative
    {"isDirectlyHandlingTransactionNative", "()Z",
     reinterpret_cast<void*>(Binder_isDirectlyHandlingTransactionNative)},
    // @CriticalNative
    {"clearCallingIdentity", "()J", reinterpret_cast<void*>(Binder_clearCallingIdentity)},
    // @CriticalNative
    {"hasExplicitIdentity", "()Z", reinterpret_cast<void*>(Binder_hasExplicitIdentity)},
    // @CriticalNative
    {"restoreCallingIdentity", "(J)V", reinterpret_cast<void*>(Binder_restoreCallingIdentity)},
    // @CriticalNative
    {"setThreadStrictModePolicy", "(I)V",
     reinterpret_cast<void*>(Binder_setThreadStrictModePolicy)},
    // @CriticalNative
    {"getThreadStrictModePolicy", "()I", reinterpret_cast<void*>(Binder_getThreadStrictModePolicy)},
    // @CriticalNative
    {"setCallingWorkSourceUid", "(I)J", reinterpret_cast<void*>(Binder_setCallingWorkSourceUid)},
    // @CriticalNative
    {"getCallingWorkSourceUid", "()I", reinterpret_cast<void*>(Binder_getCallingWorkSourceUid)},
    // @CriticalNative
    {"clearCallingWorkSource", "()J", reinterpret_cast<void*>(Binder_clearCallingWorkSource)},
    // @CriticalNative
    {"restoreCallingWorkSource", "(J)V", reinterpret_cast<void*>(Binder_restoreCallingWorkSource)},
    {"flushPendingCommands", "()V", reinterpret_cast<void*>(Binder_flushPendingCommands)},
    {"markVintfStability", "()V", reinterpret_cast<void*>(Binder_markVintfStability)},
    {"getNativeBBinderHolder", "()J", reinterpret_cast<void*>(Binder_getNativeBBinderHolder)},
    {"getNativeFinalizer", "()J", reinterpret_cast<void*>(Binder_getNativeFinalizer)},
};

}  // namespace

void LiberarReferenciaDeBinder(uint64_t referencia) { Liberar(referencia); }

int32_t PoliticaDeStrictMode() { return Estado().politica_de_strict_mode; }

void DefinirPoliticaDeStrictMode(int32_t politica) { Estado().politica_de_strict_mode = politica; }

int32_t FonteDeTrabalhoAPropagar() {
  const EstadoDeChamada& e = Estado();
  return e.propagar_fonte_de_trabalho ? e.fonte_de_trabalho : kFonteDeTrabalhoIndefinida;
}

void DefinirFonteDeTrabalhoRecebida(int32_t uid) {
  EstadoDeChamada& e = Estado();
  e.fonte_de_trabalho = uid;
  e.propagar_fonte_de_trabalho = false;
}

uint64_t ReferenciaDeBinder(JNIEnv* env, jobject binder) {
  return reinterpret_cast<uint64_t>(new ReferenciaJava{env->NewGlobalRef(binder), 1});
}

jobject ObjetoDeBinder(JNIEnv* env, uint64_t referencia) {
  return env->NewLocalRef(reinterpret_cast<ReferenciaJava*>(referencia)->objeto);
}

int RegistrarBinder(JNIEnv* env) {
  host_parcel_definir_operacoes_de_binder(Reter, Liberar);
  return jniRegisterNativeMethods(env, "android/os/Binder", kMetodos, NELEM(kMetodos));
}

}  // namespace apkruntime
