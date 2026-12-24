// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta da fila no Windows.

use std::io;

use crate::falta::Falta;

/// Nenhuma existe enquanto [`Fila::nova`] falta.
pub enum Fila {}

impl Fila {
    pub fn nova() -> io::Result<Fila> {
        Err(Falta::falta("fila::Fila::nova"))
    }

    pub fn descritor(&self) -> i32 {
        match *self {}
    }

    pub fn acordar(&self) -> io::Result<()> {
        match *self {}
    }

    pub fn observar_sinal(&self, _sinal: i32) -> io::Result<()> {
        match *self {}
    }

    pub fn observar_fim(&self, _processo: u32) -> io::Result<()> {
        match *self {}
    }

    pub fn observar_pasta(&self, _descritor: i32, _o_conteudo: bool) -> io::Result<()> {
        match *self {}
    }

    pub fn observar(&mut self, _descritor: i32, _eventos: i32) -> io::Result<()> {
        match *self {}
    }

    pub fn esperar_o_quadro(&self, _espera_ns: i64) -> io::Result<()> {
        match *self {}
    }

    pub fn esperar(&self, _prazo_ms: i32) -> io::Result<Vec<(i32, i32)>> {
        match *self {}
    }
}
