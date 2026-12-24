// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta do sandbox no Windows. Sem ele, o app não abre.

use super::Alcance;
use crate::falta::falta;

falta! {
    "sandbox" com_erro;
    pub fn aplicar(alcance: &Alcance) -> Result<(), String>;
}
