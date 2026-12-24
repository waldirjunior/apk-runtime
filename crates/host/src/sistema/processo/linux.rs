// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta do processo no Linux.

use super::super::Resultado;
use super::Consumo;
pub use super::posix::*;
use crate::falta::falta;

falta! {
    "sistema::processo";
    pub fn consumo(dos_filhos: bool) -> Resultado<Consumo>;
    pub fn consumo_da_thread() -> Resultado<Consumo>;
    pub fn aleatorios(destino: &mut [u8]);
    pub fn cpu_tem(recurso: &str) -> bool;
}
