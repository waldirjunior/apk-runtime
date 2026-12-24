// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta da reserva no Windows.

use std::io;
use std::ptr::NonNull;

use super::Acesso;
use crate::falta::falta;

falta! {
    "imagem" com_erro;
    pub fn reservar(tamanho: usize) -> io::Result<NonNull<u8>>;
    pub unsafe fn proteger(alvo: *mut u8, tamanho: usize) -> io::Result<()>;
    pub unsafe fn gravar_codigo(alvo: *mut u8, bytes: &[u8]) -> io::Result<()>;
    pub unsafe fn trocar(alvo: *mut u8, tamanho: usize, acesso: Acesso) -> io::Result<()>;
}

falta! {
    "imagem";
    pub unsafe fn soltar(base: NonNull<u8>, tamanho: usize);
}
