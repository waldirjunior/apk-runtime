// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta do processo no Windows.

use std::ffi::{CStr, c_char};

use super::super::Resultado;
use super::Consumo;
use crate::falta::falta;

falta! {
    "sistema::processo";
    pub fn variavel(nome: &CStr) -> *mut c_char;
    pub fn terminar(estado: i32) -> !;
    pub fn terminar_ja(estado: i32) -> !;
    pub fn abortar() -> !;
    pub fn ao_terminar(funcao: extern "C" fn()) -> Resultado<()>;
    pub fn limite_do_sistema(nome_android: i32) -> Resultado<i64>;
    pub fn consumo(dos_filhos: bool) -> Resultado<Consumo>;
    pub fn consumo_da_thread() -> Resultado<Consumo>;
    pub fn aleatorios(destino: &mut [u8]);
    pub fn cpu_tem(recurso: &str) -> bool;
}
