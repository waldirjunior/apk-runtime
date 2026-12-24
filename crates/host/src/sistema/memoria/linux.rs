// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta da memória no Linux.

use super::super::Resultado;
pub use super::posix::*;
use super::{Conselho, Regiao};
use crate::falta::falta;

falta! {
    "sistema::memoria";
    pub unsafe fn aconselhar(endereco: usize, tamanho: usize, conselho: Conselho) -> Resultado<()>;
    pub fn regiao(endereco: usize) -> Option<Regiao>;
    pub fn ler(origem: usize, destino: &mut [u8]) -> Resultado<()>;
}
