// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// Substituto do libunwindstack no macOS, onde o AOSP não o compila (ele lê /proc e desenrola por
// ELF e ptrace). O ART constrói um unwindstack::AndroidLocalUnwinder para passá-lo a
// DumpNativeStack, que no macOS não imprime pilha nativa (art/runtime/native_stack_dump.cc); a
// ligação só pede as duas funções virtuais que o libunwindstack define fora do cabeçalho.

#include <unwindstack/AndroidUnwinder.h>
#include <unwindstack/Error.h>

namespace unwindstack {

bool AndroidLocalUnwinder::InternalInitialize(ErrorData& error) {
  error.code = ERROR_UNSUPPORTED;
  return false;
}

bool AndroidLocalUnwinder::InternalUnwind(std::optional<pid_t>, AndroidUnwinderData& data) {
  data.error.code = ERROR_UNSUPPORTED;
  return false;
}

}  // namespace unwindstack
