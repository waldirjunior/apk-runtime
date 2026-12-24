// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As credenciais de um app no Keychain: cada item é uma senha genérica cujo serviço é o
//! identificador do Lançador do app (ADR 0027). O Instalador só as apaga, na remoção.

use std::path::PathBuf;
use std::process::Command;

use instalacao::identificador_do_lancador;

use crate::Resultado;

/// O Keychain em que os apps guardam as credenciais deles.
pub enum Chaveiro {
    /// O padrão do usuário.
    DoUsuario,
    /// Um arquivo de chaveiro, para os testes.
    Arquivo(PathBuf),
}

/// O código com que o `security` diz que o item não existe.
const NAO_EXISTE: i32 = 44;

/// Apaga todos os itens do app. O `security` apaga um por vez.
pub fn apagar(chaveiro: &Chaveiro, pacote: &str) -> Resultado<()> {
    loop {
        let mut comando = Command::new("/usr/bin/security");
        comando.args([
            "delete-generic-password",
            "-s",
            &identificador_do_lancador(pacote),
        ]);
        if let Chaveiro::Arquivo(arquivo) = chaveiro {
            comando.arg(arquivo);
        }
        let saida = comando.output().map_err(|e| format!("security: {e}"))?;
        match saida.status.code() {
            Some(0) => {}
            Some(NAO_EXISTE) => return Ok(()),
            _ => {
                return Err(format!(
                    "as credenciais de {pacote} no Keychain não foram apagadas: {}",
                    String::from_utf8_lossy(&saida.stderr).trim()
                ));
            }
        }
    }
}
