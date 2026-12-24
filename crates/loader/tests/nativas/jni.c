// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O lado do app nos testes da ponte JNI: o que recebeu do ART e o que chamou pelo JNIEnv.
#include <jni.h>
#include <stdarg.h>

// Um bit ligado por argumento que chegou diferente do que o teste mandou.
jlong Java_muitos(JNIEnv* env, jclass classe, jint a, jlong b, jobject c, jint d, jint e, jint f,
                  jboolean g, jbyte h, jshort i, jint j, jlong k, jchar l, jobject m, jdouble n0,
                  jdouble n1, jdouble n2, jdouble n3, jfloat n4, jfloat n5, jfloat n6, jfloat n7,
                  jfloat o, jdouble p, jboolean q) {
  jlong erros = 0;
  int posicao = 0;
#define CONFERIR(condicao) erros |= (jlong) !(condicao) << posicao++
  CONFERIR((*env)->GetVersion(env) == JNI_VERSION_1_6);
  CONFERIR(classe == (jclass)0x1111);
  CONFERIR(a == -1);
  CONFERIR(b == 0x123456789abcdefLL);
  CONFERIR(c == (jobject)0x2222);
  CONFERIR(d == 4 && e == 5 && f == 6);
  CONFERIR(g == JNI_TRUE);
  CONFERIR(h == -8);
  CONFERIR(i == -900);
  CONFERIR(j == -10);
  CONFERIR(k == -11);
  CONFERIR(l == 0xfffe);
  CONFERIR(m == (jobject)0x3333);
  CONFERIR(n0 == 0.5 && n1 == 1.5 && n2 == 2.5 && n3 == 3.5);
  CONFERIR(n4 == 4.5f && n5 == 5.5f && n6 == 6.5f && n7 == 7.5f);
  CONFERIR(o == 8.5f);
  CONFERIR(p == 9.5);
  CONFERIR(q == JNI_TRUE);
  return erros;
}

// @CriticalNative: sem JNIEnv nem classe.
jlong critica(jint a, jint b, jint c, jint d, jint e, jint f, jint g, jint h, jbyte i, jint j) {
  return a + b + c + d + e + f + g + h + 100 * i + 1000 * j;
}

jfloat devolve_float(JNIEnv* env, jclass classe, jfloat x) { return x * 2; }
jboolean devolve_boolean(JNIEnv* env, jclass classe, jint x) { return x > 0; }

// O ponteiro do método é o texto da descrição dele. Os argumentos passam dos registradores nas duas
// famílias.
#define METODO(retorno) ((jmethodID)(retorno "IJFDZBCSLDDDDDDDFJI"))
#define ARGUMENTOS                                                                      \
  -1, (jlong) - 2, 3.25f, 4.5, (jboolean)1, (jbyte) - 6, (jchar)0xfff9, (jshort) - 800, \
      (jobject)0x99, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.25f, (jlong)1 << 40, 18

#define TIPOS(X)            \
  X(jobject, Object, "L")   \
  X(jboolean, Boolean, "Z") \
  X(jbyte, Byte, "B")       \
  X(jchar, Char, "C")       \
  X(jshort, Short, "S")     \
  X(jint, Int, "I")         \
  X(jlong, Long, "J")       \
  X(jfloat, Float, "F")     \
  X(jdouble, Double, "D")

#define COM_LISTA(tipo, nome, retorno)                                                     \
  static tipo nome##_v(JNIEnv* env, jobject alvo, jmethodID metodo, ...) {                 \
    va_list lista;                                                                         \
    va_start(lista, metodo);                                                               \
    tipo valor = (*env)->Call##nome##MethodV(env, alvo, metodo, lista);                    \
    va_end(lista);                                                                         \
    return valor;                                                                          \
  }                                                                                        \
  static tipo nome##_nv(JNIEnv* env, jobject alvo, jclass classe, jmethodID metodo, ...) { \
    va_list lista;                                                                         \
    va_start(lista, metodo);                                                               \
    tipo valor = (*env)->CallNonvirtual##nome##MethodV(env, alvo, classe, metodo, lista);  \
    va_end(lista);                                                                         \
    return valor;                                                                          \
  }                                                                                        \
  static tipo nome##_ev(JNIEnv* env, jclass classe, jmethodID metodo, ...) {               \
    va_list lista;                                                                         \
    va_start(lista, metodo);                                                               \
    tipo valor = (*env)->CallStatic##nome##MethodV(env, classe, metodo, lista);            \
    va_end(lista);                                                                         \
    return valor;                                                                          \
  }
TIPOS(COM_LISTA)

static jobject novo_v(JNIEnv* env, jclass classe, jmethodID metodo, ...) {
  va_list lista;
  va_start(lista, metodo);
  jobject valor = (*env)->NewObjectV(env, classe, metodo, lista);
  va_end(lista);
  return valor;
}

// Chama cada função variádica e cada uma de va_list, e guarda o que voltou, como double.
void Java_chamar(JNIEnv* env, jobject alvo, jdouble* voltou) {
  jclass classe = (jclass)0x77;
#define CHAMAR(tipo, nome, retorno)                                                               \
  *voltou++ = (jdouble)(jlong)(*env)->Call##nome##Method(env, alvo, METODO(retorno), ARGUMENTOS); \
  *voltou++ = (jdouble)(jlong)nome##_v(env, alvo, METODO(retorno), ARGUMENTOS);                   \
  *voltou++ = (jdouble)(jlong)(*env)->CallNonvirtual##nome##Method(env, alvo, classe,             \
                                                                   METODO(retorno), ARGUMENTOS);  \
  *voltou++ = (jdouble)(jlong)nome##_nv(env, alvo, classe, METODO(retorno), ARGUMENTOS);          \
  *voltou++ =                                                                                     \
      (jdouble)(jlong)(*env)->CallStatic##nome##Method(env, classe, METODO(retorno), ARGUMENTOS); \
  *voltou++ = (jdouble)(jlong)nome##_ev(env, classe, METODO(retorno), ARGUMENTOS);
  TIPOS(CHAMAR)
  *voltou++ = (jdouble)(jlong)(*env)->NewObject(env, classe, METODO("V"), ARGUMENTOS);
  *voltou++ = (jdouble)(jlong)novo_v(env, classe, METODO("V"), ARGUMENTOS);
  (*env)->CallVoidMethod(env, alvo, METODO("V"), ARGUMENTOS);
  (*env)->CallNonvirtualVoidMethod(env, alvo, classe, METODO("V"), ARGUMENTOS);
  (*env)->CallStaticVoidMethod(env, classe, METODO("V"), ARGUMENTOS);
}

// Os inteiros pequenos vêm de um inteiro de 32 bits com lixo em cima: o compilador do Android não
// limpa o registrador antes da chamada.
void Java_campos(JNIEnv* env, jobject alvo, jint sujo) {
  jfieldID campo = (jfieldID)0x55;
  (*env)->SetBooleanField(env, alvo, campo, (jboolean)sujo);
  (*env)->SetByteField(env, alvo, campo, (jbyte)sujo);
  (*env)->SetCharField(env, alvo, campo, (jchar)sujo);
  (*env)->SetShortField(env, alvo, campo, (jshort)sujo);
  (*env)->SetStaticBooleanField(env, alvo, campo, (jboolean)sujo);
  (*env)->SetStaticByteField(env, alvo, campo, (jbyte)sujo);
  (*env)->SetStaticCharField(env, alvo, campo, (jchar)sujo);
  (*env)->SetStaticShortField(env, alvo, campo, (jshort)sujo);
  (*env)->ToReflectedMethod(env, alvo, (jmethodID)campo, (jboolean)sujo);
  (*env)->ToReflectedField(env, alvo, campo, (jboolean)sujo);
}

static JavaVM* maquina;
static JNIEnv* no_onload;

jint JNI_OnLoad(JavaVM* vm, void* reservado) {
  maquina = vm;
  if ((*vm)->GetEnv(vm, (void**)&no_onload, JNI_VERSION_1_6) != JNI_OK) return JNI_ERR;
  return (*no_onload)->GetVersion(no_onload);
}

// Um bit por conferência da JavaVM que falhou.
jint Java_maquina(JNIEnv* env, jclass classe) {
  JavaVM* vm = 0;
  JNIEnv* outro = 0;
  void* ferramentas = env;
  jint erros = 0;
  erros |= ((*env)->GetJavaVM(env, &vm) != JNI_OK || vm != maquina) << 0;
  erros |= (env != no_onload) << 1;
  erros |= ((*vm)->AttachCurrentThread(vm, &outro, 0) != JNI_OK || outro != env) << 2;
  outro = 0;
  erros |= ((*vm)->AttachCurrentThreadAsDaemon(vm, &outro, 0) != JNI_OK || outro != env) << 3;
  erros |= ((*vm)->GetEnv(vm, &ferramentas, 0x30010200) != JNI_EVERSION || ferramentas) << 4;
  erros |= ((*vm)->DetachCurrentThread(vm) != JNI_OK) << 5;
  outro = env;
  erros |= ((*vm)->GetEnv(vm, (void**)&outro, JNI_VERSION_1_6) != JNI_EDETACHED || outro) << 6;
  return erros;
}
