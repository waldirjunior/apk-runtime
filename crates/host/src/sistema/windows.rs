// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta de `sistema` no Windows.

use crate::falta::falta;

falta! {
    "sistema";
    pub fn errno() -> i32;
    pub fn definir_errno(errno: i32);
}
