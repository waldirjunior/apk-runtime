// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta da rede do Instalador no Windows.

use super::{Pedido, Receber, Resposta};
use crate::falta::falta;

falta! {
    "transferencia" com_erro;
    pub fn pedir(pedido: &Pedido, receber: &mut Receber) -> Result<Resposta, String>;
}
