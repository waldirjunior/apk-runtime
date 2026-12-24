// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Imprime os símbolos que os shims exportam, um por linha: biblioteca e nome, separados por
//! tabulação. É a entrada de `scripts/cobertura-dos-shims`.

fn main() {
    for biblioteca in shims::bibliotecas() {
        for exportacao in shims::exportacoes(biblioteca).unwrap_or_default() {
            println!("{biblioteca}\t{}", exportacao.nome);
        }
    }
}
