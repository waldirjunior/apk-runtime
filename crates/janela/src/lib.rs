// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A janela do APK Runtime, a `libjanela` do pacote: o Instalador (`instalador::painel`) na janela do
//! sistema (`host::painel`). O programa do `APK Runtime.app` (`glue/processo/janela.c`) a carrega do
//! Runtime em vigor, e por isso atualizar o Runtime atualiza a janela (ADR 0049).
#![forbid(unsafe_code)]

use std::path::Path;
use std::sync::Arc;

use instalacao::runtime::usar;
use instalador::Resultado;
use instalador::lugares::Opcoes;
use instalador::painel::{ComInstalador, Painel};

host::exportar_janela!(abrir);

fn abrir(runtime: &Path, mut opcoes: Vec<String>, de_teste: bool) -> Resultado<()> {
    let lugares = Opcoes::tirar_de(&mut opcoes)?.lugares()?;
    if let Some(sobra) = opcoes.first() {
        return Err(format!("opção desconhecida: {sobra}"));
    }
    // Enquanto a janela usa o Runtime, ninguém o apaga.
    let _uso = usar(runtime)?;
    let motor = ComInstalador {
        instalador: lugares.instalador(runtime.to_owned()),
        abrir: if de_teste {
            abrir_no_teste
        } else {
            host::painel::abrir_app
        },
    };
    let painel = Painel::novo(motor, host::painel::mudou);
    host::painel::abrir(Arc::new(painel), de_teste).map_err(|e| e.to_string())
}

/// O Lançador que os testes compilam aceita abrir sem aparecer. Passando pelo macOS, ele não receberia a
/// opção.
fn abrir_no_teste(lancador: &Path) -> Resultado<()> {
    let mut app = std::process::Command::new(lancador.join("Contents/MacOS/lancador"))
        .arg("--janela-de-teste")
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .spawn()
        .map_err(|e| format!("{}: {e}", lancador.display()))?;
    std::thread::spawn(move || app.wait());
    Ok(())
}
