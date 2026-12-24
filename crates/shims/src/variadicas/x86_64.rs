// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta das entradas variádicas em x86_64. A [`VaList`](super::VaList) também é outra.

#[macro_export]
macro_rules! entrada_variadica {
    ($(#[$atributo:meta])* $visibilidade:vis fn $nome:ident, fixos = $fixos:literal, $destino:path) => {
        $(#[$atributo])*
        ///
        /// # Safety
        /// Chamada só pela ABI do Android, com os argumentos que a implementação lê.
        $visibilidade unsafe extern "C" fn $nome() {
            let _ = ($fixos, $destino as *const ());
            $crate::falta::parar_no_processador(concat!(module_path!(), "::", stringify!($nome)))
        }
    };
}
