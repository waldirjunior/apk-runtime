// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As funções da libc que são do macOS: os atributos estendidos, com a posição e as opções dele, e o
//! ambiente do processo.

use std::ffi::{c_char, c_int, c_void};

use libc::{size_t, ssize_t};

use super::traduzir;
use crate::fachada::Modo;

/// O `environ` do processo, terminado em nulo.
pub fn ambiente() -> *mut *mut c_char {
    // SAFETY: _NSGetEnviron devolve o endereço do environ, que vive com o processo.
    unsafe { *libc::_NSGetEnviron() }
}

de_um_caminho!(
    host_libc_getxattr, Modo::LEITURA,
    fn(nome: *const c_char, valor: *mut c_void, tamanho: size_t, posicao: u32, opcoes: c_int) -> ssize_t = -1,
    libc::getxattr
);
de_um_caminho!(
    host_libc_setxattr, Modo::ATRIBUTOS,
    fn(nome: *const c_char, valor: *const c_void, tamanho: size_t, posicao: u32, opcoes: c_int) -> c_int = -1,
    libc::setxattr
);
de_um_caminho!(
    host_libc_listxattr, Modo::LEITURA,
    fn(nomes: *mut c_char, tamanho: size_t, opcoes: c_int) -> ssize_t = -1,
    libc::listxattr
);
de_um_caminho!(host_libc_removexattr, Modo::ATRIBUTOS, fn(nome: *const c_char, opcoes: c_int) -> c_int = -1, libc::removexattr);
