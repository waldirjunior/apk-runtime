// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Relógios e calendário.

use std::ffi::c_char;
use std::time::Duration;

use host::fuso;
use host::sistema::tempo;

use crate::arquivos::Instante;
use crate::datas;
use crate::errno::{self, EFAULT, EINVAL, EOVERFLOW, ERANGE};
use crate::exportacao::{Exportacao, tabela};
use crate::unidade::ate_o_nul;

unsafe extern "C" fn clock_gettime(relogio: i32, destino: *mut Instante) -> i32 {
    if destino.is_null() {
        errno::definir(EFAULT);
        return -1;
    }
    errno::zero_ou_menos_um(tempo::ler(relogio).map(|leitura| {
        // SAFETY: como clock_gettime(2).
        unsafe { destino.write(leitura.into()) }
    }))
}

/// `struct timeval` do Android para arm64: os microssegundos têm 8 bytes, e no macOS, 4.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tempo {
    pub segundos: i64,
    pub micros: i64,
}

/// O fuso do segundo argumento é obsoleto, e o Linux o devolve zerado.
unsafe extern "C" fn gettimeofday(destino: *mut Tempo, fuso: *mut [i32; 2]) -> i32 {
    // SAFETY: como gettimeofday(2): cada destino é nulo ou gravável.
    unsafe {
        if let Some(fuso) = fuso.as_mut() {
            *fuso = [0; 2];
        }
        let Some(destino) = destino.as_mut() else {
            return 0;
        };
        errno::zero_ou_menos_um(tempo::ler(0).map(|(segundos, nanos)| {
            *destino = Tempo {
                segundos,
                micros: nanos / 1000,
            };
        }))
    }
}

unsafe extern "C" fn time(destino: *mut i64) -> i64 {
    let agora = errno::ou(tempo::ler(0).map(|(segundos, _)| segundos), -1);
    // SAFETY: como time(2): nulo ou gravável.
    if let Some(destino) = unsafe { destino.as_mut() } {
        *destino = agora;
    }
    agora
}

unsafe extern "C" fn nanosleep(pedido: *const Instante, resto: *mut Instante) -> i32 {
    // SAFETY: como nanosleep(2).
    let Some(pedido) = (unsafe { pedido.as_ref() }) else {
        errno::definir(EFAULT);
        return -1;
    };
    if pedido.segundos < 0 || !(0..1_000_000_000).contains(&pedido.nanos) {
        errno::definir(EINVAL);
        return -1;
    }
    let tempo_pedido = Duration::new(pedido.segundos as u64, pedido.nanos as u32);
    match tempo::dormir(tempo_pedido) {
        Ok(()) => 0,
        Err((erro, faltava)) => {
            // SAFETY: como acima: nulo ou gravável.
            if let Some(resto) = unsafe { resto.as_mut() } {
                *resto = Instante {
                    segundos: faltava.as_secs() as i64,
                    nanos: i64::from(faltava.subsec_nanos()),
                };
            }
            errno::definir(erro);
            -1
        }
    }
}

unsafe extern "C" fn localtime_r(segundos: *const i64, destino: *mut datas::Tm) -> *mut datas::Tm {
    // SAFETY: como localtime_r(3).
    match fuso::no_calendario_local(unsafe { *segundos }) {
        Some(calendario) => {
            // SAFETY: como acima.
            unsafe { destino.write(calendario.into()) };
            destino
        }
        None => {
            errno::definir(EOVERFLOW);
            std::ptr::null_mut()
        }
    }
}

/// O fuso do processo já é sempre o de agora.
extern "C" fn tzset() {}

/// O último argumento, o locale, não muda nada: os nomes são os do locale C.
unsafe extern "C" fn strftime_l(
    destino: *mut u8,
    capacidade: usize,
    formato: *const c_char,
    tm: *const datas::Tm,
) -> usize {
    // SAFETY: como strftime(3): o formato termina em NUL, e a data está preenchida.
    unsafe {
        let texto = datas::formatar(ate_o_nul(formato.cast()), &*tm);
        if texto.len() >= capacidade {
            errno::definir(ERANGE);
            return 0;
        }
        crate::textos::copiar_cortando(destino, &texto, capacidade)
    }
}

pub fn exportacoes() -> Vec<Exportacao> {
    tabela! {
        "clock_gettime" => clock_gettime,
        "gettimeofday" => gettimeofday,
        "localtime_r" => localtime_r,
        "nanosleep" => nanosleep,
        "strftime_l" => strftime_l,
        "time" => time,
        "tzset" => tzset,
    }
}

#[cfg(test)]
mod testes;
