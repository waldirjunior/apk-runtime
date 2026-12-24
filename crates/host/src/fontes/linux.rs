// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta das fontes no Linux.

use std::path::PathBuf;

#[cfg(target_os = "linux")]
pub use super::posix::*;
use crate::falta::falta;

falta! {
    "fontes";
    pub fn fonte_de_nome(nome: &str) -> Option<(PathBuf, String)>;
    pub fn fonte_do_sistema(amostra: &str, idioma: &str) -> Option<(PathBuf, String)>;
}
