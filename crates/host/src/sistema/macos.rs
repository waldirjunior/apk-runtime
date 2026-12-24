// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O erro da última chamada no macOS.

/// O errno do macOS desta thread.
pub fn errno() -> i32 {
    // SAFETY: __error devolve o endereço do errno da thread.
    unsafe { *libc::__error() }
}

pub fn definir_errno(errno: i32) {
    // SAFETY: como em `errno`.
    unsafe { *libc::__error() = errno };
}
