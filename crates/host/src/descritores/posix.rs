// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os descritores do POSIX.

use std::os::fd::{AsRawFd, OwnedFd};

pub type Descritor = OwnedFd;

pub fn numero(descritor: &Descritor) -> i32 {
    descritor.as_raw_fd()
}

/// Duplica o descritor com fechamento no `exec`; devolve o errno do hospedeiro na falha.
pub fn duplicar(descritor: i32) -> Result<i32, i32> {
    // SAFETY: fcntl com F_DUPFD_CLOEXEC só lê o descritor e devolve um novo ou -1.
    let copia = unsafe { libc::fcntl(descritor, libc::F_DUPFD_CLOEXEC, 0) };
    if copia < 0 {
        Err(std::io::Error::last_os_error()
            .raw_os_error()
            .unwrap_or(libc::EBADF))
    } else {
        Ok(copia)
    }
}

pub fn fechar(descritor: i32) {
    // SAFETY: fecha um descritor de posse de quem chama; o resultado não muda o que fazer.
    unsafe { libc::close(descritor) };
}
