// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta dos relógios no Linux.

use super::super::Resultado;
pub use super::posix::*;
use crate::falta::falta;

falta! {
    "sistema::tempo";
    pub fn monotonico_ns() -> i64;
    pub fn relogio(android: i32) -> Resultado<libc::clockid_t>;
}
