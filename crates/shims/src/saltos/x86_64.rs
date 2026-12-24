// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta dos saltos em x86_64.

use host::falta::parar_no_processador;

/// # Safety
/// Como `setjmp(3)`.
pub unsafe extern "C" fn setjmp(_bloco: *mut [u64; 32]) -> i32 {
    parar_no_processador("saltos::setjmp")
}

/// # Safety
/// Como `_setjmp(3)`.
pub unsafe extern "C" fn _setjmp(_bloco: *mut [u64; 32]) -> i32 {
    parar_no_processador("saltos::_setjmp")
}

/// # Safety
/// Como `longjmp(3)`.
pub unsafe extern "C" fn longjmp(_bloco: *const [u64; 32], _valor: i32) {
    parar_no_processador("saltos::longjmp")
}
