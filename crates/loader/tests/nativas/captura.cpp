// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A biblioteca que captura o que a outra lança.
#include <elf.h>
#include <link.h>

#include <cstring>
#include <string>

#include "lanca.h"

namespace {

int64_t saidas = 0;

struct AoSair {
  ~AoSair() { ++saidas; }
};

void atravessar(int64_t codigo) {
  AoSair guarda;
  lancar(codigo);
}

struct DaThread {
  int64_t* aviso = nullptr;
  ~DaThread() {
    if (aviso != nullptr) *aviso = 1;
  }
};

thread_local DaThread da_thread;

// Conta as bibliotecas em que o cabeçalho e cada segmento de leitura estão mesmo na memória.
int conferir(dl_phdr_info* info, size_t, void* conferidas) {
  if (std::memcmp(reinterpret_cast<const void*>(info->dlpi_addr), ELFMAG, SELFMAG) != 0) return -1;
  for (int i = 0; i < info->dlpi_phnum; i++) {
    const ElfW(Phdr) & segmento = info->dlpi_phdr[i];
    if (segmento.p_type != PT_LOAD || segmento.p_filesz == 0) continue;
    const auto* bytes = reinterpret_cast<const volatile uint8_t*>(info->dlpi_addr);
    (void)bytes[segmento.p_vaddr];
    (void)bytes[segmento.p_vaddr + segmento.p_filesz - 1];
  }
  ++*static_cast<int64_t*>(conferidas);
  return info->dlpi_name[0] == '/' ? 0 : -2;
}

}  // namespace

extern "C" {

// Quantas bibliotecas o dl_iterate_phdr mostrou, ou um negativo se alguma não estava inteira.
int64_t percorrer(int64_t) {
  int64_t conferidas = 0;
  const int falha = dl_iterate_phdr(conferir, &conferidas);
  return falha == 0 ? conferidas : falha;
}

int64_t pelo_tipo(int64_t codigo) {
  try {
    atravessar(codigo);
  } catch (const Falha& falha) {
    return falha.codigo;
  }
  return -1;
}

int64_t pela_base(int64_t codigo) {
  try {
    atravessar(codigo);
  } catch (const std::exception& falha) {
    const auto* propria = dynamic_cast<const Falha*>(&falha);
    return propria == nullptr ? -2 : propria->codigo + 1000;
  }
  return -1;
}

int64_t da_libcxx(int64_t posicao) {
  try {
    return std::string("abc").at(static_cast<size_t>(posicao));
  } catch (const std::out_of_range&) {
    return -3;
  }
}

int64_t quantas_saidas(int64_t) { return saidas; }

// Marca *aviso quando a thread que chamou acabar.
int64_t avisar_no_fim_da_thread(int64_t aviso) {
  da_thread.aviso = reinterpret_cast<int64_t*>(aviso);
  return 0;
}

}  // extern "C"
