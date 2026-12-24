// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta da pasta vigiada no Linux.

use std::io;
use std::path::Path;

pub use super::posix::*;
use crate::descritores::Descritor;
use crate::falta::falta;

falta! {
    "acompanhante::vigia" com_erro;
    pub fn abrir_pasta(pasta: &Path) -> io::Result<Descritor>;
}
