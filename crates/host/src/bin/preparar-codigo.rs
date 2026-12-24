// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Faz o macOS conferir o código de um Runtime antes de um app precisar dele (`host::codigo`). Quem o roda
//! é o `apk-runtime runtime instalar`.

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let argumentos: Vec<_> = std::env::args_os().skip(1).collect();
    let [pasta] = argumentos.as_slice() else {
        eprintln!("uso: preparar-codigo PASTA");
        return ExitCode::from(2);
    };
    match host::codigo::preparar(Path::new(pasta)) {
        Ok(_) => ExitCode::SUCCESS,
        Err(erro) => {
            eprintln!("preparar-codigo: {erro}");
            ExitCode::FAILURE
        }
    }
}
