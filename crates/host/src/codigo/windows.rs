// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta da conferência do código no Windows.

use std::io;
use std::path::Path;

use crate::falta::falta;

falta! {
    "codigo" com_erro;
    pub fn mapear(caminho: &Path) -> io::Result<bool>;
}
