// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Prova que a verificação local compila e testa C++. Sai quando o primeiro teste real entrar.
#pragma once

#include <cstdint>

namespace glue::exemplo {

std::uint32_t SomaSaturada(std::uint32_t a, std::uint32_t b);

}  // namespace glue::exemplo
