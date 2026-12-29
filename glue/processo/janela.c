// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O programa do APK Runtime.app (ADR 0049). Só acha o Runtime em vigor do usuário e lhe entrega o
// processo: a janela é a da libjanela dele. Assim, atualizar o Runtime atualiza a janela, e o .app
// não precisa ser trocado.

#include <CoreFoundation/CoreFoundation.h>
#include <dlfcn.h>
#include <host/painel.h>
#include <limits.h>
#include <pwd.h>
#include <stdio.h>
#include <stdlib.h>
#include <unistd.h>

// Diz na saída de erro por que a janela não abriu e, se foi o Finder ou o Dock que abriu o programa
// (o processo é filho do launchd), também num aviso.
static int Falhar(const char* motivo) {
  fprintf(stderr, "APK Runtime: %s\n", motivo);
  if (getppid() == 1) {
    CFStringRef texto = CFStringCreateWithCString(NULL, motivo, kCFStringEncodingUTF8);
    CFUserNotificationDisplayAlert(0, kCFUserNotificationStopAlertLevel, NULL, NULL, NULL,
                                   CFSTR("O APK Runtime não abriu"), texto, NULL, NULL, NULL, NULL);
  }
  return 1;
}

int main(int argc, char** argv) {
  char erro[PATH_MAX + 512];
  char runtime[PATH_MAX];
#ifdef JANELA_DE_TESTE
  // Só o programa que os testes compilam para eles recebe a pasta do Runtime e opções.
  if (argc < 2) return Falhar("falta a pasta do Runtime.");
  snprintf(runtime, sizeof(runtime), "%s", argv[1]);
#else
  (void)argv;
  if (argc > 1) return Falhar("o programa não recebe opções.");
  const char* casa = getenv("HOME");
  if (casa == NULL || casa[0] != '/') {
    const struct passwd* usuario = getpwuid(getuid());
    if (usuario == NULL) return Falhar("o macOS não disse qual é a pasta pessoal do usuário.");
    casa = usuario->pw_dir;
  }
  snprintf(runtime, sizeof(runtime), "%s/Library/Application Support/APK Runtime/Runtime/atual",
           casa);
#endif
  char biblioteca[PATH_MAX + 64];
  snprintf(biblioteca, sizeof(biblioteca), "%s/system/lib64/libjanela.dylib", runtime);
  void* carregada = dlopen(biblioteca, RTLD_NOW | RTLD_LOCAL);
  if (carregada == NULL) {
    fprintf(stderr, "APK Runtime: %s\n", dlerror());
    snprintf(erro, sizeof(erro), "o Runtime não está em %s ou está incompleto.", runtime);
    return Falhar(erro);
  }
#ifdef JANELA_DE_TESTE
  __typeof__(&janela_abrir_no_teste) abrir = dlsym(carregada, "janela_abrir_no_teste");
  if (abrir == NULL) return Falhar(dlerror());
  const int codigo = abrir(runtime, argc - 2, (const char* const*)argv + 2, erro, sizeof(erro));
#else
  __typeof__(&janela_abrir) abrir = dlsym(carregada, "janela_abrir");
  if (abrir == NULL) return Falhar(dlerror());
  const int codigo = abrir(runtime, erro, sizeof(erro));
#endif
  return codigo < 0 ? Falhar(erro) : 0;
}
