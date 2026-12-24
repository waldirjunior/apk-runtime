// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta do estado do ponto flutuante em x86_64. Os bits de exceção também têm outros números.

use host::falta::parar_no_processador;

pub fn ler_estado() -> u64 {
    parar_no_processador("matematica::ler_estado")
}

pub fn gravar_estado(_novo: u64) {
    parar_no_processador("matematica::gravar_estado")
}
