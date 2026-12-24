// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta do acompanhante no Linux: a abertura dos endereços.

use std::io;
use std::sync::Arc;

use super::Acompanhado;
pub use super::posix::*;
use crate::falta::Falta;

pub fn atender(app: Arc<Acompanhado>) -> io::Error {
    drop(app);
    Falta::falta("acompanhante::atender")
}
