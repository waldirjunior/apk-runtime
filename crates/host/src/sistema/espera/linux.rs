// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Espera por endereço no Linux, pelo `futex(2)` privado do processo.

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use super::Fim;
use crate::sistema::do_sistema::errno;

/// De `<linux/futex.h>`: espera e acordo privados do processo; `FUTEX_WAIT` usa prazo relativo em
/// `CLOCK_MONOTONIC`, que para com o computador dormindo.
const FUTEX_WAIT_PRIVATE: libc::c_int = 128;
const FUTEX_WAKE_PRIVATE: libc::c_int = 129;

/// Dorme enquanto o valor for `esperado`, até alguém acordar o endereço ou passar o limite. Pode
/// voltar sem motivo; quem chama confere o valor de novo.
pub fn esperar(endereco: &AtomicU32, esperado: u32, limite: Option<Duration>) -> Fim {
    if endereco.load(Ordering::Relaxed) != esperado {
        return Fim::OutroValor;
    }
    let prazo = match limite {
        None => None,
        Some(limite) if limite.is_zero() => return Fim::TempoEsgotado,
        Some(limite) => Some(libc::timespec {
            tv_sec: i64::try_from(limite.as_secs()).unwrap_or(i64::MAX),
            tv_nsec: i64::from(limite.subsec_nanos()),
        }),
    };
    let ponteiro_prazo = prazo.as_ref().map_or(std::ptr::null(), std::ptr::from_ref);
    // SAFETY: `endereco` é um inteiro atômico de 4 bytes vivo durante a chamada, e `ponteiro_prazo`
    // é nulo ou aponta para a variável local `prazo`.
    let resultado = unsafe {
        libc::syscall(
            libc::SYS_futex,
            endereco.as_ptr(),
            FUTEX_WAIT_PRIVATE,
            esperado,
            ponteiro_prazo,
            std::ptr::null::<u32>(),
            0u32,
        )
    };
    if resultado == 0 {
        return Fim::Acordada;
    }
    match errno() {
        libc::EAGAIN => Fim::OutroValor,
        libc::ETIMEDOUT => Fim::TempoEsgotado,
        libc::EINTR => Fim::Interrompida,
        _ => Fim::Acordada,
    }
}

/// Acorda uma thread que dorme no endereço, se houver. O kernel só usa o endereço como chave e não
/// lê a memória dele.
pub fn acordar(endereco: *const AtomicU32) {
    // SAFETY: `FUTEX_WAKE_PRIVATE` não desreferencia o endereço.
    unsafe {
        libc::syscall(
            libc::SYS_futex,
            endereco.cast::<u32>(),
            FUTEX_WAKE_PRIVATE,
            1i32,
            std::ptr::null::<libc::timespec>(),
            std::ptr::null::<u32>(),
            0u32,
        );
    }
}

/// Acorda todas as threads que dormem no endereço.
pub fn acordar_todas(endereco: *const AtomicU32) {
    // SAFETY: como em `acordar`.
    unsafe {
        libc::syscall(
            libc::SYS_futex,
            endereco.cast::<u32>(),
            FUTEX_WAKE_PRIVATE,
            i32::MAX,
            std::ptr::null::<libc::timespec>(),
            std::ptr::null::<u32>(),
            0u32,
        );
    }
}
