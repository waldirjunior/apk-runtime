// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os textos de erro e de sinal da libc.

use std::ffi::{CStr, c_char};

fn texto_c(ponteiro: *const c_char) -> String {
    // SAFETY: quem chama passa uma string terminada em NUL que continua válida durante a cópia
    // (um buffer local ou o texto que a libc devolve, que vale até a próxima chamada na thread).
    unsafe { CStr::from_ptr(ponteiro) }
        .to_string_lossy()
        .into_owned()
}

pub fn texto_de_erro(hospedeiro: i32) -> String {
    let mut texto: [c_char; 256] = [0; 256];
    // SAFETY: o buffer é local e o tamanho passado é o dele; strerror_r termina o texto em NUL.
    unsafe { libc::strerror_r(hospedeiro, texto.as_mut_ptr(), texto.len()) };
    texto_c(texto.as_ptr())
}

/// O texto de um dos sinais do hospedeiro.
pub fn texto_de_sinal(hospedeiro: i32) -> String {
    // SAFETY: para um sinal do hospedeiro, strsignal devolve um texto fixo.
    texto_c(unsafe { libc::strsignal(hospedeiro) })
}

pub fn texto_de_erro_de_endereco(hospedeiro: i32) -> String {
    // SAFETY: gai_strerror devolve um texto estático para qualquer código.
    texto_c(unsafe { libc::gai_strerror(hospedeiro) })
}
