// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "exemplo.h"

#include <limits>

namespace glue::exemplo {

std::uint32_t SomaSaturada(std::uint32_t a, std::uint32_t b) {
  constexpr std::uint32_t kMaximo = std::numeric_limits<std::uint32_t>::max();
  return a > kMaximo - b ? kMaximo : a + b;
}

}  // namespace glue::exemplo
