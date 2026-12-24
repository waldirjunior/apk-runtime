// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta das preferências no Windows.

use std::path::Path;
use std::process::Child;

use crate::falta::falta;

falta! {
    "idioma" com_erro;
    pub fn iniciar(runtime: &Path) -> Result<Child, String>;
}
