// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A marca de quarentena, que o macOS põe no que vem da internet. A cópia de um arquivo a herda, e o
//! macOS recusa o programa e a biblioteca com ela que não tenham notarização. O Instalador a tira só do que
//! ele mesmo criou, depois de a pessoa ter autorizado o programa que o roda.

use std::path::Path;
use std::process::Command;

use crate::{Resultado, rodar};

/// Tira a marca de tudo o que há na pasta. Nos outros sistemas não há o que tirar.
pub fn tirar(pasta: &Path) -> Resultado<()> {
    if !cfg!(target_os = "macos") {
        return Ok(());
    }
    rodar(
        Command::new("/usr/bin/xattr")
            .args(["-r", "-d", "com.apple.quarantine"])
            .arg(pasta),
    )
}
