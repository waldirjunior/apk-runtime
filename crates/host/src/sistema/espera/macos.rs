// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Espera por endereço no macOS, pelo `os_sync_wait_on_address`.

use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use super::Fim;
use crate::sistema::do_sistema::errno;

/// Dorme enquanto o valor for `esperado`, até alguém acordar o endereço ou passar o limite. Pode
/// voltar sem motivo; quem chama confere o valor de novo.
pub fn esperar(endereco: &AtomicU32, esperado: u32, limite: Option<Duration>) -> Fim {
    if endereco.load(Ordering::Relaxed) != esperado {
        return Fim::OutroValor;
    }
    let ponteiro = endereco.as_ptr().cast::<libc::c_void>();
    let valor = u64::from(esperado);
    let resultado = match limite {
        // SAFETY: o endereço é de um inteiro atômico de 4 bytes vivo durante a chamada.
        None => unsafe {
            libc::os_sync_wait_on_address(ponteiro, valor, 4, libc::OS_SYNC_WAIT_ON_ADDRESS_NONE)
        },
        Some(limite) if limite.is_zero() => return Fim::TempoEsgotado,
        // SAFETY: como acima.
        Some(limite) => unsafe {
            libc::os_sync_wait_on_address_with_timeout(
                ponteiro,
                valor,
                4,
                libc::OS_SYNC_WAIT_ON_ADDRESS_NONE,
                libc::OS_CLOCK_MACH_ABSOLUTE_TIME,
                u64::try_from(limite.as_nanos()).unwrap_or(u64::MAX),
            )
        },
    };
    if resultado >= 0 {
        return Fim::Acordada;
    }
    match errno() {
        libc::ETIMEDOUT => Fim::TempoEsgotado,
        libc::EINTR => Fim::Interrompida,
        _ => Fim::Acordada,
    }
}

/// Acorda uma thread que dorme no endereço, se houver. O endereço só identifica a espera: pode já não
/// ser válido, como no `futex` do Linux. O macOS não diz se acordou alguém: conta a que já foi acordada
/// e ainda não saiu do kernel.
pub fn acordar(endereco: *const AtomicU32) {
    let ponteiro = endereco.cast_mut().cast::<libc::c_void>();
    // SAFETY: a chamada não lê o endereço, só o procura entre os das threads que dormem.
    unsafe { libc::os_sync_wake_by_address_any(ponteiro, 4, libc::OS_SYNC_WAKE_BY_ADDRESS_NONE) };
}

/// Acorda todas as threads que dormem no endereço.
pub fn acordar_todas(endereco: *const AtomicU32) {
    let ponteiro = endereco.cast_mut().cast::<libc::c_void>();
    // SAFETY: como em `acordar`.
    unsafe { libc::os_sync_wake_by_address_all(ponteiro, 4, libc::OS_SYNC_WAKE_BY_ADDRESS_NONE) };
}
