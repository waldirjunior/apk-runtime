// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O modo do arquivo, igual no macOS e no Linux.

use std::fs::{self, File, Permissions};
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// Se o dono pode executar o arquivo.
pub fn executavel(arquivo: &Path) -> io::Result<bool> {
    Ok(fs::metadata(arquivo)?.permissions().mode() & 0o100 != 0)
}

/// Só o dono escreve, todos leem e, se dito, executam.
pub fn permitir(arquivo: &File, executar: bool) -> io::Result<()> {
    let modo = if executar { 0o755 } else { 0o644 };
    arquivo.set_permissions(Permissions::from_mode(modo))
}
