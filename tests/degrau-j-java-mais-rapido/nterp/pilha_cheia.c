// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

/* A parte nativa de PilhaCheia: uma thread criada fora do Java, e o caminho do Java ao C e de
 * volta. */

#include <jni.h>
#include <pthread.h>

typedef struct {
  JavaVM* vm;
  jobject tarefa;
} Pedido;

static void* rodar(void* argumento) {
  Pedido* pedido = argumento;
  JNIEnv* env;
  if ((*pedido->vm)->AttachCurrentThread(pedido->vm, (void*)&env, NULL) != JNI_OK) return NULL;
  jclass classe = (*env)->GetObjectClass(env, pedido->tarefa);
  (*env)->CallVoidMethod(env, pedido->tarefa, (*env)->GetMethodID(env, classe, "run", "()V"));
  (*pedido->vm)->DetachCurrentThread(pedido->vm);
  return NULL;
}

JNIEXPORT void JNICALL Java_j_PilhaCheia_rodarNumaThreadNativa(JNIEnv* env, jclass classe,
                                                               jobject tarefa, jlong pilha) {
  Pedido pedido = {.tarefa = (*env)->NewGlobalRef(env, tarefa)};
  (*env)->GetJavaVM(env, &pedido.vm);
  pthread_attr_t atributos;
  pthread_attr_init(&atributos);
  pthread_attr_setstacksize(&atributos, (size_t)pilha);
  pthread_t thread;
  if (pthread_create(&thread, &atributos, rodar, &pedido) == 0) pthread_join(thread, NULL);
  pthread_attr_destroy(&atributos);
  (*env)->DeleteGlobalRef(env, pedido.tarefa);
}

JNIEXPORT jint JNICALL Java_j_PilhaCheia_voltarAoJava(JNIEnv* env, jclass classe, jint fundo) {
  jmethodID metodo = (*env)->GetStaticMethodID(env, classe, "pelaJni", "(I)I");
  return (*env)->CallStaticIntMethod(env, classe, metodo, fundo + 1);
}
