// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// liblog, libandroid e libjnigraphics, e os registros de fim da biblioteca. Quem carrega faz o
// papel da cola de JNI: o log, um asset (ola.txt) e um bitmap de 2 por 3.

#include <android/asset_manager_jni.h>
#include <android/bitmap.h>
#include <android/log.h>
#include <android/native_window_jni.h>
#include <android/trace.h>
#include <errno.h>
#include <stdarg.h>
#include <string.h>

#include "casos.h"

int __cxa_atexit(void (*)(void*), void*, void*);
void __cxa_finalize(void*);
int __register_atfork(void (*)(void), void (*)(void), void (*)(void), void*);

// O JNIEnv que o loader dá ao app: as funções dele e, no segundo campo, o do ART.
static int gDoArt;
static struct {
  const void* funcoes;
  void* do_art;
} gAmbiente = {NULL, &gDoArt};
static JNIEnv* ambiente(void) { return (JNIEnv*)&gAmbiente; }

__attribute__((format(printf, 1, 2))) static int registrar(const char* formato, ...) {
  va_list lista;
  va_start(lista, formato);
  const int r = __android_log_vprint(ANDROID_LOG_DEBUG, "conformidade", formato, lista);
  va_end(lista);
  return r;
}

CASO(registro) {
  CONFERIR(__android_log_write(ANDROID_LOG_INFO, "conformidade", "direto") == 1);
  CONFERIR(__android_log_print(ANDROID_LOG_WARN, "conformidade", "%d %s", 5, "partes") == 1);
  CONFERIR(registrar("lista %.1f", 2.5) == 1);
  return NULL;
}

CASO(assets) {
  jobject java = (jobject)&gDoArt;
  AAssetManager* gerente = AAssetManager_fromJava(ambiente(), java);
  CONFERIR(gerente == (AAssetManager*)&gDoArt);
  CONFERIR(AAssetManager_open(gerente, "ausente.txt", AASSET_MODE_BUFFER) == NULL);
  AAsset* asset = AAssetManager_open(gerente, "ola.txt", AASSET_MODE_BUFFER);
  CONFERIR(asset != NULL && AAsset_getLength(asset) == 3);
  char t[8];
  CONFERIR(AAsset_read(asset, t, sizeof(t)) == 3 && memcmp(t, "ola", 3) == 0);
  CONFERIR(AAsset_read(asset, t, sizeof(t)) == 0);
  CONFERIR(memcmp(AAsset_getBuffer(asset), "ola", 3) == 0);
  AAsset_close(asset);
  return NULL;
}

CASO(bitmaps) {
  jobject java = (jobject)&gDoArt;
  AndroidBitmapInfo informacao = {0};
  CONFERIR(AndroidBitmap_getInfo(ambiente(), java, &informacao) == ANDROID_BITMAP_RESULT_SUCCESS);
  CONFERIR(informacao.width == 2 && informacao.height == 3 && informacao.stride == 8);
  CONFERIR(informacao.format == ANDROID_BITMAP_FORMAT_RGBA_8888);
  void* pixels = NULL;
  CONFERIR(AndroidBitmap_lockPixels(ambiente(), java, &pixels) == 0 && pixels != NULL);
  memset(pixels, 0xff, 24);
  CONFERIR(AndroidBitmap_unlockPixels(ambiente(), java) == 0);
  CONFERIR(AndroidBitmap_unlockPixels(ambiente(), java) < 0);
  return NULL;
}

// O Runtime não tem janela nativa para o app: as funções falham, com o motivo no log.
CASO(janelas) {
  CONFERIR(ANativeWindow_fromSurface(ambiente(), (jobject)&gDoArt) == NULL);
  ANativeWindow* janela = (ANativeWindow*)&gDoArt;
  ANativeWindow_Buffer bloco;
  ANativeWindow_release(janela);
  CONFERIR(ANativeWindow_getWidth(janela) < 0 && ANativeWindow_getHeight(janela) < 0);
  CONFERIR(ANativeWindow_getFormat(janela) < 0);
  CONFERIR(ANativeWindow_setBuffersGeometry(janela, 1, 1, WINDOW_FORMAT_RGBA_8888) < 0);
  CONFERIR(ANativeWindow_lock(janela, &bloco, NULL) < 0 && ANativeWindow_unlockAndPost(janela) < 0);
  return NULL;
}

CASO(rastreamento) {
  ATrace_beginSection("conformidade");
  ATrace_endSection();
  return NULL;
}

static char gOrdem[4];

static void anotar(void* letra) {
  const size_t n = strlen(gOrdem);
  gOrdem[n] = *(const char*)letra;
}

static void sem_efeito(void) {}

// Os registros de uma biblioteca rodam do último para o primeiro, uma vez, e só os dela.
CASO(registros_de_fim) {
  static int esta;
  static int outra;
  CONFERIR(__cxa_atexit(anotar, "a", &esta) == 0 && __cxa_atexit(anotar, "b", &esta) == 0);
  CONFERIR(__cxa_atexit(anotar, "c", &outra) == 0);
  __cxa_finalize(&esta);
  CONFERIR(strcmp(gOrdem, "ba") == 0);
  __cxa_finalize(&esta);
  __cxa_finalize(&outra);
  CONFERIR(strcmp(gOrdem, "bac") == 0);
  CONFERIR(__register_atfork(sem_efeito, sem_efeito, sem_efeito, &esta) == 0);
  return NULL;
}

const struct caso kAndroid[] = {
    {"android: registro", registro},
    {"android: assets", assets},
    {"android: bitmaps", bitmaps},
    {"android: janelas", janelas},
    {"android: rastreamento", rastreamento},
    {"android: registros de fim", registros_de_fim},
    {NULL, NULL},
};
