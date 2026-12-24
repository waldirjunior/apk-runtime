// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta da libc de fachada no Linux. Os atributos estendidos têm outra assinatura lá, e as
//! exportações deles não existem: quem as pedir não liga.

use std::ffi::c_char;

use crate::falta::falta;

falta! {
    "exportacoes_da_libc";
    pub fn ambiente() -> *mut *mut c_char;
}
