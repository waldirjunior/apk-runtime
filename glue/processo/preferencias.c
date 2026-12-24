// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// As preferências de idioma e de hora do Mac, para o processo de um app, que no sandbox (ADR 0029)
// não as alcança: o domínio em que o macOS as guarda também tem dados pessoais. O processo do app
// inicia este antes de se fechar no perfil e só recebe dele, pela saída padrão, uma linha por
// mudança:
//
//   pt-BR,en-US<tabulação>24
//
// Os idiomas preferidos, na ordem, com a região e, se a pessoa escolheu outro, o primeiro dia da
// semana (pt-BR-u-fw-mon, como o Android o guarda); e o formato da hora que ela escolheu, 24 ou 12,
// ou 0, o costume do idioma. PASTA é a das preferências do usuário. Termina quando a entrada padrão
// fecha, com o fim do processo do app.

#include <CoreFoundation/CoreFoundation.h>
#include <dispatch/dispatch.h>
#include <fcntl.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { kLinha = 1024 };

static char arquivo[PATH_MAX];

// O dicionário das preferências globais, ou nulo.
static CFDictionaryRef LerArquivo(void) {
  CFURLRef url = CFURLCreateFromFileSystemRepresentation(NULL, (const UInt8*)arquivo,
                                                         (CFIndex)strlen(arquivo), false);
  CFReadStreamRef leitura = CFReadStreamCreateWithFile(NULL, url);
  CFPropertyListRef lista = CFReadStreamOpen(leitura)
                                ? CFPropertyListCreateWithStream(NULL, leitura, 0, 0, NULL, NULL)
                                : NULL;
  CFRelease(leitura);
  CFRelease(url);
  if (lista != NULL && CFGetTypeID(lista) != CFDictionaryGetTypeID()) {
    CFRelease(lista);
    return NULL;
  }
  return lista;
}

static CFTypeRef Ler(CFDictionaryRef preferencias, CFStringRef chave, CFTypeID tipo) {
  CFTypeRef valor = CFDictionaryGetValue(preferencias, chave);
  return valor != NULL && CFGetTypeID(valor) == tipo ? valor : NULL;
}

static int Escolhido(CFDictionaryRef preferencias, CFStringRef chave) {
  CFBooleanRef valor = Ler(preferencias, chave, CFBooleanGetTypeID());
  return valor != NULL && CFBooleanGetValue(valor);
}

// O primeiro dia da semana que a pessoa escolheu, com o nome da extensão "fw", ou nulo.
static const char* PrimeiroDia(CFDictionaryRef preferencias) {
  static const char* const kDias[] = {"sun", "mon", "tue", "wed", "thu", "fri", "sat"};
  CFDictionaryRef valor = Ler(preferencias, CFSTR("AppleFirstWeekday"), CFDictionaryGetTypeID());
  if (valor == NULL) return NULL;
  int dia = 0;
  CFTypeRef numero = CFDictionaryGetValue(valor, CFSTR("gregorian"));
  if (numero != NULL && CFGetTypeID(numero) == CFNumberGetTypeID()) {
    CFNumberGetValue(numero, kCFNumberIntType, &dia);
  }
  return dia >= 1 && dia <= 7 ? kDias[dia - 1] : NULL;
}

// A região do Mac, para o idioma que não diz a dele.
static void Regiao(CFDictionaryRef preferencias, char* destino, CFIndex tamanho) {
  destino[0] = '\0';
  CFStringRef nome = Ler(preferencias, CFSTR("AppleLocale"), CFStringGetTypeID());
  if (nome == NULL) return;
  CFLocaleRef local = CFLocaleCreate(NULL, nome);
  CFStringRef regiao = CFLocaleGetValue(local, kCFLocaleCountryCode);
  if (regiao != NULL) CFStringGetCString(regiao, destino, tamanho, kCFStringEncodingUTF8);
  CFRelease(local);
}

static int TemRegiao(CFStringRef idioma) {
  CFStringRef nome = CFLocaleCreateCanonicalLocaleIdentifierFromString(NULL, idioma);
  CFLocaleRef local = CFLocaleCreate(NULL, nome);
  const int tem = CFLocaleGetValue(local, kCFLocaleCountryCode) != NULL;
  CFRelease(local);
  CFRelease(nome);
  return tem;
}

static void Escrever(void) {
  static char anterior[kLinha];
  CFDictionaryRef preferencias = LerArquivo();
  if (preferencias == NULL) {
    // Quem nunca mudou nada pode não ter o arquivo, e quem espera a primeira linha precisa dela.
    preferencias = CFDictionaryCreate(NULL, NULL, NULL, 0, NULL, NULL);
  }
  char regiao[16];
  Regiao(preferencias, regiao, sizeof(regiao));
  const char* dia = PrimeiroDia(preferencias);
  char linha[kLinha] = "";
  CFArrayRef idiomas = Ler(preferencias, CFSTR("AppleLanguages"), CFArrayGetTypeID());
  const CFIndex quantos = idiomas != NULL ? CFArrayGetCount(idiomas) : 0;
  for (CFIndex i = 0; i < quantos; i++) {
    CFStringRef idioma = CFArrayGetValueAtIndex(idiomas, i);
    char nome[64];
    if (CFGetTypeID(idioma) != CFStringGetTypeID() ||
        !CFStringGetCString(idioma, nome, sizeof(nome), kCFStringEncodingUTF8)) {
      continue;
    }
    char item[128];
    const int com_regiao = regiao[0] == '\0' || TemRegiao(idioma);
    snprintf(item, sizeof(item), "%s%s%s%s%s%s", linha[0] != '\0' ? "," : "", nome,
             com_regiao ? "" : "-", com_regiao ? "" : regiao, dia != NULL ? "-u-fw-" : "",
             dia != NULL ? dia : "");
    if (strlen(linha) + strlen(item) + sizeof("\t24\n") > sizeof(linha)) break;
    strlcat(linha, item, sizeof(linha));
  }
  strlcat(linha,
          Escolhido(preferencias, CFSTR("AppleICUForce24HourTime"))   ? "\t24\n"
          : Escolhido(preferencias, CFSTR("AppleICUForce12HourTime")) ? "\t12\n"
                                                                      : "\t0\n",
          sizeof(linha));
  CFRelease(preferencias);
  if (strcmp(linha, anterior) == 0) return;
  strlcpy(anterior, linha, sizeof(anterior));
  if (fputs(linha, stdout) == EOF || fflush(stdout) == EOF) exit(0);
}

int main(int argc, char** argv) {
  if (argc != 2) {
    fprintf(stderr, "uso: preferencias-do-mac PASTA\n");
    return 2;
  }
  dispatch_queue_t fila = dispatch_get_main_queue();
  dispatch_source_t entrada = dispatch_source_create(DISPATCH_SOURCE_TYPE_READ, 0, 0, fila);
  dispatch_source_set_event_handler(entrada, ^{
    exit(0);
  });
  dispatch_resume(entrada);
  snprintf(arquivo, sizeof(arquivo), "%s/.GlobalPreferences.plist", argv[1]);
  // O macOS troca o arquivo por outro a cada mudança, e por isso o que se vigia é a
  // pasta.
  const int pasta = open(argv[1], O_EVTONLY | O_CLOEXEC);
  if (pasta >= 0) {
    dispatch_source_t mudancas = dispatch_source_create(
        DISPATCH_SOURCE_TYPE_VNODE, (uintptr_t)pasta, DISPATCH_VNODE_WRITE, fila);
    dispatch_source_set_event_handler(mudancas, ^{
      Escrever();
    });
    dispatch_resume(mudancas);
  }
  Escrever();
  dispatch_main();
}
