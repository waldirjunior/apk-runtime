// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O processo do app com o hospedeiro de janela (Degrau 1; ADR 0014), numa biblioteca que o
// executável processo-do-app e a abertura pelo Lançador (ADR 0027) carregam. O AppKit exige a
// thread principal do processo para a janela e os eventos; a VM roda noutra thread, que vira a
// thread de interface do Android (o ActivityThread.main prepara nela o Looper principal). Inicia o
// hospedeiro na thread principal, cria a VM e chama o main(String[]) da classe numa thread com
// pilha de 8 MiB (a padrão de uma thread nova no macOS, 512 KiB, é pouca para o interpretador), e
// entrega a thread principal ao laço do hospedeiro, que não volta. O processo termina quando o
// main volta (com o código dele), por System.exit, ou pelo hospedeiro (a janela fechada).
//
//   processo-do-app --janela|--janela-de-teste|--sem-janela [opções da VM] Classe [argumentos]
//
// As opções da VM e a classe são as do dalvikvm. Sem janela, o hospedeiro dá a tela e os buffers
// em memória comum, para os testes.

#include "processo_do_app.h"

#include <host/hospedeiro.h>
#include <jni.h>
#include <nativehelper/JniInvocation.h>
#include <nativehelper/ScopedLocalRef.h>
#include <nativehelper/toStringArray.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#include <algorithm>
#include <memory>
#include <string>
#include <vector>

namespace {

constexpr size_t kPilhaDaVm = 8 * 1024 * 1024;

struct Argumentos {
  std::vector<char*> opcoes;
  char** classe_e_argumentos;
};

[[noreturn]] void Terminar(int codigo) {
  fflush(stdout);
  fflush(stderr);
  // Sem destrutores estáticos: threads da VM ainda podem acordar, como no dalvikvm.
  host_processo_sair(codigo);
}

int ChamarMain(JNIEnv* env, char** classe_e_argumentos) {
  ScopedLocalRef<jobjectArray> argumentos(env, toStringArray(env, classe_e_argumentos + 1));
  if (argumentos.get() == nullptr) {
    env->ExceptionDescribe();
    return EXIT_FAILURE;
  }
  std::string nome(classe_e_argumentos[0]);
  std::replace(nome.begin(), nome.end(), '.', '/');
  ScopedLocalRef<jclass> classe(env, env->FindClass(nome.c_str()));
  if (classe.get() == nullptr) {
    fprintf(stderr, "processo-do-app: classe %s não encontrada\n", nome.c_str());
    env->ExceptionDescribe();
    return EXIT_FAILURE;
  }
  jmethodID principal = env->GetStaticMethodID(classe.get(), "main", "([Ljava/lang/String;)V");
  if (principal == nullptr) {
    fprintf(stderr, "processo-do-app: %s sem main(String[]) estático\n", nome.c_str());
    env->ExceptionDescribe();
    return EXIT_FAILURE;
  }
  env->CallStaticVoidMethod(classe.get(), principal, argumentos.get());
  return env->ExceptionCheck() ? EXIT_FAILURE : EXIT_SUCCESS;
}

void* RodarVm(void* contexto) {
  std::unique_ptr<Argumentos> argumentos(static_cast<Argumentos*>(contexto));
  std::vector<JavaVMOption> opcoes(argumentos->opcoes.size());
  for (size_t i = 0; i < opcoes.size(); i++) opcoes[i].optionString = argumentos->opcoes[i];
  // O que System.exit chama no lugar do _exit do ART.
  char fim[] = "exit";
  opcoes.push_back({fim, reinterpret_cast<void*>(host_processo_sair)});
  JniInvocation invocacao;
  if (!invocacao.Init(nullptr)) {
    fprintf(stderr, "processo-do-app: a API de invocação de JNI do libart não carregou\n");
    Terminar(EXIT_FAILURE);
  }
  JavaVMInitArgs inicio = {};
  inicio.version = JNI_VERSION_1_6;
  inicio.options = opcoes.data();
  inicio.nOptions = static_cast<jint>(opcoes.size());
  inicio.ignoreUnrecognized = JNI_FALSE;
  JavaVM* vm = nullptr;
  JNIEnv* env = nullptr;
  if (JNI_CreateJavaVM(&vm, &env, &inicio) != JNI_OK) {
    fprintf(stderr, "processo-do-app: a VM não iniciou\n");
    Terminar(EXIT_FAILURE);
  }
  int codigo = ChamarMain(env, argumentos->classe_e_argumentos);
  if (vm->DetachCurrentThread() != JNI_OK) {
    fprintf(stderr, "processo-do-app: a thread da VM não se desligou\n");
    codigo = EXIT_FAILURE;
  }
  if (vm->DestroyJavaVM() != JNI_OK) {
    fprintf(stderr, "processo-do-app: a VM não terminou limpa\n");
    codigo = EXIT_FAILURE;
  }
  Terminar(codigo);
}

int Modo(const char* opcao) {
  if (strcmp(opcao, "--janela") == 0) return HOST_MODO_JANELA;
  if (strcmp(opcao, "--janela-de-teste") == 0) return HOST_MODO_JANELA_DE_TESTE;
  if (strcmp(opcao, "--sem-janela") == 0) return HOST_MODO_SEM_JANELA;
  return -1;
}

}  // namespace

int apkruntime_processo_do_app(int argc, char** argv) {
  setvbuf(stdout, nullptr, _IONBF, 0);
  const int modo = argc > 1 ? Modo(argv[1]) : -1;
  if (modo < 0) {
    fprintf(stderr,
            "uso: processo-do-app --janela|--janela-de-teste|--sem-janela [opções da VM] Classe "
            "[argumentos]\n");
    return 2;
  }
  auto argumentos = std::make_unique<Argumentos>();
  int i = 2;
  for (bool valor_pendente = false; i < argc && (argv[i][0] == '-' || valor_pendente); i++) {
    argumentos->opcoes.push_back(argv[i]);
    valor_pendente = strcmp(argv[i], "-cp") == 0 || strcmp(argv[i], "-classpath") == 0;
  }
  if (i == argc) {
    fprintf(stderr, "processo-do-app: falta a classe com o main\n");
    return 2;
  }
  argumentos->classe_e_argumentos = argv + i;
  char erro[512];
  if (host_hospedeiro_iniciar(modo, erro, sizeof(erro)) != 0) {
    fprintf(stderr, "processo-do-app: %s\n", erro);
    return 2;
  }
  pthread_attr_t atributos;
  pthread_attr_init(&atributos);
  pthread_attr_setstacksize(&atributos, kPilhaDaVm);
  pthread_t vm;
  const int criada = pthread_create(&vm, &atributos, RodarVm, argumentos.release());
  pthread_attr_destroy(&atributos);
  if (criada != 0) {
    fprintf(stderr, "processo-do-app: a thread da VM não foi criada: %s\n", strerror(criada));
    return 2;
  }
  host_hospedeiro_executar();
}
