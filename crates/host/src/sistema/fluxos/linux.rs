// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta dos fluxos no Linux.

use super::Fluxo;
pub use super::posix::*;
use crate::falta::falta;

falta! {
    "sistema::fluxos";
    pub fn padrao(qual: usize) -> Fluxo;
}
