// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que a abertura do app tem do macOS: o Lançador, a biblioteca do processo do app e o ambiente do
//! motor das páginas.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

pub use super::posix::*;

pub fn processo_do_app(runtime: &Path) -> PathBuf {
    runtime.join("system/lib64/libprocesso-do-app.dylib")
}

/// A mesma, pelo rpath do executável `processo-do-app`, no pacote e na pasta do build.
pub fn processo_do_app_ao_lado() -> PathBuf {
    PathBuf::from("@rpath/libprocesso-do-app.dylib")
}

/// Se o app foi aberto pelo Finder ou pelo Dock: quem criou o processo é o launchd.
pub fn sem_terminal() -> bool {
    // SAFETY: getppid não tem pré-condição.
    unsafe { libc::getppid() == 1 }
}

/// O pacote do macOS de que o Chromium tira o identificador das portas em que encontra os processos
/// auxiliares: o do Lançador do app, o único que o perfil deixa.
pub fn escrever_pacote_do_cef(pasta: &Path, pacote: &str) -> std::io::Result<()> {
    let identificador = instalacao::identificador_do_lancador(pacote);
    fs::create_dir_all(pasta)?;
    fs::write(
        pasta.join("Info.plist"),
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
             <plist version=\"1.0\">\n\
             <dict>\n\
             <key>CFBundleIdentifier</key><string>{identificador}</string>\n\
             <key>CFBundlePackageType</key><string>APPL</string>\n\
             <key>LSUIElement</key><true/>\n\
             </dict>\n\
             </plist>\n"
        ),
    )
}

/// Para o motor do WebView, que roda com os processos auxiliares dentro do perfil (ADR 0022).
pub fn ambiente_do_motor(pacote: &Path, temporaria: &Path) -> [(&'static str, OsString); 2] {
    [
        ("APKRUNTIME_PACOTE_DO_SANDBOX", pacote.into()),
        ("MAC_CHROMIUM_TMPDIR", temporaria.into()),
    ]
}

/// O `.app` de que este processo é o executável, se há um.
pub fn pacote_do_executavel() -> Option<PathBuf> {
    let executavel = std::env::current_exe().ok()?.canonicalize().ok()?;
    let app = executavel.ancestors().nth(3)?;
    app.extension()
        .is_some_and(|e| e == "app")
        .then(|| app.to_owned())
}
