// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A leitura dos relógios e a espera por tempo do POSIX.

use std::time::Duration;

use super::super::{Resultado, conferir};
use super::do_sistema::relogio;

/// A leitura de um relógio do Android, em segundos e nanossegundos.
pub fn ler(relogio_android: i32) -> Resultado<(i64, i64)> {
    let mut instante = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: a saída é uma variável local.
    conferir(unsafe { libc::clock_gettime(relogio(relogio_android)?, &mut instante) })?;
    Ok((instante.tv_sec, instante.tv_nsec))
}

/// Dorme; se um sinal interromper, o erro vem com o tempo que faltava.
pub fn dormir(tempo: Duration) -> Result<(), (i32, Duration)> {
    let pedido = libc::timespec {
        tv_sec: tempo.as_secs() as i64,
        tv_nsec: i64::from(tempo.subsec_nanos()),
    };
    let mut resto = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: as duas estruturas são locais.
    conferir(unsafe { libc::nanosleep(&pedido, &mut resto) })
        .map(drop)
        .map_err(|e| (e, Duration::new(resto.tv_sec as u64, resto.tv_nsec as u32)))
}

/// O instante atual num relógio do sistema, em nanossegundos.
pub(crate) fn relogio_ns(relogio: libc::clockid_t) -> i64 {
    let mut instante = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `instante` é gravável; o relógio existe no sistema que o define.
    unsafe { libc::clock_gettime(relogio, &mut instante) };
    instante.tv_sec * 1_000_000_000 + instante.tv_nsec
}
