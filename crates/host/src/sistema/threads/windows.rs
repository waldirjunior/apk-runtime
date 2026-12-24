// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta das threads no Windows.

use std::ffi::{CStr, c_void};

use super::super::Resultado;
use super::{Destrutor, Inicio, Opcoes};
use crate::falta::falta;

/// Nenhuma chave vale enquanto não há como criar uma.
pub const CHAVES: usize = 0;

falta! {
    "sistema::threads";
    pub unsafe fn criar(opcoes: &Opcoes, inicio: Inicio, argumento: *mut c_void) -> Resultado<usize>;
    pub unsafe fn esperar_fim(thread: usize) -> Resultado<*mut c_void>;
    pub unsafe fn destacar(thread: usize) -> Resultado<()>;
    pub fn atual() -> usize;
    pub unsafe fn sinalizar(thread: usize, sinal_android: i32) -> Resultado<()>;
    pub fn ceder();
    pub fn criar_chave(destrutor: Option<Destrutor>) -> Resultado<usize>;
    pub unsafe fn apagar_chave(chave: usize) -> Resultado<()>;
    pub unsafe fn valor(chave: usize) -> *mut c_void;
    pub unsafe fn definir_valor(chave: usize, valor: *const c_void) -> Resultado<()>;
    pub unsafe fn ao_bifurcar(antes: extern "C" fn(), no_pai: extern "C" fn(), no_filho: extern "C" fn()) -> Resultado<()>;
    pub fn id() -> i32;
    pub unsafe fn pilha(thread: usize) -> (usize, usize);
    pub fn nome() -> Vec<u8>;
    pub fn definir_nome(nome: &CStr) -> Resultado<()>;
    pub fn cpu() -> u32;
}
