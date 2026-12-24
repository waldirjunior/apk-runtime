// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta dos descritores no Windows: a tabela que dá um número a cada arquivo, pipe e socket.

use std::io;

use crate::falta::{Falta, falta};

#[derive(Debug)]
pub struct Descritor(());

impl Descritor {
    pub fn try_clone(&self) -> io::Result<Descritor> {
        Err(Falta::falta("descritores::Descritor::try_clone"))
    }
}

falta! {
    "descritores";
    pub fn numero(descritor: &Descritor) -> i32;
    pub fn duplicar(descritor: i32) -> Result<i32, i32>;
    pub fn fechar(descritor: i32);
}
