// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O executável do Lançador de um app (ADR 0027). Cada Lançador tem a sua cópia, assinada com o
// identificador do app: é ela que o macOS mostra no Dock e que o Keychain reconhece. Só lê, nos
// recursos do próprio pacote, onde estão o Runtime e a Instalação, e entrega o processo à
// biblioteca do Runtime; o que pode mudar de uma versão para outra fica lá.

#include <CoreFoundation/CoreFoundation.h>
#include <dlfcn.h>
#include <host/lancamento.h>
#include <limits.h>
#include <stdio.h>
#include <unistd.h>

// Diz na saída de erro por que o app não abriu e, se foi o Finder ou o Dock que abriu o Lançador
// (o processo é filho do launchd), também num aviso.
static int Falhar(const char* motivo) {
  fprintf(stderr, "lançador: %s\n", motivo);
  if (getppid() == 1) {
    CFStringRef texto = CFStringCreateWithCString(NULL, motivo, kCFStringEncodingUTF8);
    CFUserNotificationDisplayAlert(0, kCFUserNotificationStopAlertLevel, NULL, NULL, NULL,
                                   CFSTR("O app não abriu"), texto, NULL, NULL, NULL, NULL);
  }
  return 1;
}

// O abertura.plist dos recursos, um dicionário, ou nulo.
static CFDictionaryRef LerAbertura(void) {
  CFURLRef arquivo =
      CFBundleCopyResourceURL(CFBundleGetMainBundle(), CFSTR("abertura"), CFSTR("plist"), NULL);
  CFReadStreamRef leitura = arquivo != NULL ? CFReadStreamCreateWithFile(NULL, arquivo) : NULL;
  if (leitura == NULL || !CFReadStreamOpen(leitura)) return NULL;
  CFPropertyListRef lista = CFPropertyListCreateWithStream(NULL, leitura, 0, 0, NULL, NULL);
  return lista != NULL && CFGetTypeID(lista) == CFDictionaryGetTypeID() ? lista : NULL;
}

static int Caminho(CFDictionaryRef abertura, CFStringRef chave, char* destino, CFIndex tamanho) {
  CFTypeRef valor = abertura != NULL ? CFDictionaryGetValue(abertura, chave) : NULL;
  return valor != NULL && CFGetTypeID(valor) == CFStringGetTypeID() &&
         CFStringGetFileSystemRepresentation(valor, destino, tamanho);
}

int main(int argc, char** argv) {
  char runtime[PATH_MAX];
  char instalacao[PATH_MAX];
  CFDictionaryRef abertura = LerAbertura();
  if (!Caminho(abertura, CFSTR("runtime"), runtime, sizeof(runtime)) ||
      !Caminho(abertura, CFSTR("instalacao"), instalacao, sizeof(instalacao))) {
    return Falhar("este Lançador não diz onde estão o APK Runtime e o app.");
  }
  // Um caminho relativo seria procurado na pasta de quem abriu o Lançador.
  if (runtime[0] != '/') return Falhar("o caminho do APK Runtime neste Lançador não é absoluto.");
  char erro[PATH_MAX + 512];
  char biblioteca[PATH_MAX + 64];
  snprintf(biblioteca, sizeof(biblioteca), "%s/system/lib64/libhost.dylib", runtime);
  void* carregada = dlopen(biblioteca, RTLD_NOW | RTLD_GLOBAL);
  if (carregada == NULL) {
    fprintf(stderr, "lançador: %s\n", dlerror());
    snprintf(erro, sizeof(erro), "o APK Runtime não está em %s ou está incompleto.", runtime);
    return Falhar(erro);
  }
#ifdef LANCADOR_DE_TESTE
  // Só o Lançador que os testes compilam para eles recebe opções. O pacote não o leva.
  __typeof__(&host_lancamento_abrir_com_opcoes) abrir =
      dlsym(carregada, "host_lancamento_abrir_com_opcoes");
  if (abrir == NULL) return Falhar(dlerror());
  const int codigo =
      abrir(runtime, instalacao, argc - 1, (const char* const*)argv + 1, erro, sizeof(erro));
#else
  __typeof__(&host_lancamento_abrir) abrir = dlsym(carregada, "host_lancamento_abrir");
  if (abrir == NULL) return Falhar(dlerror());
  if (argc > 2) return Falhar("o Lançador só aceita o modo da janela.");
  const int codigo = abrir(runtime, instalacao, argc == 2 ? argv[1] : NULL, erro, sizeof(erro));
#endif
  return codigo < 0 ? Falhar(erro) : codigo;
}
