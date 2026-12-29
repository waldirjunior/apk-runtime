// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A janela do APK Runtime, a `libjanela` do pacote: o Instalador (`instalador::painel`) na janela do
//! sistema (`host::painel`). O programa do `APK Runtime.app` (`glue/processo/janela.c`) a carrega do
//! Runtime em vigor, e por isso atualizar o Runtime atualiza a janela (ADR 0049). Sem um que sirva, ele a
//! carrega do Runtime que vem dentro do app, e a janela o instala.
#![forbid(unsafe_code)]

use std::path::Path;
use std::sync::Arc;

use instalador::Resultado;
use instalador::lugares::Opcoes;
use instalador::painel::{ComInstalador, Painel};

host::exportar_janela!(abrir);

const FORA_DO_LUGAR: &str =
    "Para ter o APK Runtime entre os seus apps, arraste-o para a pasta Aplicativos.";

fn abrir(do_programa: Option<&Path>, mut opcoes: Vec<String>, de_teste: bool) -> Resultado<()> {
    let lugares = Opcoes::tirar_de(&mut opcoes)?.lugares()?;
    if let Some(sobra) = opcoes.first() {
        return Err(format!("opção desconhecida: {sobra}"));
    }
    let abrir = if de_teste {
        abrir_no_teste
    } else {
        host::painel::abrir_app
    };
    // Aberto direto do arquivo baixado, ou da cópia que o macOS faz do que ninguém arrastou.
    let fora_do_lugar = match do_programa {
        Some(pasta) => {
            host::painel::so_de_leitura(pasta).map_err(|e| format!("{}: {e}", pasta.display()))?
        }
        None => false,
    };
    let motor = ComInstalador::novo(lugares, do_programa.map(Path::to_owned), abrir)?;
    let recado = fora_do_lugar.then(|| FORA_DO_LUGAR.to_owned());
    let painel = Painel::novo(motor, recado, host::painel::mudou);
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
