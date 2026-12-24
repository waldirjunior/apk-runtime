// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As bibliotecas do hospedeiro que o Runtime carrega pelo caminho, com o carregador do sistema. As do
//! app são do `crates/loader`.

#[cfg_attr(unix, path = "biblioteca/posix.rs")]
#[cfg_attr(windows, path = "biblioteca/windows.rs")]
mod do_sistema;

pub use do_sistema::{arquivo_de, funcao};
