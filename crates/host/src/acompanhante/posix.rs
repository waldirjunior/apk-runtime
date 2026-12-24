// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O app que o acompanhante segue, no POSIX: o processo pai.

use std::fs::File;
use std::io;
use std::os::fd::OwnedFd;
use std::process::ChildStdin;

/// O número do processo do app; outro, depois de ele terminar.
pub fn pai() -> u32 {
    std::os::unix::process::parent_id()
}

/// Pede ao app que termine pelo ciclo de vida dele.
pub fn pedir_o_fim(app: u32) {
    // SAFETY: kill só recebe números.
    unsafe { libc::kill(app as i32, libc::SIGTERM) };
}

pub fn em_arquivo(entrada: ChildStdin) -> io::Result<File> {
    Ok(File::from(OwnedFd::from(entrada)))
}
