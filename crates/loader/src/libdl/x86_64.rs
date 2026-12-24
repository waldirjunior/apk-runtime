// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta do `dlsym` em x86_64: o endereço de volta de quem chama.

use std::ffi::{c_char, c_void};

use host::falta::parar_no_processador;

/// # Safety
/// Como `dlsym(3)`.
pub unsafe extern "C" fn dlsym(_alca: *mut c_void, _nome: *const c_char) -> *mut c_void {
    parar_no_processador("libdl::dlsym")
}
