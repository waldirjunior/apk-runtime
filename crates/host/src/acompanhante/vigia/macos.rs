// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A pasta vigiada no macOS.

use std::fs::OpenOptions;
use std::io;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

pub use super::posix::*;
use crate::descritores::Descritor;

/// Abrir a pasta só para receber avisos dela não impede o disco de ser ejetado.
pub fn abrir_pasta(pasta: &Path) -> io::Result<Descritor> {
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_EVTONLY)
        .open(pasta)
        .map(Descritor::from)
}
