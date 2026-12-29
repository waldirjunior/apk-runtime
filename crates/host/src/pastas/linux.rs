// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que protege um item do disco contra o próprio dono, no Linux: as permissões da pasta em que ele está.

use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// Deixa o dono mexer no que há na pasta. Se não der, é a remoção que diz o erro.
pub fn liberar(caminho: &Path, pasta: bool) {
    if pasta {
        let _ = fs::set_permissions(caminho, Permissions::from_mode(0o700));
    }
}
