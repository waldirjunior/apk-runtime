// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta da rede no Windows.

use std::net::IpAddr;

use super::{Endereco, Rede};
use crate::falta::falta;

falta! {
    "rede";
    pub fn interface_local() -> String;
    pub fn acompanhar(mudou: impl Fn(Option<Rede>) + 'static);
    pub fn enderecos(interface: &str) -> Vec<Endereco>;
    pub fn todos_os_enderecos() -> Vec<IpAddr>;
}
