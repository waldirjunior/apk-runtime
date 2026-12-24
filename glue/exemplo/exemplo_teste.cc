// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include <cstdio>
#include <limits>

#include "exemplo.h"

namespace {

int falhas = 0;

void Confere(bool condicao, const char* descricao) {
  if (!condicao) {
    std::fprintf(stderr, "falhou: %s\n", descricao);
    ++falhas;
  }
}

}  // namespace

int main() {
  using glue::exemplo::SomaSaturada;
  constexpr auto kMaximo = std::numeric_limits<std::uint32_t>::max();
  Confere(SomaSaturada(2, 3) == 5, "soma sem estouro");
  Confere(SomaSaturada(kMaximo, 1) == kMaximo, "satura no máximo");
  return falhas == 0 ? 0 : 1;
}
