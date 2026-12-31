// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os fluxos padrão da glibc no Linux.

use super::Fluxo;
pub use super::posix::*;

unsafe extern "C" {
    static stdin: Fluxo;
    static stdout: Fluxo;
    static stderr: Fluxo;
}

/// Entrada (0), saída (1) ou erro (2) padrão.
pub fn padrao(qual: usize) -> Fluxo {
    // SAFETY: as três variáveis são da libc e valem desde o início do processo.
    unsafe {
        match qual {
            0 => stdin,
            1 => stdout,
            _ => stderr,
        }
    }
}
