// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Grava os arquivos de `/system/lib64` das bibliotecas de sistema do Android (`fachada_elf`), pelas
//! tabelas de símbolos que o próprio loader usa.
//!
//!   gerar-fachada-de-sistema PASTA

use std::path::Path;

use loader::fachada_elf::gerar;
use loader::processo::bibliotecas_de_sistema;

fn main() -> Result<(), String> {
    let pasta = std::env::args().nth(1).ok_or("falta a pasta de destino")?;
    for biblioteca in bibliotecas_de_sistema() {
        let destino = Path::new(&pasta).join(biblioteca.nome);
        let nomes = biblioteca.nomes();
        std::fs::write(&destino, gerar(biblioteca.nome, &nomes))
            .map_err(|e| format!("{}: {e}", destino.display()))?;
        println!("{}: {} símbolos", biblioteca.nome, nomes.len());
    }
    Ok(())
}
