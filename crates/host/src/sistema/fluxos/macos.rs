// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os fluxos padrão do macOS.

use super::Fluxo;
pub use super::posix::*;

unsafe extern "C" {
    static __stdinp: Fluxo;
    static __stdoutp: Fluxo;
    static __stderrp: Fluxo;
}

/// Entrada (0), saída (1) ou erro (2) padrão.
pub fn padrao(qual: usize) -> Fluxo {
    // SAFETY: as três variáveis são da libc e valem desde o início do processo.
    unsafe {
        match qual {
            0 => __stdinp,
            1 => __stdoutp,
            _ => __stderrp,
        }
    }
}
