// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta das threads no Linux.

use std::ffi::CStr;

use super::super::Resultado;
pub use super::posix::*;
use crate::falta::falta;

/// O `PTHREAD_KEYS_MAX` da glibc: a chave é menor que isto.
pub const CHAVES: usize = 1024;

falta! {
    "sistema::threads";
    pub fn id() -> i32;
    pub unsafe fn pilha(thread: usize) -> (usize, usize);
    pub fn nome() -> Vec<u8>;
    pub fn definir_nome(nome: &CStr) -> Resultado<()>;
    pub fn cpu() -> u32;
}
