// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta do acompanhante no Windows.

use std::fs::File;
use std::io;
use std::process::ChildStdin;
use std::sync::Arc;

use super::Acompanhado;
use crate::falta::{Falta, falta};

pub fn atender(app: Arc<Acompanhado>) -> io::Error {
    drop(app);
    Falta::falta("acompanhante::atender")
}

falta! {
    "acompanhante";
    pub fn pai() -> u32;
    pub fn pedir_o_fim(app: u32);
}

falta! {
    "acompanhante" com_erro;
    pub fn em_arquivo(entrada: ChildStdin) -> io::Result<File>;
}
