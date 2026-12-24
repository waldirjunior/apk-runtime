// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// A biblioteca que define a exceção e a lança.
#include "lanca.h"

Falha::~Falha() = default;

void lancar(int64_t codigo) { throw Falha(codigo); }
