// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A tabela do Windows, que falta.

use super::{Nivel, OpcaoFixa, Tabela};
use crate::falta::falta;

falta! {
    "constantes";
    pub fn tabelas() -> &'static [Tabela];
    pub fn niveis() -> &'static [Nivel];
    pub fn opcoes_fixas() -> &'static [OpcaoFixa];
    pub fn opcao_sem_equivalente() -> i32;
    pub fn texto_de_erro(hospedeiro: i32) -> String;
    pub fn texto_de_sinal(hospedeiro: i32) -> String;
    pub fn texto_de_erro_de_endereco(hospedeiro: i32) -> String;
}
