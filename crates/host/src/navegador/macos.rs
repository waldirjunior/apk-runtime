// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O pipe dos endereços no macOS.

use std::fs::File;
use std::io;
use std::os::fd::AsRawFd;

/// Escrever para um processo que terminou devolve erro, em vez de encerrar o app com SIGPIPE.
pub fn sem_sinal(entrada: &File) -> io::Result<()> {
    // SAFETY: o descritor é válido, e o comando recebe um inteiro.
    match unsafe { libc::fcntl(entrada.as_raw_fd(), libc::F_SETNOSIGPIPE, 1) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}
