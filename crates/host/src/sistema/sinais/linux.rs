// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta dos sinais no Linux.

use super::super::Resultado;
pub use super::posix::*;
use super::{Acao, Entrega, Mudanca};
use crate::falta::falta;

falta! {
    "sistema::sinais";
    pub fn tratar(sinal_android: i32, acao: Acao, mascara: u64, entrega: Entrega) -> Resultado<()>;
    pub fn mudar_mascara(mudanca: Option<(Mudanca, u64)>) -> Resultado<u64>;
}
