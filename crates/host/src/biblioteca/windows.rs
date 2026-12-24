// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta do carregador do sistema no Windows.

use std::ffi::{CStr, c_void};
use std::path::{Path, PathBuf};

use crate::falta::falta;

falta! {
    "biblioteca" com_erro;
    pub fn funcao(biblioteca: &Path, nome: &CStr) -> Result<*const c_void, String>;
}

falta! {
    "biblioteca";
    pub fn arquivo_de(endereco: *const c_void) -> Option<PathBuf>;
}
