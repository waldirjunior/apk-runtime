// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! De onde o carregador lê as bibliotecas (guardrail G6): só da Instalação do app. Os nomes de
//! `/system/lib64` são das bibliotecas de sistema, que não são lidas de arquivo; qualquer outro
//! caminho é recusado.

use std::borrow::Borrow;

use host::fachada::Fachada;

/// A pasta das bibliotecas de sistema no Android.
pub const PASTA_DO_SISTEMA: &str = "/system/lib64";

/// Uma biblioteca lida.
pub struct Biblioteca {
    /// O caminho do Android, sem `.`, `..` nem link simbólico: a identidade da biblioteca.
    pub caminho: String,
    pub bytes: Vec<u8>,
}

/// A fonte das bibliotecas do app.
pub trait Arquivos: Send + Sync {
    /// O caminho canônico do Android do arquivo, ou o motivo da recusa.
    fn canonico(&self, caminho: &str) -> Result<String, String>;

    fn ler(&self, caminho: &str) -> Result<Biblioteca, String>;

    /// As pastas em que uma biblioteca pedida só pelo nome é procurada.
    fn pastas(&self) -> Vec<String>;
}

/// As bibliotecas da Instalação, pela fachada de sistema de arquivos.
pub struct ArquivosDaInstalacao<F>(pub F);

impl<F: Borrow<Fachada> + Send + Sync> Arquivos for ArquivosDaInstalacao<F> {
    fn canonico(&self, caminho: &str) -> Result<String, String> {
        self.0
            .borrow()
            .biblioteca_do_app(caminho)
            .map(|(_, android)| android)
            .map_err(|motivo| motivo.to_string())
    }

    fn ler(&self, caminho: &str) -> Result<Biblioteca, String> {
        let (hospedeiro, android) = self
            .0
            .borrow()
            .biblioteca_do_app(caminho)
            .map_err(|motivo| motivo.to_string())?;
        // A mensagem não leva o caminho do hospedeiro, que o app não vê (ADR 0012).
        let bytes = std::fs::read(hospedeiro).map_err(|e| e.kind().to_string())?;
        Ok(Biblioteca {
            caminho: android,
            bytes,
        })
    }

    fn pastas(&self) -> Vec<String> {
        self.0
            .borrow()
            .pasta_de_bibliotecas()
            .map(str::to_owned)
            .into_iter()
            .collect()
    }
}
