// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A interface em C de `include/host/fila.h`: a espera da `MessageQueue` (ADR 0010).

use std::ffi::c_void;

use crate::constantes;
use crate::fila::Fila;

fn errno(erro: &std::io::Error) -> i32 {
    constantes::errno_para_android(erro.raw_os_error().unwrap_or(libc::EIO))
}

/// Fila nova, ou nulo com o errno do Android em `*erro`.
///
/// # Safety
/// `erro` é gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_fila_criar(erro: *mut i32) -> *mut Fila {
    match Fila::nova() {
        Ok(fila) => Box::into_raw(Box::new(fila)),
        Err(e) => {
            // SAFETY: ponteiro gravável, pelo contrato da função.
            unsafe { *erro = errno(&e) };
            std::ptr::null_mut()
        }
    }
}

/// # Safety
/// `fila` veio de `host_fila_criar` e não é usada depois.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_fila_destruir(fila: *mut Fila) {
    // SAFETY: pelo contrato da função.
    drop(unsafe { Box::from_raw(fila) });
}

/// Acorda a espera; pode ser chamada de qualquer thread. Devolve 0 ou o errno do Android.
///
/// # Safety
/// `fila` é uma fila viva.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_fila_acordar(fila: *const Fila) -> i32 {
    // SAFETY: pelo contrato da função; acordar só lê a fila.
    unsafe { &*fila }.acordar().err().map_or(0, |e| errno(&e))
}

/// Observa `eventos` em `descritor` (0 deixa de observar). Só a thread dona da fila chama.
///
/// # Safety
/// `fila` é uma fila viva, sem outra referência mutável a ela.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_fila_observar(fila: *mut Fila, descritor: i32, eventos: i32) -> i32 {
    // SAFETY: pelo contrato da função.
    unsafe { &mut *fila }
        .observar(descritor, eventos)
        .err()
        .map_or(0, |e| errno(&e))
}

/// Espera por `espera_ns` (negativo: sem prazo) ou até ser acordada, sem a folga que o sistema dá aos
/// outros prazos. Devolve 0 ou o errno do Android.
///
/// # Safety
/// `fila` é uma fila viva.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_fila_esperar_o_quadro(fila: *const Fila, espera_ns: i64) -> i32 {
    // SAFETY: pelo contrato da função.
    unsafe { &*fila }
        .esperar_o_quadro(espera_ns)
        .err()
        .map_or(0, |e| errno(&e))
}

type Pronto = unsafe extern "C" fn(contexto: *mut c_void, descritor: i32, eventos: i32);

/// Espera até `prazo_ms` (negativo: sem prazo) e chama `pronto` para cada descritor pronto.
/// Devolve 0 ou o errno do Android.
///
/// # Safety
/// `fila` é uma fila viva; `pronto` pode ser chamada com `contexto`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_fila_esperar(
    fila: *const Fila,
    prazo_ms: i32,
    pronto: Pronto,
    contexto: *mut c_void,
) -> i32 {
    // SAFETY: pelo contrato da função.
    match unsafe { &*fila }.esperar(prazo_ms) {
        Ok(prontos) => {
            for (descritor, eventos) in prontos {
                // SAFETY: pelo contrato da função.
                unsafe { pronto(contexto, descritor, eventos) };
            }
            0
        }
        Err(e) => errno(&e),
    }
}
