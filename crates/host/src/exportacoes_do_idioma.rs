// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A interface em C dos idiomas e do formato de hora (`include/host/idioma.h`), para os serviços.

use std::ffi::{CStr, c_char};

use crate::idioma::{self, Hora, Preferencias};

const TAMANHO_DOS_IDIOMAS: usize = 1024;

/// `host_idioma`.
#[repr(C)]
pub struct IdiomaEmC {
    versao: u64,
    hora: i32,
    idiomas: [c_char; TAMANHO_DOS_IDIOMAS],
}

/// # Safety
/// `saida` aponta para um `host_idioma` gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_idioma_esperar(versao: u64, saida: *mut IdiomaEmC) {
    let (versao, preferencias) = idioma::esperar_mudanca(versao);
    let mut em_c = IdiomaEmC {
        versao,
        hora: preferencias.hora as i32,
        idiomas: [0; TAMANHO_DOS_IDIOMAS],
    };
    let bytes = preferencias.idiomas.bytes().take(TAMANHO_DOS_IDIOMAS - 1);
    for (letra, byte) in em_c.idiomas.iter_mut().zip(bytes) {
        *letra = byte as c_char;
    }
    // SAFETY: pelo contrato da função.
    unsafe { saida.write(em_c) };
}

/// # Safety
/// `idiomas` é um texto terminado em NUL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_idioma_sintetizar(idiomas: *const c_char, hora: i32) -> bool {
    let Some(hora) = Hora::de_numero(hora) else {
        return false;
    };
    idioma::sintetizar(Preferencias {
        // SAFETY: pelo contrato da função.
        idiomas: unsafe { CStr::from_ptr(idiomas) }
            .to_string_lossy()
            .into_owned(),
        hora,
    })
}
