// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O par de sockets do canal de entrada no POSIX.

use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

use crate::descritores::Descritor;

/// Dois sockets ligados, que preservam cada mensagem e se fecham na execução de outro programa.
pub fn par() -> io::Result<[Descritor; 2]> {
    let mut descritores = [0; 2];
    // SAFETY: `descritores` tem espaço para os dois descritores.
    let resultado =
        unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_DGRAM, 0, descritores.as_mut_ptr()) };
    if resultado < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(descritores.map(|descritor| {
        // SAFETY: o descritor acabou de ser criado e não tem outro dono.
        let descritor = unsafe { OwnedFd::from_raw_fd(descritor) };
        // SAFETY: descritor válido; só liga o fechamento na execução de outro programa.
        unsafe { libc::fcntl(descritor.as_raw_fd(), libc::F_SETFD, libc::FD_CLOEXEC) };
        descritor
    }))
}
