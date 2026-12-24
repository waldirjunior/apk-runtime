// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta do processo no Windows.

use crate::falta::falta;

falta! {
    "processo";
    pub fn pid() -> i32;
    pub fn usuario_do_hospedeiro() -> u32;
    pub fn grupo_do_hospedeiro() -> u32;
    pub fn enviar_sinal(pid: i32, sinal_android: i32) -> Result<(), i32>;
    pub fn definir_nome_da_thread(nome: &str);
    pub fn definir_prioridade_da_thread(nice: i32) -> Result<(), i32>;
    pub fn devolver_memoria();
}
