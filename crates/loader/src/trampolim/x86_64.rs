// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta do trampolim em x86_64.

use host::falta::parar_no_processador;

use super::Descricao;

/// O tamanho do trecho de um trampolim.
pub const TRECHO: usize = 32;

pub fn trecho(_descricao: &'static Descricao) -> [u8; TRECHO] {
    parar_no_processador("trampolim::trecho")
}
