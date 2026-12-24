// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A tabela do Linux, que falta. Ela não é a identidade: em x86_64, números de `O_*`, de sinal e de
//! `sysconf` são outros.

pub use super::posix::*;
use super::{Nivel, OpcaoFixa, Tabela};
use crate::falta::falta;

falta! {
    "constantes";
    pub fn tabelas() -> &'static [Tabela];
    pub fn niveis() -> &'static [Nivel];
    pub fn opcoes_fixas() -> &'static [OpcaoFixa];
    pub fn opcao_sem_equivalente() -> i32;
}
