// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta das fontes no Windows.

use std::fs::File;
use std::io;
use std::path::PathBuf;

use crate::falta::falta;

falta! {
    "fontes";
    pub fn fonte_de_nome(nome: &str) -> Option<(PathBuf, String)>;
    pub fn fonte_do_sistema(amostra: &str, idioma: &str) -> Option<(PathBuf, String)>;
}

falta! {
    "fontes" com_erro;
    pub fn ler_em(arquivo: &File, bytes: &mut [u8], posicao: u64) -> io::Result<()>;
}
