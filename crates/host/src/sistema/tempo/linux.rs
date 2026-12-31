// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os relógios do Linux.

use super::super::{Resultado, erro};
pub use super::posix::*;

/// `CLOCK_*` do Android (os mesmos do kernel Linux): `CLOCK_MONOTONIC`, `CLOCK_MONOTONIC_RAW` e
/// `CLOCK_MONOTONIC_COARSE` param com o computador dormindo; `CLOCK_BOOTTIME` continua andando.
pub fn relogio(android: i32) -> Resultado<libc::clockid_t> {
    match android {
        0 => Ok(libc::CLOCK_REALTIME),
        1 => Ok(libc::CLOCK_MONOTONIC),
        2 => Ok(libc::CLOCK_PROCESS_CPUTIME_ID),
        3 => Ok(libc::CLOCK_THREAD_CPUTIME_ID),
        4 => Ok(libc::CLOCK_MONOTONIC_RAW),
        5 => Ok(libc::CLOCK_REALTIME_COARSE),
        6 => Ok(libc::CLOCK_MONOTONIC_COARSE),
        7 => Ok(libc::CLOCK_BOOTTIME),
        _ => Err(erro::EINVAL),
    }
}

/// O instante atual no relógio monotônico do Android, em nanossegundos.
pub fn monotonico_ns() -> i64 {
    relogio_ns(libc::CLOCK_MONOTONIC)
}
