// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta da memória no Windows.

use std::ffi::c_void;

use super::super::Resultado;
use super::{Conselho, Pedido, Regiao};
use crate::falta::falta;

falta! {
    "sistema::memoria";
    pub unsafe fn alocar(tamanho: usize) -> *mut c_void;
    pub unsafe fn alocar_zerado(quantos: usize, tamanho: usize) -> *mut c_void;
    pub unsafe fn realocar(bloco: *mut c_void, tamanho: usize) -> *mut c_void;
    pub unsafe fn liberar(bloco: *mut c_void);
    pub fn alocar_alinhado(alinhamento: usize, tamanho: usize) -> Resultado<*mut c_void>;
    pub fn tamanho_da_pagina() -> usize;
    pub unsafe fn mapear(pedido: &Pedido) -> Resultado<usize>;
    pub unsafe fn desmapear(endereco: usize, tamanho: usize) -> Resultado<()>;
    pub unsafe fn proteger(endereco: usize, tamanho: usize, protecao: i32) -> Resultado<()>;
    pub fn travar(endereco: usize, tamanho: usize) -> Resultado<()>;
    pub fn destravar(endereco: usize, tamanho: usize) -> Resultado<()>;
    pub unsafe fn aconselhar(endereco: usize, tamanho: usize, conselho: Conselho) -> Resultado<()>;
    pub fn regiao(endereco: usize) -> Option<Regiao>;
    pub fn ler(origem: usize, destino: &mut [u8]) -> Resultado<()>;
}
