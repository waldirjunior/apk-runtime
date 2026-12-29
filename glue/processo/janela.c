// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O programa do APK Runtime.app (ADR 0049). Só acha o Runtime em vigor do usuário e lhe entrega o
// processo: a janela é a da libjanela dele. Assim, atualizar o Runtime atualiza a janela, e o .app
// não precisa ser trocado. Sem um Runtime em vigor que abra a janela, ou com a libjanela dele
// mudada, ela é a do que vem dentro do .app, que a janela então instala, se falta algum.

#include <CoreFoundation/CoreFoundation.h>
#include <Security/Security.h>
#include <dlfcn.h>
#include <host/painel.h>
#include <limits.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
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

// Acha o Runtime que vem dentro do .app, se este é um que o traz.
static bool AcharDoPrograma(char* caminho, size_t tamanho) {
  CFURLRef pasta = CFBundleCopyResourceURL(CFBundleGetMainBundle(), CFSTR("Runtime"), NULL, NULL);
  if (pasta == NULL) return false;
  const bool achou =
      CFURLGetFileSystemRepresentation(pasta, true, (UInt8*)caminho, (CFIndex)tamanho);
  CFRelease(pasta);
  return achou;
}

// Diz se o arquivo ainda é o que foi assinado. O dlopen só vê o começo dele: o resto é conferido
// página por página, quando é lido, e na primeira que mudou o macOS mata o processo.
static bool EstaInteira(const char* biblioteca) {
  CFURLRef lugar = CFURLCreateFromFileSystemRepresentation(NULL, (const UInt8*)biblioteca,
                                                           (CFIndex)strlen(biblioteca), false);
  if (lugar == NULL) return false;
  SecStaticCodeRef codigo = NULL;
  OSStatus estado = SecStaticCodeCreateWithPath(lugar, kSecCSDefaultFlags, &codigo);
  CFRelease(lugar);
  if (estado == errSecSuccess) {
    estado = SecStaticCodeCheckValidity(codigo, kSecCSDefaultFlags, NULL);
    CFRelease(codigo);
  }
  if (estado == errSecSuccess) return true;
  fprintf(stderr, "APK Runtime: %s falta ou não é mais a que foi assinada (%d)\n", biblioteca,
          (int)estado);
  return false;
}

static void* Carregar(const char* runtime) {
  char biblioteca[PATH_MAX + 64];
  snprintf(biblioteca, sizeof(biblioteca), "%s/system/lib64/libjanela.dylib", runtime);
  if (!EstaInteira(biblioteca)) return NULL;
  void* carregada = dlopen(biblioteca, RTLD_NOW | RTLD_LOCAL);
  if (carregada == NULL) fprintf(stderr, "APK Runtime: %s\n", dlerror());
  return carregada;
}

int main(int argc, char** argv) {
#ifndef JANELA_DE_TESTE
  // Só o programa que os testes compilam para eles recebe opções.
  (void)argv;
  if (argc > 1) return Falhar("o programa não recebe opções.");
#endif
  char erro[PATH_MAX + 512];
  const char* casa = getenv("HOME");
  if (casa == NULL || casa[0] != '/') {
    return Falhar("o macOS não disse qual é a pasta pessoal do usuário (HOME).");
  }
  char em_vigor[PATH_MAX];
  snprintf(em_vigor, sizeof(em_vigor), "%s/Library/Application Support/APK Runtime/Runtime/atual",
           casa);
  char espaco[PATH_MAX];
  const char* do_programa = AcharDoPrograma(espaco, sizeof(espaco)) ? espaco : NULL;
  void* carregada = Carregar(em_vigor);
  if (carregada == NULL && do_programa != NULL) carregada = Carregar(do_programa);
  if (carregada == NULL) {
    snprintf(erro, sizeof(erro), "o Runtime não está em %s ou está incompleto.", em_vigor);
    return Falhar(erro);
  }
#ifdef JANELA_DE_TESTE
  __typeof__(&janela_do_programa_no_teste) abrir = dlsym(carregada, "janela_do_programa_no_teste");
  if (abrir == NULL) return Falhar(dlerror());
  const int codigo = abrir(do_programa, argc - 1, (const char* const*)argv + 1, erro, sizeof(erro));
#else
  __typeof__(&janela_do_programa) abrir = dlsym(carregada, "janela_do_programa");
  if (abrir == NULL) return Falhar(dlerror());
  const int codigo = abrir(do_programa, erro, sizeof(erro));
#endif
  return codigo < 0 ? Falhar(erro) : 0;
}
