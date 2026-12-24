// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta das conexões no Linux.

use super::Identidade;
pub use super::posix::*;
use crate::falta::falta;

falta! {
    "rede::conexoes";
    pub fn sockets() -> Vec<i32>;
    pub fn identidade(descritor: i32) -> Option<Identidade>;
}
