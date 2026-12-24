// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Funções da libc do hospedeiro com a mesma ABI e o mesmo resultado das do bionic: o endereço delas
//! vai direto para a tabela de símbolos dos shims, sem função no meio. Nenhuma define errno, recebe
//! ou devolve estrutura de layout próprio, nem constante com número diferente.
//!
//! As de memória e texto ficam aqui também pelo desempenho: são as versões do sistema para a CPU.
//!
//! No Windows, a convenção de chamada é outra: nenhuma função da libc dele serve direto.

#[cfg_attr(unix, path = "direto/posix.rs")]
#[cfg_attr(windows, path = "direto/windows.rs")]
mod do_sistema;

pub use do_sistema::{da_libc, da_libm};
