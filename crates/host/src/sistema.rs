// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As chamadas do sistema operacional de que os shims de bionic (`crates/shims`) precisam, sem nada
//! do hospedeiro na interface: tipos simples do Rust, constantes com os valores do Android e o erro
//! já como errno do Android (ADRs 0004 e 0008). Os shims cuidam da ABI e do comportamento do
//! bionic; este módulo, de pedir ao sistema.
//! Cada sistema implementa o mesmo conjunto (ADR 0050).
//!
//! O que recebe ou devolve caminho passa pela libc de fachada (ADR 0012).

pub mod arquivos;
pub mod direto;
pub mod espera;
pub mod fluxos;
pub mod memoria;
pub mod processo;
pub mod sinais;
pub mod tempo;
pub mod threads;

#[cfg_attr(target_os = "macos", path = "sistema/macos.rs")]
#[cfg_attr(target_os = "linux", path = "sistema/linux.rs")]
#[cfg_attr(target_os = "windows", path = "sistema/windows.rs")]
pub(crate) mod do_sistema;

#[cfg(unix)]
mod posix;

use crate::constantes::{self, Categoria};
#[cfg(unix)]
use posix::{conferir, conferir_codigo, conferir_tamanho};

/// O resultado de uma chamada, com o errno do Android na falha.
pub type Resultado<T> = Result<T, i32>;

/// Erros do Android que este módulo devolve sem perguntar ao hospedeiro.
pub mod erro {
    pub const EPERM: i32 = 1;
    pub const ENOENT: i32 = 2;
    pub const ESRCH: i32 = 3;
    pub const EINTR: i32 = 4;
    pub const EIO: i32 = 5;
    pub const EBADF: i32 = 9;
    pub const ECHILD: i32 = 10;
    pub const EAGAIN: i32 = 11;
    pub const ENOMEM: i32 = 12;
    pub const EFAULT: i32 = 14;
    pub const EBUSY: i32 = 16;
    pub const EEXIST: i32 = 17;
    pub const EISDIR: i32 = 21;
    pub const EINVAL: i32 = 22;
    pub const ENOTTY: i32 = 25;
    pub const ERANGE: i32 = 34;
    pub const EDEADLK: i32 = 35;
    pub const ENAMETOOLONG: i32 = 36;
    pub const ENOSYS: i32 = 38;
    pub const EOVERFLOW: i32 = 75;
    pub const EILSEQ: i32 = 84;
    pub const ENOTSUP: i32 = 95;
    pub const ETIMEDOUT: i32 = 110;
}

/// O errno do Android da última chamada que falhou nesta thread.
fn ultimo_erro() -> i32 {
    constantes::errno_para_android(do_sistema::errno())
}

fn traduzir(categoria: Categoria, android: i32) -> Resultado<i32> {
    constantes::para_hospedeiro(categoria, android).map_err(constantes::errno_para_android)
}

#[cfg(test)]
mod testes;
