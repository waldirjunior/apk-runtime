// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta do pipe dos endereços no Windows.

use std::fs::File;
use std::io;

use crate::falta::falta;

falta! {
    "navegador" com_erro;
    pub fn sem_sinal(entrada: &File) -> io::Result<()>;
}
