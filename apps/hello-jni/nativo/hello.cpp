// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// libhello.so: as capacidades nativas que o Degrau 2 pede, uma função por capacidade. Cada função
// que confere algo devolve "ok" ou o que falhou. Só usa funções do Android que o Orca Mobile também
// importa (tests/degrau-2-biblioteca-nativa/simbolos-do-orca-mobile.txt).
#include <android/asset_manager.h>
#include <android/asset_manager_jni.h>
#include <android/bitmap.h>
#include <android/log.h>
#include <dirent.h>
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <jni.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

#include <atomic>
#include <condition_variable>
#include <cstdio>
#include <cstring>
#include <mutex>
#include <set>
#include <sstream>
#include <stdexcept>
#include <string>
#include <thread>
#include <vector>

#include "hello2.h"

namespace {

constexpr const char* kTag = "HelloJni";
const std::string kOk = "ok";

JavaVM* maquina = nullptr;

jstring paraJava(JNIEnv* env, const std::string& texto) { return env->NewStringUTF(texto.c_str()); }

std::string deJava(JNIEnv* env, jstring texto) {
  const char* bytes = env->GetStringUTFChars(texto, nullptr);
  std::string copia(bytes);
  env->ReleaseStringUTFChars(texto, bytes);
  return copia;
}

template <typename T>
std::string esperar(const char* o_que, const T& esperado, const T& obtido) {
  if (esperado == obtido) return kOk;
  std::ostringstream texto;
  texto << o_que << ": esperado " << esperado << ", veio " << obtido;
  return texto.str();
}

// Devolve da função a primeira conferência que falhou.
#define CONFERIR(expressao)                                \
  do {                                                     \
    const std::string resultado = (expressao);             \
    if (resultado != kOk) return paraJava(env, resultado); \
  } while (false)

std::string erroDoSistema(const char* o_que) { return std::string(o_que) + ": " + strerror(errno); }

}  // namespace

extern "C" {

JNIEXPORT jstring JNICALL Java_apkruntime_hellojni_Nativo_saudacao(JNIEnv* env, jobject,
                                                                   jstring nome) {
  const jchar* letras = env->GetStringChars(nome, nullptr);
  std::u16string texto = u"Olá, ";
  texto.append(reinterpret_cast<const char16_t*>(letras), env->GetStringLength(nome));
  texto += u"!";
  env->ReleaseStringChars(nome, letras);
  return env->NewString(reinterpret_cast<const jchar*>(texto.data()),
                        static_cast<jsize>(texto.size()));
}

JNIEXPORT jlong JNICALL Java_apkruntime_hellojni_Nativo_dobro(JNIEnv*, jobject, jlong numero) {
  return numero * 2;
}

JNIEXPORT jstring JNICALL Java_apkruntime_hellojni_Nativo_chamarJava(JNIEnv* env, jobject,
                                                                     jobject alvo) {
  jclass classe = env->GetObjectClass(alvo);
  jmethodID juntar =
      env->GetMethodID(classe, "juntar", "(IJFDZBCSLjava/lang/String;ID)Ljava/lang/String;");
  jstring texto = paraJava(env, "i");
  const std::string esperado = "java: 1 -2 3.5 4.25 true -6 g -800 i 10 11.125";
  // Pelos métodos de C++, que passam uma va_list, e pela tabela de C, que é variádica.
  auto* da_lista = static_cast<jstring>(env->CallObjectMethod(alvo, juntar, 1, jlong{-2}, 3.5f,
                                                              4.25, JNI_TRUE, jbyte{-6}, jchar{'g'},
                                                              jshort{-800}, texto, 10, 11.125));
  CONFERIR(esperar("juntar", esperado, deJava(env, da_lista)));
  auto* variadica = static_cast<jstring>(
      env->functions->CallObjectMethod(env, alvo, juntar, 1, jlong{-2}, 3.5f, 4.25, JNI_TRUE,
                                       jbyte{-6}, jchar{'g'}, jshort{-800}, texto, 10, 11.125));
  CONFERIR(esperar("juntar variádica", esperado, deJava(env, variadica)));

  jmethodID media = env->GetStaticMethodID(classe, "media", "(DFI)D");
  CONFERIR(esperar("media", 2.0, env->CallStaticDoubleMethod(classe, media, 1.5, 0.5f, 4)));

  jmethodID construtor = env->GetMethodID(classe, "<init>", "(Ljava/lang/String;)V");
  jobject novo = env->NewObject(classe, construtor, paraJava(env, "novo:"));
  auto* do_novo =
      static_cast<jstring>(env->CallObjectMethod(novo, juntar, 0, jlong{0}, 0.0f, 0.0, JNI_FALSE,
                                                 jbyte{0}, jchar{'-'}, jshort{0}, texto, 0, 0.5));
  CONFERIR(esperar("NewObject", std::string("novo: 0 0 0.0 0.0 false 0 - 0 i 0 0.5"),
                   deJava(env, do_novo)));

  env->CallVoidMethod(alvo, env->GetMethodID(classe, "falhar", "()V"));
  jthrowable excecao = env->ExceptionOccurred();
  env->ExceptionClear();
  if (excecao == nullptr) return paraJava(env, "a exceção do Java não chegou");
  jclass ilegal = env->FindClass("java/lang/IllegalStateException");
  if (!env->IsInstanceOf(excecao, ilegal)) return paraJava(env, "exceção do tipo errado");
  return paraJava(env, kOk);
}

JNIEXPORT jstring JNICALL Java_apkruntime_hellojni_Nativo_muitosArgumentos(
    JNIEnv* env, jobject, jint a, jlong b, jstring c, jboolean d, jbyte e, jshort f, jchar g,
    jint h, jlong i, jfloat j, jdouble k, jboolean l, jint m, jdouble n) {
  std::ostringstream texto;
  texto << a << ' ' << b << ' ' << deJava(env, c) << ' ' << int{d} << ' ' << int{e} << ' ' << f
        << ' ' << g << ' ' << h << ' ' << i << ' ' << j << ' ' << k << ' ' << int{l} << ' ' << m
        << ' ' << n;
  const std::string esperado = "-1 1099511627776 três 1 -5 -600 65534 8 -9 10.5 11.25 1 -13 14.125";
  return paraJava(env, esperar("argumentos", esperado, texto.str()));
}

static jint registrada(JNIEnv*, jobject, jint numero) { return numero + 1; }

JNIEXPORT jstring JNICALL Java_apkruntime_hellojni_Nativo_rapida(JNIEnv* env, jobject,
                                                                 jstring texto, jint a, jlong b,
                                                                 jdouble c, jbyte d, jint e,
                                                                 jshort f, jint g, jboolean h,
                                                                 jlong i) {
  std::ostringstream junto;
  junto << deJava(env, texto) << ' ' << a << ' ' << b << ' ' << c << ' ' << int{d} << ' ' << e
        << ' ' << f << ' ' << g << ' ' << int{h} << ' ' << i;
  return paraJava(env, junto.str());
}

JNIEXPORT jlong JNICALL Java_apkruntime_hellojni_Nativo_critica(jint a, jlong b, jdouble c, jint d,
                                                                jint e, jint f, jint g, jint h,
                                                                jint i, jbyte j, jshort k, jint l,
                                                                jlong m) {
  return a + 2 * b + 3 * static_cast<jlong>(c) + 4 * d + 5 * e + 6 * f + 7 * g + 8 * h + 9 * i +
         10 * j + 11 * k + 12 * l + 13 * m;
}

static jdouble criticaRegistrada(jint a, jdouble b) { return a + b; }

JNIEXPORT jstring JNICALL Java_apkruntime_hellojni_Nativo_threads(JNIEnv* env, jobject) {
  constexpr int kThreads = 4;
  constexpr int kVoltas = 2000;
  static thread_local int da_thread = 7;
  std::mutex trava;
  std::condition_variable mudou;
  int soma = 0;
  int prontas = 0;
  std::atomic<int> falhas{0};
  da_thread = 1000;
  std::vector<std::thread> threads;
  for (int t = 0; t < kThreads; ++t) {
    threads.emplace_back([&, t] {
      if (da_thread != 7) ++falhas;
      da_thread = t;
      JNIEnv* anexado = nullptr;
      if (maquina->AttachCurrentThread(&anexado, nullptr) != JNI_OK) {
        ++falhas;
        return;
      }
      jstring texto = anexado->NewStringUTF("thread");
      if (anexado->GetStringUTFLength(texto) != 6) ++falhas;
      maquina->DetachCurrentThread();
      for (int i = 0; i < kVoltas; ++i) {
        std::lock_guard<std::mutex> guarda(trava);
        ++soma;
      }
      if (da_thread != t) ++falhas;
      {
        std::lock_guard<std::mutex> guarda(trava);
        ++prontas;
      }
      mudou.notify_one();
    });
  }
  {
    std::unique_lock<std::mutex> guarda(trava);
    if (!mudou.wait_for(guarda, std::chrono::seconds(30), [&] { return prontas == kThreads; })) {
      return paraJava(env, "a variável de condição não acordou");
    }
  }
  for (std::thread& thread : threads) thread.join();
  CONFERIR(esperar("soma", kThreads * kVoltas, soma));
  CONFERIR(esperar("falhas nas threads", 0, falhas.load()));
  CONFERIR(esperar("thread_local", 1000, da_thread));
  // Um prazo vencido volta sem o aviso.
  std::unique_lock<std::mutex> guarda(trava);
  if (mudou.wait_for(guarda, std::chrono::milliseconds(5), [] { return false; })) {
    return paraJava(env, "o prazo da variável de condição não venceu");
  }
  return paraJava(env, kOk);
}

JNIEXPORT jstring JNICALL Java_apkruntime_hellojni_Nativo_excecaoEntreBibliotecas(JNIEnv* env,
                                                                                  jobject) {
  // Lançada na libhello2 e capturada aqui, pelo tipo próprio e pela base da libc++.
  try {
    hello2::lancar(42);
  } catch (const hello2::Falha& falha) {
    CONFERIR(esperar("código", 42, falha.codigo));
    CONFERIR(esperar("motivo", std::string("lançada na libhello2"), std::string(falha.what())));
  }
  try {
    hello2::lancar(1);
  } catch (const std::runtime_error& falha) {
    if (dynamic_cast<const hello2::Falha*>(&falha) == nullptr) {
      return paraJava(env, "dynamic_cast da exceção falhou");
    }
  }
  // Lançada aqui e capturada na libhello2, passando pelo quadro das duas.
  CONFERIR(esperar("capturada na libhello2", std::string("Falha 7: lançada na libhello"),
                   hello2::capturar([] { throw hello2::Falha("lançada na libhello", 7); })));
  CONFERIR(esperar("da libc++", std::string("std::exception: vector"), hello2::capturar([] {
                     std::vector<int> vazio;
                     (void)vazio.at(1);
                   })));
  return paraJava(env, kOk);
}

JNIEXPORT jstring JNICALL Java_apkruntime_hellojni_Nativo_arquivos(JNIEnv* env, jobject,
                                                                   jstring pasta) {
  const std::string pasta_do_app = deJava(env, pasta);
  const std::string caminho = pasta_do_app + "/nativo.txt";
  const std::string texto = "gravado pelo código nativo\n";

  FILE* arquivo = fopen(caminho.c_str(), "w");
  if (arquivo == nullptr) return paraJava(env, erroDoSistema("fopen"));
  fwrite(texto.data(), 1, texto.size(), arquivo);
  fprintf(arquivo, "%d %s\n", 2, "linhas");
  fclose(arquivo);
  const std::string esperado = texto + "2 linhas\n";

  int descritor = open(caminho.c_str(), O_RDONLY | O_CLOEXEC);
  if (descritor < 0) return paraJava(env, erroDoSistema("open"));
  struct stat estado;
  if (fstat(descritor, &estado) != 0) return paraJava(env, erroDoSistema("fstat"));
  CONFERIR(esperar("tamanho", static_cast<int64_t>(esperado.size()),
                   static_cast<int64_t>(estado.st_size)));
  if (!S_ISREG(estado.st_mode)) return paraJava(env, "não é um arquivo comum");
  CONFERIR(esperar("dono", getuid(), estado.st_uid));
  std::string lido(esperado.size() + 8, '\0');
  const ssize_t quantos = read(descritor, &lido[0], lido.size());
  close(descritor);
  if (quantos < 0) return paraJava(env, erroDoSistema("read"));
  lido.resize(static_cast<size_t>(quantos));
  CONFERIR(esperar("conteúdo", esperado, lido));

  std::set<std::string> nomes;
  DIR* diretorio = opendir(pasta_do_app.c_str());
  if (diretorio == nullptr) return paraJava(env, erroDoSistema("opendir"));
  while (const dirent* item = readdir(diretorio)) {
    if (std::string(item->d_name) == "nativo.txt" && item->d_type != DT_REG) {
      return paraJava(env, "o tipo do arquivo na lista não é o de arquivo comum");
    }
    nomes.insert(item->d_name);
  }
  closedir(diretorio);
  if (nomes.count("nativo.txt") == 0) return paraJava(env, "o arquivo não está na lista da pasta");

  errno = 0;
  if (open((pasta_do_app + "/ausente").c_str(), O_RDONLY) >= 0 || errno != ENOENT) {
    return paraJava(env, erroDoSistema("arquivo ausente"));
  }
  return paraJava(env, kOk);
}

JNIEXPORT jstring JNICALL Java_apkruntime_hellojni_Nativo_registroEFormatacao(JNIEnv* env,
                                                                              jobject) {
  __android_log_print(ANDROID_LOG_INFO, kTag,
                      "do nativo: %d %s %.2f %lld %c %x %zu %5.1f|%-4d|%04d", 1, "dois", 3.0,
                      1LL << 40, '5', 0xabcu, sizeof(int), 7.25, 8, 9);
  char texto[128];
  const int tamanho = snprintf(texto, sizeof texto, "%s %d %ld %.3f %g %e %s %u %c %5s %p", "a", -1,
                               2L, 3.0, 0.5, 12345.678, "b", 4u, 'c', "d", nullptr);
  const std::string esperado = "a -1 2 3.000 0.5 1.234568e+04 b 4 c     d 0x0";
  CONFERIR(esperar("snprintf", esperado, std::string(texto)));
  CONFERIR(esperar("tamanho", static_cast<int>(esperado.size()), tamanho));
  int inteiro = 0;
  char palavra[16];
  CONFERIR(esperar("sscanf", 2, sscanf("17 dezoito", "%d %15s", &inteiro, palavra)));
  CONFERIR(esperar("lido", std::string("17 dezoito"),
                   std::to_string(inteiro) + " " + std::string(palavra)));
  return paraJava(env, kOk);
}

JNIEXPORT jstring JNICALL Java_apkruntime_hellojni_Nativo_lerAsset(JNIEnv* env, jobject,
                                                                   jobject assets, jstring nome) {
  AAssetManager* gerente = AAssetManager_fromJava(env, assets);
  AAsset* asset = AAssetManager_open(gerente, deJava(env, nome).c_str(), AASSET_MODE_BUFFER);
  if (asset == nullptr) return paraJava(env, "AAssetManager_open devolveu nulo");
  std::string texto(static_cast<size_t>(AAsset_getLength(asset)), '\0');
  const int lidos = AAsset_read(asset, &texto[0], texto.size());
  AAsset_close(asset);
  CONFERIR(esperar("bytes lidos", static_cast<int>(texto.size()), lidos));
  return paraJava(env, texto);
}

JNIEXPORT jstring JNICALL Java_apkruntime_hellojni_Nativo_pintarBitmap(JNIEnv* env, jobject,
                                                                       jobject bitmap) {
  AndroidBitmapInfo info;
  CONFERIR(esperar("AndroidBitmap_getInfo", int{ANDROID_BITMAP_RESULT_SUCCESS},
                   AndroidBitmap_getInfo(env, bitmap, &info)));
  CONFERIR(esperar("formato", static_cast<int>(ANDROID_BITMAP_FORMAT_RGBA_8888), info.format));
  void* pixels = nullptr;
  CONFERIR(esperar("AndroidBitmap_lockPixels", int{ANDROID_BITMAP_RESULT_SUCCESS},
                   AndroidBitmap_lockPixels(env, bitmap, &pixels)));
  // O que o Java pintou com 0xff112233, na ordem do Android.
  CONFERIR(esperar("pixel do Java", 0, memcmp(pixels, "\x11\x22\x33\xff", 4)));
  for (uint32_t y = 0; y < info.height; ++y) {
    uint8_t* linha = static_cast<uint8_t*>(pixels) + y * info.stride;
    for (uint32_t x = 0; x < info.width; ++x) {
      const uint8_t rgba[4] = {static_cast<uint8_t>(x), static_cast<uint8_t>(y), 200, 255};
      memcpy(linha + x * 4, rgba, sizeof rgba);
    }
  }
  CONFERIR(esperar("AndroidBitmap_unlockPixels", int{ANDROID_BITMAP_RESULT_SUCCESS},
                   AndroidBitmap_unlockPixels(env, bitmap)));
  return paraJava(env, kOk);
}

JNIEXPORT jstring JNICALL Java_apkruntime_hellojni_Nativo_ligacaoDinamica(JNIEnv* env, jobject) {
  void* biblioteca = dlopen("libhello2.so", RTLD_NOW);
  if (biblioteca == nullptr) return paraJava(env, std::string("dlopen: ") + dlerror());
  auto somar = reinterpret_cast<int (*)(int, int)>(dlsym(biblioteca, "hello2_somar"));
  if (somar == nullptr) return paraJava(env, std::string("dlsym: ") + dlerror());
  CONFERIR(esperar("hello2_somar", 5, somar(2, 3)));
  if (somar != hello2_somar) return paraJava(env, "dlsym e a ligação deram endereços diferentes");
  Dl_info info;
  if (dladdr(reinterpret_cast<void*>(somar), &info) == 0) return paraJava(env, "dladdr falhou");
  CONFERIR(esperar("dladdr", std::string("hello2_somar"), std::string(info.dli_sname)));
  const std::string arquivo = info.dli_fname;
  if (arquivo.find("/data/app/") != 0 || arquivo.rfind("/libhello2.so") == std::string::npos) {
    return paraJava(env, "dladdr deu o arquivo " + arquivo);
  }
  dlclose(biblioteca);
  if (dlopen("libausente.so", RTLD_NOW) != nullptr) return paraJava(env, "abriu a libausente.so");
  const std::string erro = dlerror();
  if (erro.find("libausente.so") == std::string::npos) return paraJava(env, "dlerror: " + erro);
  return paraJava(env, kOk);
}

JNIEXPORT jstring JNICALL Java_apkruntime_hellojni_Nativo_sistema(JNIEnv* env, jobject) {
  CONFERIR(esperar("getpagesize", 16384, getpagesize()));
  CONFERIR(esperar("_SC_PAGESIZE", 16384L, sysconf(_SC_PAGESIZE)));
  if (sysconf(_SC_NPROCESSORS_ONLN) < 1) return paraJava(env, "nenhum processador");

  timespec antes;
  timespec depois;
  const timespec espera = {0, 2000000};
  clock_gettime(CLOCK_MONOTONIC, &antes);
  nanosleep(&espera, nullptr);
  clock_gettime(CLOCK_MONOTONIC, &depois);
  const int64_t passou =
      (depois.tv_sec - antes.tv_sec) * 1000000000LL + (depois.tv_nsec - antes.tv_nsec);
  if (passou < espera.tv_nsec) return paraJava(env, "o relógio monotônico não andou a espera");
  timespec agora;
  clock_gettime(CLOCK_REALTIME, &agora);
  if (std::abs(static_cast<long long>(time(nullptr) - agora.tv_sec)) > 1) {
    return paraJava(env, "os relógios de parede não concordam");
  }

  uint8_t a[16] = {0};
  uint8_t b[16] = {0};
  int aleatorio = open("/dev/urandom", O_RDONLY | O_CLOEXEC);
  if (aleatorio < 0) return paraJava(env, erroDoSistema("/dev/urandom"));
  const bool lidos =
      read(aleatorio, a, sizeof a) == sizeof a && read(aleatorio, b, sizeof b) == sizeof b;
  close(aleatorio);
  if (!lidos || memcmp(a, b, sizeof a) == 0)
    return paraJava(env, "o aleatório do sistema não variou");
  return paraJava(env, kOk);
}

JNIEXPORT jint JNICALL JNI_OnLoad(JavaVM* vm, void*) {
  maquina = vm;
  JNIEnv* env = nullptr;
  if (vm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_6) != JNI_OK) return JNI_ERR;
  jclass classe = env->FindClass("apkruntime/hellojni/Nativo");
  if (classe == nullptr) return JNI_ERR;
  const JNINativeMethod metodos[] = {
      {"registrada", "(I)I", reinterpret_cast<void*>(registrada)},
      {"criticaRegistrada", "(ID)D", reinterpret_cast<void*>(criticaRegistrada)},
  };
  if (env->RegisterNatives(classe, metodos, std::size(metodos)) != JNI_OK) return JNI_ERR;
  return JNI_VERSION_1_6;
}

}  // extern "C"
