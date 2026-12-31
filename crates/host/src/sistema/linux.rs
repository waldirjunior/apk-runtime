// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O erro da última chamada no Linux.

/// O errno do Linux desta thread.
pub fn errno() -> i32 {
    // SAFETY: __errno_location devolve o endereço do errno da thread atual.
    unsafe { *libc::__errno_location() }
}

pub fn definir_errno(errno: i32) {
    // SAFETY: como em `errno`.
    unsafe { *libc::__errno_location() = errno };
}
