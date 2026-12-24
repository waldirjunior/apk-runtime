// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O começo do processo do app no POSIX.

use std::ffi::{CStr, OsStr};
use std::fs::File;
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

pub fn caminho(texto: &CStr) -> &Path {
    Path::new(OsStr::from_bytes(texto.to_bytes()))
}

/// Põe o arquivo no lugar da entrada padrão.
pub fn trocar_entrada_padrao(arquivo: &File) -> io::Result<()> {
    // SAFETY: os dois descritores são válidos; o 0 passa a ser uma cópia do outro.
    if unsafe { libc::dup2(arquivo.as_raw_fd(), 0) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
