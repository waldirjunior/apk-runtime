// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os testes do loader com bibliotecas de verdade, compiladas com o NDK de `tests/nativas`.

mod carga;
#[path = "../comum/mod.rs"]
mod comum;
mod cpp;
mod jni;
