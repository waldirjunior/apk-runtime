// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O `dlsym` em arm64.

use std::ffi::{c_char, c_void};

use super::procurar;

/// `dlsym` com o endereço de volta de quem chama, que decide o que `RTLD_DEFAULT` e `RTLD_NEXT`
/// veem: `x30` na entrada é o terceiro argumento da função em Rust.
#[unsafe(naked)]
pub unsafe extern "C" fn dlsym(alca: *mut c_void, nome: *const c_char) -> *mut c_void {
    core::arch::naked_asm!("mov x2, x30", "b {}", sym procurar)
}
