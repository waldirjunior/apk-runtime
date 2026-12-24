// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// O que os shims de bionic (crates/shims) pedem às bibliotecas C++ do Runtime: a cola preenche a
// estrutura e a registra ao carregar, antes de qualquer biblioteca ELF do app. Cada função tem a
// assinatura e o comportamento da de mesmo nome no Android.

#ifndef SHIMS_LIGACOES_H_
#define SHIMS_LIGACOES_H_

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

struct shims_ligacoes {
  int (*android_log_write)(int prioridade, const char* etiqueta, const char* texto);
  int (*system_property_get)(const char* nome, char* valor);
  void* (*aasset_manager_from_java)(void* env, void* asset_manager);
  void* (*aasset_manager_open)(void* gerente, const char* nome, int modo);
  int (*aasset_read)(void* asset, void* destino, size_t tamanho);
  const void* (*aasset_get_buffer)(void* asset);
  int64_t (*aasset_get_length)(void* asset);
  void (*aasset_close)(void* asset);
  int (*android_bitmap_get_info)(void* env, void* bitmap, void* informacao);
  int (*android_bitmap_lock_pixels)(void* env, void* bitmap, void** pixels);
  int (*android_bitmap_unlock_pixels)(void* env, void* bitmap);
};

// Registra as funções, uma vez no processo; devolve false se já havia um registro.
bool shims_ligar(const struct shims_ligacoes* ligacoes);

#ifdef __cplusplus
}
#endif

#endif  // SHIMS_LIGACOES_H_
