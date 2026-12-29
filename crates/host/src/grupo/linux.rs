// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O grupo de processos no Linux.

use crate::falta::falta;

#[path = "posix.rs"]
mod posix;
pub use posix::{a_parte, encerrar, existe, pedir_o_fim};

falta! {
    "grupo" com_erro;
    pub fn memoria(grupo: u32) -> Result<u64, String>;
}
