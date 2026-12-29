// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os relógios do macOS.

use super::super::{Resultado, erro};
pub use super::posix::*;

/// `CLOCK_*` do Android. Os monotônicos do Linux param com o sistema dormindo, como o
/// `CLOCK_UPTIME_RAW` do macOS, em que contam todas as esperas com prazo; o `CLOCK_BOOTTIME` anda,
/// como o `CLOCK_MONOTONIC_RAW` do macOS. O `CLOCK_MONOTONIC` do macOS também anda, mas vem da hora do
/// Mac e, depois de ela ser acertada, pode ficar atrás do `CLOCK_UPTIME_RAW`. O ART, o libcore e o
/// framework do Runtime usam os mesmos.
pub fn relogio(android: i32) -> Resultado<libc::clockid_t> {
    match android {
        0 | 5 => Ok(libc::CLOCK_REALTIME),
        1 | 4 | 6 => Ok(libc::CLOCK_UPTIME_RAW),
        7 => Ok(libc::CLOCK_MONOTONIC_RAW),
        2 => Ok(libc::CLOCK_PROCESS_CPUTIME_ID),
        3 => Ok(libc::CLOCK_THREAD_CPUTIME_ID),
        _ => Err(erro::EINVAL),
    }
}

/// O instante atual no relógio monotônico do Android, em nanossegundos.
pub fn monotonico_ns() -> i64 {
    relogio_ns(libc::CLOCK_UPTIME_RAW)
}

#[cfg(test)]
mod testes {
    use super::*;

    /// O `CLOCK_MONOTONIC` do macOS passaria no teste que só lê os relógios (`sistema/testes.rs`) num Mac com a hora sem ajuste.
    #[test]
    fn cada_relogio_do_android_tem_o_seu_no_macos() {
        for (android, do_macos) in [
            (0, libc::CLOCK_REALTIME),
            (1, libc::CLOCK_UPTIME_RAW),
            (2, libc::CLOCK_PROCESS_CPUTIME_ID),
            (3, libc::CLOCK_THREAD_CPUTIME_ID),
            (4, libc::CLOCK_UPTIME_RAW),
            (5, libc::CLOCK_REALTIME),
            (6, libc::CLOCK_UPTIME_RAW),
            (7, libc::CLOCK_MONOTONIC_RAW),
        ] {
            assert_eq!(relogio(android), Ok(do_macos), "{android}");
        }
    }
}
