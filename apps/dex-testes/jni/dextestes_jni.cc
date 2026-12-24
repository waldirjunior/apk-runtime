// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Biblioteca nativa dos programas dextestes.Jni e dextestes.AbiJni. Compilada para o hospedeiro
// contra o jni.h do libnativehelper do AOSP, que é o cabeçalho que o ART usa.
#include <jni.h>
#include <pthread.h>

#include <algorithm>
#include <cstdarg>
#include <cstdint>
#include <cstring>
#include <vector>

namespace {

constexpr char kClasseJni[] = "dextestes/Jni";
constexpr char kClasseAbi[] = "dextestes/AbiJni";
constexpr char kAssinaturaDeCombina[] = "(DDDDDDDDIIIIIIBFZSDCJBILjava/lang/String;FZCJS)J";

// A mesma mistura de AbiJni.mistura: h = h * 31 + v, em 64 bits com volta.
class Mistura {
 public:
  Mistura& operator()(int64_t v) {
    h_ = h_ * 31 + static_cast<uint64_t>(v);
    return *this;
  }
  Mistura& operator()(jfloat f) {
    int32_t bits;
    std::memcpy(&bits, &f, sizeof(bits));
    return (*this)(static_cast<int64_t>(bits));
  }
  Mistura& operator()(jdouble d) {
    int64_t bits;
    std::memcpy(&bits, &d, sizeof(bits));
    return (*this)(bits);
  }
  jlong valor() const { return static_cast<jlong>(h_); }

 private:
  uint64_t h_ = 17;
};

int64_t Z(jboolean z) { return z ? 1 : 0; }
int64_t Tamanho(JNIEnv* env, jstring s) { return s == nullptr ? -1 : env->GetStringLength(s); }

jlong MisturaDeCombina(JNIEnv* env, jdouble d1, jdouble d2, jdouble d3, jdouble d4, jdouble d5,
                       jdouble d6, jdouble d7, jdouble d8, jint a1, jint a2, jint a3, jint a4,
                       jint a5, jint a6, jbyte b1, jfloat f1, jboolean z1, jshort s1, jdouble d9,
                       jchar c1, jlong j1, jbyte b2, jint i1, jstring o1, jfloat f2, jboolean z2,
                       jchar c2, jlong j2, jshort s2) {
  Mistura m;
  m(d1)(d2)(d3)(d4)(d5)(d6)(d7)(d8);
  m(int64_t{a1})(int64_t{a2})(int64_t{a3})(int64_t{a4})(int64_t{a5})(int64_t{a6});
  m(int64_t{b1})(f1)(Z(z1))(int64_t{s1})(d9)(int64_t{c1})(int64_t{j1})(int64_t{b2})(int64_t{i1});
  m(Tamanho(env, o1))(f2)(Z(z2))(int64_t{c2})(int64_t{j2})(int64_t{s2});
  return m.valor();
}

jlong Critico(jint a1, jint a2, jint a3, jint a4, jint a5, jint a6, jint a7, jint a8, jdouble d1,
              jdouble d2, jdouble d3, jdouble d4, jdouble d5, jdouble d6, jdouble d7, jdouble d8,
              jboolean z1, jbyte b1, jshort s1, jchar c1, jint i1, jfloat f1, jlong j1, jdouble d9,
              jboolean z2, jfloat f2, jshort s2) {
  Mistura m;
  m(int64_t{a1})(int64_t{a2})(int64_t{a3})(int64_t{a4})(int64_t{a5})(int64_t{a6})(int64_t{a7});
  m(int64_t{a8})(d1)(d2)(d3)(d4)(d5)(d6)(d7)(d8);
  m(Z(z1))(int64_t{b1})(int64_t{s1})(int64_t{c1})(int64_t{i1})(f1)(int64_t{j1})(d9)(Z(z2))(f2);
  m(int64_t{s2});
  return m.valor();
}

jbyte ByteCritico(jint x) { return static_cast<jbyte>(x); }
jchar CharCritico(jint x) { return static_cast<jchar>(x); }

// Na JVM do hospedeiro, @CriticalNative não vale: o nativo recebe o JNIEnv e a classe.
jlong CriticoNaJvm(JNIEnv*, jclass, jint a1, jint a2, jint a3, jint a4, jint a5, jint a6, jint a7,
                   jint a8, jdouble d1, jdouble d2, jdouble d3, jdouble d4, jdouble d5, jdouble d6,
                   jdouble d7, jdouble d8, jboolean z1, jbyte b1, jshort s1, jchar c1, jint i1,
                   jfloat f1, jlong j1, jdouble d9, jboolean z2, jfloat f2, jshort s2) {
  return Critico(a1, a2, a3, a4, a5, a6, a7, a8, d1, d2, d3, d4, d5, d6, d7, d8, z1, b1, s1, c1, i1,
                 f1, j1, d9, z2, f2, s2);
}
jbyte ByteCriticoNaJvm(JNIEnv*, jclass, jint x) { return ByteCritico(x); }
jchar CharCriticoNaJvm(JNIEnv*, jclass, jint x) { return CharCritico(x); }

jlong ChamarV(JNIEnv* env, jclass classe, jmethodID metodo, ...) {
  va_list argumentos;
  va_start(argumentos, metodo);
  const jlong resultado = env->CallStaticLongMethodV(classe, metodo, argumentos);
  va_end(argumentos);
  return resultado;
}

// Registra os nativos @CriticalNative de AbiJni na variante da VM: o ART tem
// dalvik.system.VMRuntime.
bool RegistrarAbi(JNIEnv* env) {
  jclass classe = env->FindClass(kClasseAbi);
  if (classe == nullptr) {
    return false;
  }
  jclass vm_runtime = env->FindClass("dalvik/system/VMRuntime");
  const bool art = vm_runtime != nullptr;
  env->ExceptionClear();
  const JNINativeMethod metodos[] = {
      {"critico", "(IIIIIIIIDDDDDDDDZBSCIFJDZFS)J",
       art ? reinterpret_cast<void*>(Critico) : reinterpret_cast<void*>(CriticoNaJvm)},
      {"umByteCritico", "(I)B",
       art ? reinterpret_cast<void*>(ByteCritico) : reinterpret_cast<void*>(ByteCriticoNaJvm)},
      {"umCharCritico", "(I)C",
       art ? reinterpret_cast<void*>(CharCritico) : reinterpret_cast<void*>(CharCriticoNaJvm)},
  };
  return env->RegisterNatives(classe, metodos, 3) == JNI_OK;
}
constexpr char kNomeDaThreadNativa[] = "nativa-d0";

jint Registrada(JNIEnv*, jclass, jint a) { return a + 1; }

struct ThreadNativa {
  JavaVM* vm;
  jclass classe;
  bool sucesso;
};

void* CorpoDaThreadNativa(void* dados) {
  auto* thread = static_cast<ThreadNativa*>(dados);
  JNIEnv* env = nullptr;
  JavaVMAttachArgs anexo{JNI_VERSION_1_6, kNomeDaThreadNativa, nullptr};
  if (thread->vm->AttachCurrentThread(&env, &anexo) != JNI_OK) {
    return nullptr;
  }
  jmethodID registra = env->GetStaticMethodID(thread->classe, "registraDaThreadNativa", "()V");
  if (registra != nullptr) {
    env->CallStaticVoidMethod(thread->classe, registra);
  }
  thread->sucesso = registra != nullptr && env->ExceptionCheck() == JNI_FALSE;
  env->ExceptionClear();
  thread->vm->DetachCurrentThread();
  return nullptr;
}

}  // namespace

extern "C" {

JNIEXPORT jint JNICALL Java_dextestes_Jni_soma(JNIEnv*, jclass, jint a, jint b) {
  return static_cast<jint>(static_cast<std::uint32_t>(a) + static_cast<std::uint32_t>(b));
}

JNIEXPORT jstring JNICALL Java_dextestes_Jni_inverte(JNIEnv* env, jclass, jstring texto) {
  const jsize tamanho = env->GetStringLength(texto);
  std::vector<jchar> unidades(static_cast<std::size_t>(tamanho));
  env->GetStringRegion(texto, 0, tamanho, unidades.data());
  std::reverse(unidades.begin(), unidades.end());
  return env->NewString(unidades.data(), tamanho);
}

JNIEXPORT jlong JNICALL Java_dextestes_Jni_somaDoVetor(JNIEnv* env, jclass, jintArray valores) {
  const jsize tamanho = env->GetArrayLength(valores);
  std::vector<jint> copia(static_cast<std::size_t>(tamanho));
  env->GetIntArrayRegion(valores, 0, tamanho, copia.data());
  jlong soma = 0;
  for (jint valor : copia) {
    soma += valor;
  }
  return soma;
}

JNIEXPORT jint JNICALL Java_dextestes_Jni_chamaDeVolta(JNIEnv* env, jclass classe, jint x) {
  jmethodID dobro = env->GetStaticMethodID(classe, "dobro", "(I)I");
  if (dobro == nullptr) {
    return 0;
  }
  return env->CallStaticIntMethod(classe, dobro, x) + 1;
}

JNIEXPORT void JNICALL Java_dextestes_Jni_lanca(JNIEnv* env, jclass, jstring mensagem) {
  jclass excecao = env->FindClass("java/lang/UnsupportedOperationException");
  if (excecao == nullptr) {
    return;
  }
  const char* texto = env->GetStringUTFChars(mensagem, nullptr);
  if (texto == nullptr) {
    return;
  }
  env->ThrowNew(excecao, texto);
  env->ReleaseStringUTFChars(mensagem, texto);
}

JNIEXPORT jstring JNICALL Java_dextestes_Jni_capturaExcecaoDeJava(JNIEnv* env, jclass classe) {
  jmethodID falha = env->GetStaticMethodID(classe, "falha", "()V");
  if (falha == nullptr) {
    return nullptr;
  }
  env->CallStaticVoidMethod(classe, falha);
  jthrowable lancada = env->ExceptionOccurred();
  if (lancada == nullptr) {
    return env->NewStringUTF("nenhuma");
  }
  env->ExceptionClear();
  jclass throwable = env->FindClass("java/lang/Throwable");
  if (throwable == nullptr) {
    return nullptr;
  }
  jmethodID mensagem = env->GetMethodID(throwable, "getMessage", "()Ljava/lang/String;");
  if (mensagem == nullptr) {
    return nullptr;
  }
  return static_cast<jstring>(env->CallObjectMethod(lancada, mensagem));
}

JNIEXPORT jobject JNICALL Java_dextestes_Jni_criaPonto(JNIEnv* env, jclass, jint x, jint y) {
  jclass ponto = env->FindClass("dextestes/Jni$Ponto");
  if (ponto == nullptr) {
    return nullptr;
  }
  jmethodID construtor = env->GetMethodID(ponto, "<init>", "(II)V");
  if (construtor == nullptr) {
    return nullptr;
  }
  return env->NewObject(ponto, construtor, x, y);
}

JNIEXPORT jboolean JNICALL Java_dextestes_Jni_versaoAoMenos16(JNIEnv* env, jclass) {
  return env->GetVersion() >= JNI_VERSION_1_6 ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jboolean JNICALL Java_dextestes_Jni_chamaDeOutraThread(JNIEnv* env, jclass classe) {
  ThreadNativa thread{nullptr, nullptr, false};
  if (env->GetJavaVM(&thread.vm) != JNI_OK) {
    return JNI_FALSE;
  }
  thread.classe = static_cast<jclass>(env->NewGlobalRef(classe));
  if (thread.classe == nullptr) {
    return JNI_FALSE;
  }
  pthread_t identificador;
  const bool criada = pthread_create(&identificador, nullptr, CorpoDaThreadNativa, &thread) == 0 &&
                      pthread_join(identificador, nullptr) == 0;
  env->DeleteGlobalRef(thread.classe);
  return criada && thread.sucesso ? JNI_TRUE : JNI_FALSE;
}

JNIEXPORT jint JNICALL Java_dextestes_Jni_leValor(JNIEnv* env, jobject instancia) {
  jclass classe = env->GetObjectClass(instancia);
  jfieldID valor = env->GetFieldID(classe, "valor", "I");
  if (valor == nullptr) {
    return 0;
  }
  return env->GetIntField(instancia, valor);
}

JNIEXPORT jint JNI_OnLoad(JavaVM* vm, void*) {
  JNIEnv* env = nullptr;
  if (vm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_6) != JNI_OK) {
    return JNI_ERR;
  }
  jclass classe = env->FindClass(kClasseJni);
  if (classe == nullptr) {
    return JNI_ERR;
  }
  const JNINativeMethod metodos[] = {{"registrada", "(I)I", reinterpret_cast<void*>(Registrada)}};
  if (env->RegisterNatives(classe, metodos, 1) != JNI_OK || !RegistrarAbi(env)) {
    return JNI_ERR;
  }
  return JNI_VERSION_1_6;
}

JNIEXPORT jlong JNICALL Java_dextestes_AbiJni_estatico(
    JNIEnv* env, jclass, jdouble d1, jdouble d2, jdouble d3, jdouble d4, jdouble d5, jdouble d6,
    jdouble d7, jdouble d8, jint a1, jint a2, jint a3, jint a4, jint a5, jint a6, jbyte b1,
    jfloat f1, jboolean z1, jshort s1, jdouble d9, jchar c1, jlong j1, jbyte b2, jint i1,
    jstring o1, jfloat f2, jboolean z2, jchar c2, jlong j2, jshort s2) {
  return MisturaDeCombina(env, d1, d2, d3, d4, d5, d6, d7, d8, a1, a2, a3, a4, a5, a6, b1, f1, z1,
                          s1, d9, c1, j1, b2, i1, o1, f2, z2, c2, j2, s2);
}

JNIEXPORT jlong JNICALL Java_dextestes_AbiJni_rapido(
    JNIEnv* env, jclass, jdouble d1, jdouble d2, jdouble d3, jdouble d4, jdouble d5, jdouble d6,
    jdouble d7, jdouble d8, jint a1, jint a2, jint a3, jint a4, jint a5, jint a6, jbyte b1,
    jfloat f1, jboolean z1, jshort s1, jdouble d9, jchar c1, jlong j1, jbyte b2, jint i1,
    jstring o1, jfloat f2, jboolean z2, jchar c2, jlong j2, jshort s2) {
  return MisturaDeCombina(env, d1, d2, d3, d4, d5, d6, d7, d8, a1, a2, a3, a4, a5, a6, b1, f1, z1,
                          s1, d9, c1, j1, b2, i1, o1, f2, z2, c2, j2, s2);
}

JNIEXPORT jlong JNICALL Java_dextestes_AbiJni_deInstancia(
    JNIEnv* env, jobject objeto, jlong j0, jint a1, jint a2, jint a3, jint a4, jint a5, jfloat f1,
    jfloat f2, jfloat f3, jfloat f4, jfloat f5, jfloat f6, jfloat f7, jfloat f8, jboolean z1,
    jdouble d1, jbyte b1, jlong j1, jchar c1, jstring o1, jshort s1, jfloat f9, jint i1) {
  jclass classe = env->GetObjectClass(objeto);
  jfieldID base = env->GetFieldID(classe, "base", "J");
  if (base == nullptr) {
    return 0;
  }
  Mistura m;
  m(int64_t{env->GetLongField(objeto, base)})(int64_t{j0});
  m(int64_t{a1})(int64_t{a2})(int64_t{a3})(int64_t{a4})(int64_t{a5});
  m(f1)(f2)(f3)(f4)(f5)(f6)(f7)(f8);
  m(Z(z1))(d1)(int64_t{b1})(int64_t{j1})(int64_t{c1})(Tamanho(env, o1))(int64_t{s1})(f9);
  m(int64_t{i1});
  return m.valor();
}

JNIEXPORT jbyte JNICALL Java_dextestes_AbiJni_umByte(JNIEnv*, jclass, jint x) {
  return static_cast<jbyte>(x);
}

JNIEXPORT jchar JNICALL Java_dextestes_AbiJni_umChar(JNIEnv*, jclass, jint x) {
  return static_cast<jchar>(x);
}

JNIEXPORT jshort JNICALL Java_dextestes_AbiJni_umShort(JNIEnv*, jclass, jint x) {
  return static_cast<jshort>(x);
}

JNIEXPORT jboolean JNICALL Java_dextestes_AbiJni_umBoolean(JNIEnv*, jclass, jint x) {
  return static_cast<jboolean>(x);
}

JNIEXPORT jlong JNICALL Java_dextestes_AbiJni_reenvia(
    JNIEnv* env, jclass classe, jint modo, jdouble d1, jdouble d2, jdouble d3, jdouble d4,
    jdouble d5, jdouble d6, jdouble d7, jdouble d8, jint a1, jint a2, jint a3, jint a4, jint a5,
    jint a6, jbyte b1, jfloat f1, jboolean z1, jshort s1, jdouble d9, jchar c1, jlong j1, jbyte b2,
    jint i1, jstring o1, jfloat f2, jboolean z2, jchar c2, jlong j2, jshort s2) {
  jmethodID combina = env->GetStaticMethodID(classe, "combina", kAssinaturaDeCombina);
  if (combina == nullptr) {
    return 0;
  }
  switch (modo) {
    case 0:
      return env->CallStaticLongMethod(classe, combina, d1, d2, d3, d4, d5, d6, d7, d8, a1, a2, a3,
                                       a4, a5, a6, b1, f1, z1, s1, d9, c1, j1, b2, i1, o1, f2, z2,
                                       c2, j2, s2);
    case 1: {
      jvalue v[29];
      v[0].d = d1;
      v[1].d = d2;
      v[2].d = d3;
      v[3].d = d4;
      v[4].d = d5;
      v[5].d = d6;
      v[6].d = d7;
      v[7].d = d8;
      v[8].i = a1;
      v[9].i = a2;
      v[10].i = a3;
      v[11].i = a4;
      v[12].i = a5;
      v[13].i = a6;
      v[14].b = b1;
      v[15].f = f1;
      v[16].z = z1;
      v[17].s = s1;
      v[18].d = d9;
      v[19].c = c1;
      v[20].j = j1;
      v[21].b = b2;
      v[22].i = i1;
      v[23].l = o1;
      v[24].f = f2;
      v[25].z = z2;
      v[26].c = c2;
      v[27].j = j2;
      v[28].s = s2;
      return env->CallStaticLongMethodA(classe, combina, v);
    }
    default:
      return ChamarV(env, classe, combina, d1, d2, d3, d4, d5, d6, d7, d8, a1, a2, a3, a4, a5, a6,
                     b1, f1, z1, s1, d9, c1, j1, b2, i1, o1, f2, z2, c2, j2, s2);
  }
}

JNIEXPORT jlong JNICALL Java_dextestes_AbiJni_pequenosDeJava(JNIEnv* env, jclass classe) {
  jmethodID b = env->GetStaticMethodID(classe, "byteDeJava", "()B");
  jmethodID c = env->GetStaticMethodID(classe, "charDeJava", "()C");
  jmethodID s = env->GetStaticMethodID(classe, "shortDeJava", "()S");
  jmethodID z = env->GetStaticMethodID(classe, "booleanDeJava", "()Z");
  if (b == nullptr || c == nullptr || s == nullptr || z == nullptr) {
    return 0;
  }
  Mistura m;
  m(int64_t{env->CallStaticByteMethod(classe, b)})(int64_t{env->CallStaticCharMethod(classe, c)});
  m(int64_t{env->CallStaticShortMethod(classe, s)})(Z(env->CallStaticBooleanMethod(classe, z)));
  return m.valor();
}

}  // extern "C"
