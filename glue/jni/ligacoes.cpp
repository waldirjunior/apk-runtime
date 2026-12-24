// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O que os shims de bionic (crates/shims) pedem às bibliotecas C++ do Runtime: o log e as
// propriedades do sistema que o Java usa, os assets do libandroidfw e os bitmaps do libhwui, com o
// comportamento do libandroid e do libjnigraphics do Android (ADR 0019). As funções vão por
// ponteiro porque a biblioteca dos shims é carregada antes desta e não liga com ela.

#include <android-base/properties.h>
#include <android/asset_manager.h>
#include <android/bitmap.h>
#include <android/graphics/bitmap.h>
#include <android/log.h>
#include <android_runtime/android_util_AssetManager.h>
#include <androidfw/Asset.h>
#include <androidfw/AssetManager2.h>
#include <shims/ligacoes.h>

#include <memory>
#include <optional>

#include "cola.h"

namespace apkruntime {
namespace {

using android::Asset;

JNIEnv* Ambiente(void* env) { return static_cast<JNIEnv*>(env); }
jobject Objeto(void* objeto) { return static_cast<jobject>(objeto); }
Asset* A(void* asset) { return static_cast<Asset*>(asset); }

void* GerenteDeAssets(void* env, void* gerente_java) {
  return reinterpret_cast<void*>(
      Ambiente(env)->GetLongField(Objeto(gerente_java), android::gAssetManagerOffsets.mObject));
}

std::optional<Asset::AccessMode> ModoDeAcesso(int modo) {
  switch (modo) {
    case AASSET_MODE_UNKNOWN:
      return Asset::ACCESS_UNKNOWN;
    case AASSET_MODE_RANDOM:
      return Asset::ACCESS_RANDOM;
    case AASSET_MODE_STREAMING:
      return Asset::ACCESS_STREAMING;
    case AASSET_MODE_BUFFER:
      return Asset::ACCESS_BUFFER;
    default:
      return std::nullopt;
  }
}

void* AbrirAsset(void* gerente, const char* nome, int modo) {
  const std::optional<Asset::AccessMode> acesso = ModoDeAcesso(modo);
  if (!acesso) return nullptr;
  android::ScopedLock<android::AssetManager2> travado(
      *android::AssetManagerForNdkAssetManager(static_cast<AAssetManager*>(gerente)));
  return travado->Open(nome, *acesso).release();
}

int LerAsset(void* asset, void* destino, size_t tamanho) {
  return static_cast<int>(A(asset)->read(destino, tamanho));
}

const void* ConteudoDoAsset(void* asset) { return A(asset)->getBuffer(false); }

int64_t TamanhoDoAsset(void* asset) { return A(asset)->getLength(); }

void FecharAsset(void* asset) {
  const std::unique_ptr<Asset> fechado(A(asset));
  fechado->close();
}

int InformacaoDoBitmap(void* env, void* bitmap, void* informacao) {
  if (env == nullptr || bitmap == nullptr) return ANDROID_BITMAP_RESULT_BAD_PARAMETER;
  if (informacao != nullptr) {
    *static_cast<AndroidBitmapInfo*>(informacao) =
        ABitmap_getInfoFromJava(Ambiente(env), Objeto(bitmap));
  }
  return ANDROID_BITMAP_RESULT_SUCCESS;
}

// A referência tomada aqui segura os pixels até o DestravarPixels.
int TravarPixels(void* env, void* bitmap_java, void** pixels) {
  if (env == nullptr || bitmap_java == nullptr) return ANDROID_BITMAP_RESULT_BAD_PARAMETER;
  const android::graphics::Bitmap bitmap(Ambiente(env), Objeto(bitmap_java));
  void* endereco = bitmap.isValid() ? bitmap.getPixels() : nullptr;
  if (endereco == nullptr) return ANDROID_BITMAP_RESULT_JNI_EXCEPTION;
  ABitmap_acquireRef(bitmap.get());
  if (pixels != nullptr) *pixels = endereco;
  return ANDROID_BITMAP_RESULT_SUCCESS;
}

int DestravarPixels(void* env, void* bitmap_java) {
  if (env == nullptr || bitmap_java == nullptr) return ANDROID_BITMAP_RESULT_BAD_PARAMETER;
  const android::graphics::Bitmap bitmap(Ambiente(env), Objeto(bitmap_java));
  if (!bitmap.isValid()) return ANDROID_BITMAP_RESULT_JNI_EXCEPTION;
  bitmap.notifyPixelsChanged();
  ABitmap_releaseRef(bitmap.get());
  return ANDROID_BITMAP_RESULT_SUCCESS;
}

constexpr shims_ligacoes kLigacoes = {
    .android_log_write = __android_log_write,
    .system_property_get = __system_property_get,
    .aasset_manager_from_java = GerenteDeAssets,
    .aasset_manager_open = AbrirAsset,
    .aasset_read = LerAsset,
    .aasset_get_buffer = ConteudoDoAsset,
    .aasset_get_length = TamanhoDoAsset,
    .aasset_close = FecharAsset,
    .android_bitmap_get_info = InformacaoDoBitmap,
    .android_bitmap_lock_pixels = TravarPixels,
    .android_bitmap_unlock_pixels = DestravarPixels,
};

}  // namespace

bool LigarShims() { return shims_ligar(&kLigacoes); }

}  // namespace apkruntime
