// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta da janela do APK Runtime no Windows.

use std::io;
use std::path::Path;
use std::sync::Arc;

use super::Conteudo;
use crate::falta::falta;

falta! {
    "painel" com_erro;
    pub fn abrir(conteudo: Arc<dyn Conteudo>, de_teste: bool) -> io::Result<()>;
    pub fn abrir_app(app: &Path) -> Result<(), String>;
    pub fn so_de_leitura(pasta: &Path) -> io::Result<bool>;
}

falta! {
    "painel";
    pub fn mudou();
}
