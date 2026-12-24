// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta do canal de entrada no Windows.

use std::io;

use crate::descritores::Descritor;
use crate::falta::falta;

falta! {
    "entrada" com_erro;
    pub fn par() -> io::Result<[Descritor; 2]>;
}
