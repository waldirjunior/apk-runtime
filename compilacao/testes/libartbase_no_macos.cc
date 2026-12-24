// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Confere que o libartbase compilado para macOS arm64 funciona no hospedeiro: tamanho de página
// lido do sistema (patches/art/0001), mapeamento anônimo alinhado a essa página, identificação da
// arquitetura e da thread. Sai com 0 se tudo confere e imprime cada verificação.
#include <sys/mman.h>
#include <unistd.h>

#include <cstdint>
#include <cstdio>
#include <cstring>
#include <string>

#include "arch/instruction_set.h"
#include "base/globals.h"
#include "base/mem_map.h"
#include "base/utils.h"

namespace {

int falhas = 0;

void Confere(bool condicao, const char* descricao) {
  std::printf("%s %s\n", condicao ? "ok   " : "FALHA", descricao);
  if (!condicao) {
    ++falhas;
  }
}

}  // namespace

int main() {
  const size_t pagina_do_sistema = static_cast<size_t>(sysconf(_SC_PAGESIZE));
  Confere(art::GetPageSizeSlow() == pagina_do_sistema, "GetPageSizeSlow igual a sysconf");

  art::MemMap::Init();
  Confere(art::MemMap::GetPageSize() == pagina_do_sistema, "MemMap::GetPageSize igual a sysconf");

  std::string erro;
  art::MemMap mapa = art::MemMap::MapAnonymous("libartbase_no_macos", 3 * pagina_do_sistema,
                                               PROT_READ | PROT_WRITE, /*low_4gb=*/false, &erro);
  Confere(mapa.IsValid(), "MapAnonymous de três páginas");
  if (mapa.IsValid()) {
    const auto inicio = reinterpret_cast<uintptr_t>(mapa.Begin());
    Confere(inicio % pagina_do_sistema == 0, "mapeamento alinhado à página do sistema");
    mapa.Begin()[mapa.Size() - 1] = 42;
    Confere(mapa.Begin()[mapa.Size() - 1] == 42, "escrita na última página");
    // O ART conta com zeros no que libera (patches/art/0030): as bordas são menores que uma página.
    const size_t borda = 100;
    std::memset(mapa.Begin(), 0x5a, mapa.Size());
    art::ZeroAndReleaseMemory(mapa.Begin() + borda, mapa.Size() - 2 * borda);
    size_t sujos = 0;
    for (size_t i = 0; i < mapa.Size(); ++i) sujos += mapa.Begin()[i] != 0 ? 1 : 0;
    Confere(sujos == 2 * borda && mapa.Begin()[borda - 1] == 0x5a,
            "ZeroAndReleaseMemory zera o trecho pedido e só ele");
    mapa.Reset();
  }
  art::MemMap::Shutdown();

  Confere(std::string(art::GetInstructionSetString(art::kRuntimeISA)) == "arm64",
          "kRuntimeISA é arm64");
  Confere(art::GetTid() != 0, "GetTid devolve a thread do sistema");
  return falhas == 0 ? 0 : 1;
}
