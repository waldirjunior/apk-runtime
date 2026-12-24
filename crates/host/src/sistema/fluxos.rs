// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Fluxos de arquivo (`FILE`) do hospedeiro, identificados pelo ponteiro dele. Cada função se
//! comporta como a da libc de mesmo papel; na falha, o errno do Android sai por [`ultimo_erro`].

#[cfg_attr(target_os = "macos", path = "fluxos/macos.rs")]
#[cfg_attr(target_os = "linux", path = "fluxos/linux.rs")]
#[cfg_attr(target_os = "windows", path = "fluxos/windows.rs")]
mod do_sistema;
#[cfg(unix)]
mod posix;

pub use do_sistema::{
    Trava, abrir, definir_buffer, descarregar, descritor, devolver_byte, do_descritor, em_erro,
    escrever, fechar, ler, ler_byte, no_fim, padrao, posicao, posicionar,
};

/// Um `FILE*` do hospedeiro.
pub type Fluxo = *mut libc::FILE;

pub fn ultimo_erro() -> i32 {
    super::ultimo_erro()
}
