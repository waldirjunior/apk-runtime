// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta dos fluxos no Windows.

use std::ffi::{CStr, c_void};

use super::super::Resultado;
use super::Fluxo;
use crate::falta::{falta, parar};

falta! {
    "sistema::fluxos";
    pub fn padrao(qual: usize) -> Fluxo;
    pub fn abrir(caminho: &CStr, modo: &CStr) -> Resultado<Fluxo>;
    pub fn do_descritor(descritor: i32, modo: &CStr) -> Resultado<Fluxo>;
    pub unsafe fn fechar(fluxo: Fluxo) -> Resultado<()>;
    pub unsafe fn descarregar(fluxo: Fluxo) -> Resultado<()>;
    pub unsafe fn ler(destino: *mut c_void, tamanho: usize, quantos: usize, fluxo: Fluxo) -> usize;
    pub unsafe fn escrever(origem: *const c_void, tamanho: usize, quantos: usize, fluxo: Fluxo) -> usize;
    pub unsafe fn ler_byte(fluxo: Fluxo) -> Option<u8>;
    pub unsafe fn devolver_byte(byte: u8, fluxo: Fluxo) -> bool;
    pub unsafe fn posicionar(fluxo: Fluxo, posicao: i64, origem: i32) -> Resultado<()>;
    pub unsafe fn posicao(fluxo: Fluxo) -> Resultado<i64>;
    pub unsafe fn no_fim(fluxo: Fluxo) -> bool;
    pub unsafe fn em_erro(fluxo: Fluxo) -> bool;
    pub unsafe fn descritor(fluxo: Fluxo) -> Resultado<i32>;
    pub unsafe fn definir_buffer(fluxo: Fluxo, bloco: *mut libc::c_char, tamanho: usize);
}

/// Um fluxo travado para a thread que o tem.
pub struct Trava(());

impl Trava {
    /// # Safety
    /// O fluxo continua aberto enquanto a trava viver.
    pub unsafe fn nova(_fluxo: Fluxo) -> Trava {
        parar("sistema::fluxos::Trava::nova")
    }
}
