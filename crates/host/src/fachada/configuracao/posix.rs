// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O dono das pastas de dados no POSIX.

use std::io;
use std::path::Path;

use crate::processo::grupo_do_hospedeiro;

pub fn dar_ao_grupo_do_processo(pasta: &Path) -> io::Result<()> {
    std::os::unix::fs::chown(pasta, None, Some(grupo_do_hospedeiro()))
}
