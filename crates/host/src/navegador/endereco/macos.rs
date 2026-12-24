// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O endereço como o macOS o lê.

use objc2::rc::autoreleasepool;
use objc2_foundation::{NSString, NSURL};

use super::Lido;

/// O sistema põe o servidor em ASCII e na forma simples: `１２７.0.0.1` sai como `127.0.0.1`.
pub fn ler(endereco: &str) -> Option<Lido> {
    autoreleasepool(|_| {
        let lido = NSURL::URLWithString(&NSString::from_str(endereco))?;
        if lido.user().is_some() || lido.password().is_some() {
            return None;
        }
        Some(Lido {
            esquema: lido.scheme()?.to_string(),
            servidor: lido.host()?.to_string(),
            texto: lido.absoluteString()?.to_string(),
        })
    })
}
