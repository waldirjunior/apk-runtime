// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta da troca de duas pastas e de saber se um item sai do lugar, e o que protege um item do disco contra o próprio dono, no Windows: a marca de só leitura.

use std::fs;
use std::io;
use std::path::Path;

use crate::falta::falta;

falta! {
    "pastas" com_erro;
    pub fn trocar(uma: &Path, outra: &Path) -> io::Result<()>;
    pub fn ligar(alvo: &Path, link: &Path) -> io::Result<()>;
    pub fn conferir_que_sai(caminho: &Path) -> io::Result<()>;
}

/// Tira a marca de só leitura do item. Se não der, é a remoção que diz o erro.
pub fn liberar(caminho: &Path, _pasta: bool) {
    if let Ok(atributos) = fs::symlink_metadata(caminho) {
        let mut permissoes = atributos.permissions();
        permissoes.set_readonly(false);
        let _ = fs::set_permissions(caminho, permissoes);
    }
}
