// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta da confiança do Windows.

use super::{Certificado, Resumos};
use crate::falta::{falta, parar};

falta! {
    "certificados" com_erro;
    pub fn ler() -> Result<Vec<Certificado>, String>;
}

pub struct DoSistema;

impl Resumos for DoSistema {
    fn md5(_dados: &[u8]) -> [u8; 16] {
        parar("certificados::DoSistema::md5")
    }

    fn sha256(_dados: &[u8]) -> [u8; 32] {
        parar("certificados::DoSistema::sha256")
    }
}
