// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Threads, valores por thread e sinais dirigidos a uma thread. A thread é identificada por um
//! número do hospedeiro: no POSIX, o `pthread_t`.

use std::ffi::c_void;

#[cfg_attr(target_os = "macos", path = "threads/macos.rs")]
#[cfg_attr(target_os = "linux", path = "threads/linux.rs")]
#[cfg_attr(target_os = "windows", path = "threads/windows.rs")]
mod do_sistema;

#[cfg(unix)]
mod posix;

pub use do_sistema::{
    CHAVES, ao_bifurcar, apagar_chave, atual, ceder, cpu, criar, criar_chave, definir_nome,
    definir_valor, destacar, esperar_fim, id, nome, pilha, sinalizar, valor,
};

pub type Inicio = extern "C" fn(*mut c_void) -> *mut c_void;
pub type Destrutor = unsafe extern "C" fn(*mut c_void);

/// Como a thread nasce.
#[derive(Clone, Copy, Debug)]
pub struct Opcoes {
    /// O endereço mais baixo da pilha, quando quem cria a dá.
    pub pilha: Option<usize>,
    pub tamanho_da_pilha: usize,
    pub guarda: usize,
    pub destacada: bool,
}
