// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta das permissões no Windows.

use std::fs::File;
use std::io;
use std::path::Path;

use crate::falta::falta;

falta! {
    "permissoes" com_erro;
    pub fn executavel(arquivo: &Path) -> io::Result<bool>;
    pub fn permitir(arquivo: &File, executar: bool) -> io::Result<()>;
}
