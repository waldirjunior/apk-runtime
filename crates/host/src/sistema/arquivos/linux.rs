// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta dos arquivos no Linux.

use std::ffi::CStr;
use std::path::PathBuf;

use super::super::Resultado;
pub use super::posix::*;
use super::{Estado, Volume};
use crate::falta::falta;

falta! {
    "sistema::arquivos";
    pub fn caminho_do_descritor(descritor: i32) -> Resultado<PathBuf>;
    pub fn estado_do_android(estado: &libc::stat) -> Estado;
    pub fn volume(caminho: &CStr) -> Resultado<Volume>;
}
