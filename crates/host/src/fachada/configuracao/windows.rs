// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta do dono das pastas de dados no Windows.

use std::io;
use std::path::Path;

use crate::falta::falta;

falta! {
    "fachada::configuracao" com_erro;
    pub fn dar_ao_grupo_do_processo(pasta: &Path) -> io::Result<()>;
}
