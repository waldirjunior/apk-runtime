// SPDX-License-Identifier: Apache-2.0
// Adapted from the Android Open Source Project (frameworks/base)
// and modified by the APK Runtime project; see NOTICE.

// Entrada do libandroid_runtime do Runtime (Degrau B, B.2): registra os nativos do framework que a
// biblioteca atende, os das fontes de frameworks/base/core/jni compiladas com ela, os da cola de
// JNI (ADR 0010) e os de android.graphics, pelo registro de hospedeiro do libhwui. Faz no ART o
// papel do AndroidRuntime::startReg do zygote e do HostRuntime.cpp do layoutlib. As propriedades do
// sistema já estão no processo desde o início (patches/system/libbase/0002).

#include <android/graphics/jni_runtime.h>
#include <android_runtime/AndroidRuntime.h>
#include <log/log.h>

#include <string>

#include "cola.h"

namespace android {

int register_android_animation_PropertyValuesHolder(JNIEnv* env);
int register_android_app_PropertyInvalidatedCache(JNIEnv* env);
int register_android_content_AssetManager(JNIEnv* env);
int register_android_content_StringBlock(JNIEnv* env);
int register_android_content_XmlBlock(JNIEnv* env);
int register_android_content_res_ApkAssets(JNIEnv* env);
int register_android_database_CursorWindow(JNIEnv* env);
int register_android_database_SQLiteConnection(JNIEnv* env);
int register_android_database_SQLiteDebug(JNIEnv* env);
int register_android_database_SQLiteGlobal(JNIEnv* env);
int register_android_database_SQLiteRawStatement(JNIEnv* env);
int register_android_os_SystemClock(JNIEnv* env);
int register_android_os_SystemProperties(JNIEnv* env);
int register_android_text_AndroidCharacter(JNIEnv* env);
int register_android_util_EventLog(JNIEnv* env);
int register_android_util_Log(JNIEnv* env);
int register_android_util_jar_StrictJarFile(JNIEnv* env);
int register_android_view_KeyEvent(JNIEnv* env);
int register_android_view_MotionEvent(JNIEnv* env);
int register_android_view_VelocityTracker(JNIEnv* env);
int register_com_android_internal_os_ApplicationSharedMemory(JNIEnv* env);
int register_com_android_internal_os_ClassLoaderFactory(JNIEnv* env);
int register_com_android_internal_util_VirtualRefBasePtr(JNIEnv* env);

JNIEnv* AndroidRuntime::getJNIEnv() { return apkruntime::AmbienteDaThread(); }

}  // namespace android

namespace apkruntime {
namespace {

JavaVM* gVm = nullptr;

struct Registro {
  const char* nome;
  int (*registrar)(JNIEnv*);
};

const Registro kRegistros[] = {
    {"android.animation.PropertyValuesHolder",
     android::register_android_animation_PropertyValuesHolder},
    {"android.app.ActivityThread", RegistrarActivityThread},
    {"android.app.PropertyInvalidatedCache",
     android::register_android_app_PropertyInvalidatedCache},
    {"android.content.res.ApkAssets", android::register_android_content_res_ApkAssets},
    {"android.content.res.AssetManager", android::register_android_content_AssetManager},
    {"android.content.res.StringBlock", android::register_android_content_StringBlock},
    {"android.content.res.XmlBlock", android::register_android_content_XmlBlock},
    {"android.database.CursorWindow", android::register_android_database_CursorWindow},
    {"android.database.sqlite.SQLiteConnection",
     android::register_android_database_SQLiteConnection},
    {"android.database.sqlite.SQLiteDebug", android::register_android_database_SQLiteDebug},
    {"android.database.sqlite.SQLiteGlobal", android::register_android_database_SQLiteGlobal},
    {"android.database.sqlite.SQLiteRawStatement",
     android::register_android_database_SQLiteRawStatement},
    {"android.os.SystemClock", android::register_android_os_SystemClock},
    {"android.os.SystemProperties", android::register_android_os_SystemProperties},
    {"android.text.AndroidCharacter", android::register_android_text_AndroidCharacter},
    {"android.util.EventLog", android::register_android_util_EventLog},
    {"android.util.Log", android::register_android_util_Log},
    {"android.util.jar.StrictJarFile", android::register_android_util_jar_StrictJarFile},
    {"android.view.KeyEvent", android::register_android_view_KeyEvent},
    {"android.view.MotionEvent", android::register_android_view_MotionEvent},
    {"android.view.VelocityTracker", android::register_android_view_VelocityTracker},
    {"com.android.internal.os.ApplicationSharedMemory",
     android::register_com_android_internal_os_ApplicationSharedMemory},
    {"com.android.internal.os.ClassLoaderFactory",
     android::register_com_android_internal_os_ClassLoaderFactory},
    {"com.android.internal.util.VirtualRefBasePtr",
     android::register_com_android_internal_util_VirtualRefBasePtr},
    {"android.os.Binder", RegistrarBinder},
    {"android.os.GraphicsEnvironment", RegistrarAmbienteGrafico},
    {"android.view.DisplayEventReceiver", RegistrarReceptorDeQuadros},
    {"android.view.InputChannel", RegistrarCanalDeEntrada},
    {"android.view.InputEventReceiver", RegistrarReceptorDeEntrada},
    {"android.view.KeyCharacterMap", RegistrarMapaDeTeclas},
    {"android.view.SurfaceControl", RegistrarComposicao},
    {"android.view.Surface", RegistrarSuperficie},
    {"android.os.Parcel", RegistrarParcel},
    {"android.os.MessageQueue", RegistrarFilaDeMensagens},
    {"android.os.Process", RegistrarProcesso},
    {"android.os.Trace", RegistrarRastreamento},
    {"com.android.internal.os.BinderInternal", RegistrarServicos},
    {"com.android.internal.os.DebugStore", RegistrarDepuracao},
    {"android.os.incremental.IncrementalManager", RegistrarSistemaDeArquivos},
};

// As classes de android.graphics que o registro de hospedeiro do libhwui
// (register_android_graphics_classes, em apex/LayoutlibLoader.cpp) registra: todas as do mapa dele,
// que no hospedeiro lê a lista da propriedade Java graphics_native_classes, como o layoutlib a
// entrega. O YuvImage não está no mapa (patches/frameworks/base/0002).
constexpr const char* kClassesGraficas[] = {
    "android.graphics.Bitmap",
    "android.graphics.BitmapFactory",
    "android.graphics.BitmapRegionDecoder",
    "android.graphics.ByteBufferStreamAdaptor",
    "android.graphics.Camera",
    "android.graphics.Canvas",
    "android.graphics.CanvasProperty",
    "android.graphics.Color",
    "android.graphics.ColorFilter",
    "android.graphics.ColorSpace",
    "android.graphics.CreateJavaOutputStreamAdaptor",
    "android.graphics.DrawFilter",
    "android.graphics.FontFamily",
    "android.graphics.Gainmap",
    "android.graphics.Graphics",
    "android.graphics.HardwareBufferRenderer",
    "android.graphics.HardwareRenderer",
    "android.graphics.HardwareRendererObserver",
    "android.graphics.ImageDecoder",
    "android.graphics.Interpolator",
    "android.graphics.MaskFilter",
    "android.graphics.Matrix",
    "android.graphics.Mesh",
    "android.graphics.MeshSpecification",
    "android.graphics.NinePatch",
    "android.graphics.Paint",
    "android.graphics.Path",
    "android.graphics.PathEffect",
    "android.graphics.PathIterator",
    "android.graphics.PathMeasure",
    "android.graphics.Picture",
    "android.graphics.RecordingCanvas",
    "android.graphics.Region",
    "android.graphics.RenderNode",
    "android.graphics.Shader",
    "android.graphics.RenderEffect",
    "android.graphics.RuntimeXfermode",
    "android.graphics.Typeface",
    "android.graphics.animation.NativeInterpolatorFactory",
    "android.graphics.animation.RenderNodeAnimator",
    "android.graphics.drawable.AnimatedImageDrawable",
    "android.graphics.drawable.AnimatedVectorDrawable",
    "android.graphics.drawable.VectorDrawable",
    "android.graphics.fonts.Font",
    "android.graphics.fonts.FontFamily",
    "android.graphics.text.LineBreaker",
    "android.graphics.text.MeasuredText",
    "android.graphics.text.TextRunShaper",
    "android.graphics.text.GraphemeBreak",
    "android.util.PathParser",
};

constexpr char kPropriedadeDasClassesGraficas[] = "graphics_native_classes";

// Chama System.setProperty(nome, valor), ou System.clearProperty(nome) com valor nulo.
bool DefinirPropriedadeJava(JNIEnv* env, const char* nome, const char* valor) {
  jclass sistema = env->FindClass("java/lang/System");
  if (sistema == nullptr) return false;
  jstring chave = env->NewStringUTF(nome);
  if (valor != nullptr) {
    jmethodID definir = env->GetStaticMethodID(
        sistema, "setProperty", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;");
    env->CallStaticObjectMethod(sistema, definir, chave, env->NewStringUTF(valor));
  } else {
    jmethodID limpar =
        env->GetStaticMethodID(sistema, "clearProperty", "(Ljava/lang/String;)Ljava/lang/String;");
    env->CallStaticObjectMethod(sistema, limpar, chave);
  }
  return !env->ExceptionCheck();
}

// Os nativos de android.graphics, pelo registro de hospedeiro do libhwui, que é o que o
// AndroidRuntime::startReg de hospedeiro chama. A lista vai na propriedade só durante o registro.
bool RegistrarGraficos(JNIEnv* env) {
  std::string lista;
  for (const char* classe : kClassesGraficas) {
    if (!lista.empty()) lista += ',';
    lista += classe;
  }
  if (!DefinirPropriedadeJava(env, kPropriedadeDasClassesGraficas, lista.c_str())) return false;
  const bool registrou = register_android_graphics_classes(env) == 0;
  return DefinirPropriedadeJava(env, kPropriedadeDasClassesGraficas, nullptr) && registrou;
}

}  // namespace

JNIEnv* AmbienteDaThread() {
  JNIEnv* env = nullptr;
  LOG_ALWAYS_FATAL_IF(gVm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_6) != JNI_OK,
                      "thread sem JNIEnv");
  return env;
}

}  // namespace apkruntime

extern "C" JNIEXPORT jint JNI_OnLoad(JavaVM* vm, void*) {
  JNIEnv* env = nullptr;
  if (vm->GetEnv(reinterpret_cast<void**>(&env), JNI_VERSION_1_6) != JNI_OK) return JNI_ERR;
  apkruntime::gVm = vm;
  // O pipeline do libhwui em Skia na CPU e a inicialização do Skia, o que o construtor do
  // AndroidRuntime de hospedeiro faz antes do registro.
  init_android_graphics();
  for (const apkruntime::Registro& registro : apkruntime::kRegistros) {
    if (registro.registrar(env) < 0) {
      ALOGE("registro dos nativos de %s falhou", registro.nome);
      return JNI_ERR;
    }
  }
  if (!apkruntime::RegistrarGraficos(env)) {
    ALOGE("registro dos nativos de android.graphics falhou");
    return JNI_ERR;
  }
  if (!apkruntime::LigarShims()) {
    ALOGE("os shims já tinham as ligações com o Runtime");
    return JNI_ERR;
  }
  return JNI_VERSION_1_6;
}
