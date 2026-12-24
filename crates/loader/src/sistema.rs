// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As bibliotecas de sistema do Android (`libc.so`, `libdl.so` e as demais) como o carregador as vê:
//! um nome e uma tabela de símbolos. O código delas está na própria biblioteca do Runtime; os
//! arquivos de mesmo nome em `/system/lib64` são só a fachada que o app lê (`fachada`).

use std::collections::HashMap;

/// Os nomes de que toda biblioteca de sistema depende, por ordem de busca: no Android a `libc` puxa
/// a `libdl`, e as demais puxam a `libc`.
pub const DEPENDENCIAS: [&str; 2] = ["libc.so", "libdl.so"];

/// Um símbolo exportado: o nome e o endereço.
#[derive(Clone, Copy, Debug)]
pub struct Exportado {
    pub nome: &'static str,
    pub endereco: usize,
}

pub struct BibliotecaDeSistema {
    pub nome: &'static str,
    simbolos: HashMap<&'static [u8], usize>,
}

impl BibliotecaDeSistema {
    pub fn nova(nome: &'static str, exportados: impl IntoIterator<Item = Exportado>) -> Self {
        Self {
            nome,
            simbolos: exportados
                .into_iter()
                .map(|e| (e.nome.as_bytes(), e.endereco))
                .collect(),
        }
    }

    pub fn procurar(&self, nome: &[u8]) -> Option<usize> {
        self.simbolos.get(nome).copied()
    }

    /// Os nomes dos símbolos, em ordem.
    pub fn nomes(&self) -> Vec<&'static [u8]> {
        let mut nomes: Vec<_> = self.simbolos.keys().copied().collect();
        nomes.sort_unstable();
        nomes
    }
}
