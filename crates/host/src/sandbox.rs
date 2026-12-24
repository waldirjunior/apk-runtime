// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O sandbox de um app (ADR 0029): um perfil do próprio Runtime, que o processo do app aplica a si
//! mesmo antes de carregar a VM. Vale até o fim do processo, e os processos filhos o herdam.

use std::path::{Path, PathBuf};

#[cfg_attr(target_os = "macos", path = "sandbox/macos.rs")]
#[cfg_attr(target_os = "linux", path = "sandbox/linux.rs")]
#[cfg_attr(target_os = "windows", path = "sandbox/windows.rs")]
mod do_sistema;

pub use do_sistema::aplicar;

/// O que o processo do app alcança. Os caminhos são os reais, sem link no meio: é por eles que o
/// macOS compara.
pub struct Alcance<'a> {
    pub runtime: &'a Path,
    pub instalacao: &'a Path,
    pub temporaria: &'a Path,
    pub lancador: &'a Path,
    pub pacote: &'a str,
    /// Pastas a mais, só para leitura, que as opções dos testes mostram ao app.
    pub leitura: &'a [PathBuf],
    /// Se outro programa do Mac, com a permissão do usuário, lê e aciona a janela.
    pub acessibilidade: bool,
}
