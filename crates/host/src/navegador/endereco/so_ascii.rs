// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O endereço nos sistemas em que o Runtime ainda não usa o leitor do próprio sistema: sai como veio.
//! Um servidor com letra fora do ASCII, que o leitor do sistema poria noutra forma, é recusado pela
//! conferência.

use super::Lido;

pub fn ler(endereco: &str) -> Option<Lido> {
    let (esquema, resto) = endereco.split_once("://")?;
    let servidor = resto.split(['/', '?', '#']).next()?;
    let sem_porta = match servidor.rsplit_once(':') {
        Some((nome, porta)) if porta.bytes().all(|b| b.is_ascii_digit()) => nome,
        _ => servidor,
    };
    Some(Lido {
        esquema: esquema.to_owned(),
        servidor: sem_porta.to_owned(),
        texto: endereco.to_owned(),
    })
}
