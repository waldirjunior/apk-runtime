// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta do cofre no Windows.

use super::{Chave, Chaveiro};
use crate::falta::falta;

falta! {
    "cofre" com_erro;
    pub fn ler(servico: &str, chaveiro: &Chaveiro) -> Result<Chave, String>;
    pub fn criar(servico: &str, chaveiro: &Chaveiro) -> Result<Chave, String>;
    pub fn ler_a_das_versoes(chaveiro: &Chaveiro, pergunta: bool) -> Result<Chave, String>;
    pub fn criar_a_das_versoes(chaveiro: &Chaveiro, pergunta: bool) -> Result<Chave, String>;
}
