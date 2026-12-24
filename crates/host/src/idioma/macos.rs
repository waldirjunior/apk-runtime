// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O programa que lê as preferências do Mac.

use std::path::Path;
use std::process::{Child, Command, Stdio};

pub const PROGRAMA: &str = "system/bin/preferencias-do-mac";

pub fn iniciar(runtime: &Path) -> Result<Child, String> {
    let programa = runtime.join(PROGRAMA);
    let pasta = std::env::home_dir()
        .ok_or("este usuário não tem pasta pessoal")?
        .join("Library/Preferences");
    Command::new(&programa)
        .arg(pasta)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{}: {e}", programa.display()))
}
