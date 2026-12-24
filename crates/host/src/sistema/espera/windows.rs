// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta da espera por endereço no Windows.

use std::sync::atomic::AtomicU32;
use std::time::Duration;

use super::Fim;
use crate::falta::falta;

falta! {
    "sistema::espera";
    pub fn esperar(endereco: &AtomicU32, esperado: u32, limite: Option<Duration>) -> Fim;
    pub fn acordar(endereco: *const AtomicU32);
    pub fn acordar_todas(endereco: *const AtomicU32);
}
