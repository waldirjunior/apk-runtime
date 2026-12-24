// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta da abertura do app no Windows.

use std::ffi::{CStr, OsString};
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use crate::falta::falta;

falta! {
    "lancamento";
    pub fn caminho(texto: &CStr) -> &Path;
    pub fn processo_do_app(runtime: &Path) -> PathBuf;
    pub fn processo_do_app_ao_lado() -> PathBuf;
    pub fn sem_terminal() -> bool;
    pub fn ambiente_do_motor(pacote: &Path, temporaria: &Path) -> [(&'static str, OsString); 2];
    pub fn pacote_do_executavel() -> Option<PathBuf>;
}

falta! {
    "lancamento" com_erro;
    pub fn escrever_pacote_do_cef(pasta: &Path, pacote: &str) -> io::Result<()>;
    pub fn trocar_entrada_padrao(arquivo: &File) -> io::Result<()>;
}
