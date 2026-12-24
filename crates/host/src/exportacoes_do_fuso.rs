// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A interface em C do fuso horário do processo (`include/host/fuso.h`), para os serviços.

use std::ffi::{CStr, c_char};

use crate::fuso;

const TAMANHO_DO_NOME: usize = 64;

/// `host_fuso`.
#[repr(C)]
pub struct FusoEmC {
    versao: u64,
    nome: [c_char; TAMANHO_DO_NOME],
}

/// # Safety
/// `saida` aponta para um `host_fuso` gravável.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_fuso_esperar(versao: u64, saida: *mut FusoEmC) {
    let (versao, nome) = fuso::esperar_mudanca(versao);
    let mut em_c = FusoEmC {
        versao,
        nome: [0; TAMANHO_DO_NOME],
    };
    let bytes = nome.bytes().take(TAMANHO_DO_NOME - 1);
    for (letra, byte) in em_c.nome.iter_mut().zip(bytes) {
        *letra = byte as c_char;
    }
    // SAFETY: pelo contrato da função.
    unsafe { saida.write(em_c) };
}

/// # Safety
/// `nome` é um texto terminado em NUL.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_fuso_sintetizar(nome: *const c_char) -> bool {
    // SAFETY: pelo contrato da função.
    fuso::sintetizar(&unsafe { CStr::from_ptr(nome) }.to_string_lossy())
}
