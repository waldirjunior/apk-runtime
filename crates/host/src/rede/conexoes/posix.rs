// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O socket e o fim dele no POSIX.

use std::ffi::c_int;

pub use crate::exportacoes_da_rede::endereco_local;

/// Fecha o socket nos dois sentidos, sem fechar o descritor. O que não está conectado não muda.
///
/// Um sentido por vez: se o outro lado já fechou o dele, o `SHUT_RDWR` do macOS falha na leitura e deixa a
/// escrita aberta.
pub fn desligar(descritor: c_int) {
    for sentido in [libc::SHUT_RD, libc::SHUT_WR] {
        // SAFETY: shutdown não recebe ponteiro.
        unsafe { libc::shutdown(descritor, sentido) };
    }
}
