// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A troca de duas pastas e o que protege um item do disco contra o próprio dono, no Linux: as permissões da pasta em que ele está.

use std::ffi::CString;
use std::fs::{self, Permissions};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// Deixa o dono mexer no que há na pasta. Se não der, é a remoção que diz o erro.
pub fn liberar(caminho: &Path, pasta: bool) {
    if pasta {
        let _ = fs::set_permissions(caminho, Permissions::from_mode(0o700));
    }
}

pub fn trocar(uma: &Path, outra: &Path) -> io::Result<()> {
    let uma = CString::new(uma.as_os_str().as_bytes())?;
    let outra = CString::new(outra.as_os_str().as_bytes())?;
    // SAFETY: os dois caminhos terminam em NUL.
    let trocado = unsafe {
        libc::renameat2(
            libc::AT_FDCWD,
            uma.as_ptr(),
            libc::AT_FDCWD,
            outra.as_ptr(),
            libc::RENAME_EXCHANGE,
        )
    };
    match trocado {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}
