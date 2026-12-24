// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta do temporizador dos quadros no Windows.

use std::io;

use crate::falta::Falta;

/// Nenhum existe enquanto [`Temporizador::novo`] falta.
pub enum Temporizador {}

impl Temporizador {
    pub fn novo() -> io::Result<Temporizador> {
        Err(Falta::falta("quadros::Temporizador::novo"))
    }

    pub fn descritor(&self) -> i32 {
        match *self {}
    }

    pub fn armar(&self, _espera_ns: i64, _preciso: bool) -> io::Result<()> {
        match *self {}
    }

    pub fn consumir(&self) -> io::Result<bool> {
        match *self {}
    }
}
