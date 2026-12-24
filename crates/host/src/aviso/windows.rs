// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta do aviso no Windows.

use crate::falta::falta;

falta! {
    "aviso";
    pub fn mostrar(titulo: &str, texto: &str);
    pub fn mostrar_e_esperar(titulo: &str, texto: &str);
}
