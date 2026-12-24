// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta dos relógios no Windows.

use std::time::Duration;

use super::super::Resultado;
use crate::falta::falta;

falta! {
    "sistema::tempo";
    pub fn monotonico_ns() -> i64;
    pub fn ler(relogio_android: i32) -> Resultado<(i64, i64)>;
    pub fn dormir(tempo: Duration) -> Result<(), (i32, Duration)>;
}
