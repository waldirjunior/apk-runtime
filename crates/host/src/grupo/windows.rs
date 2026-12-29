// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta do grupo de processos no Windows. Sem ele nenhum programa é aberto, e por isso não há o que
//! terminar.

use std::io;
use std::process::Command;

use crate::falta::falta;

falta! {
    "grupo" com_erro;
    pub fn a_parte(comando: &mut Command) -> io::Result<&mut Command>;
    pub fn memoria(grupo: u32) -> Result<u64, String>;
}

falta! {
    "grupo";
    pub fn pedir_o_fim(grupo: u32);
    pub fn encerrar(grupo: u32);
    pub fn existe(grupo: u32) -> bool;
}
