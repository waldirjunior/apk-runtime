// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A interface em C da chave mestra do cofre (`include/host/cofre.h`).

use std::ffi::{c_char, c_int};

use crate::cofre;
use crate::exportacoes_do_hospedeiro::copiar_texto;

/// # Safety
///
/// `chave` tem espaço para 32 bytes, e `erro`, para `tamanho` bytes, maior que zero.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn host_cofre_tirar_chave(
    chave: *mut u8,
    erro: *mut c_char,
    tamanho: usize,
) -> c_int {
    match cofre::tirar() {
        Ok(lida) => {
            // SAFETY: pelo contrato da função.
            unsafe { chave.copy_from_nonoverlapping(lida.as_ptr(), lida.len()) };
            0
        }
        Err(motivo) => {
            // SAFETY: pelo contrato da função.
            unsafe { copiar_texto(&motivo, erro, tamanho) };
            -1
        }
    }
}
