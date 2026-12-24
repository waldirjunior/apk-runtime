// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As conexões que a rede leva embora. O Android encerra os sockets da rede que caiu e os do endereço
//! que deixou de existir, e quem os usa recebe `ECONNABORTED`. O macOS os deixa meio abertos: um
//! WebSocket parado só descobriria isso no próximo envio, ou nunca.
//!
//! Um programa comum não tem como dar um erro ao socket no macOS. Ele é fechado nos dois sentidos, o que
//! acorda quem espera por ele, e lembrado aqui: a libc de fachada põe o erro do Android no lugar do fim
//! que o kernel passa a dizer.

use std::collections::BTreeSet;
use std::net::IpAddr;
use std::sync::{Mutex, MutexGuard};

#[cfg_attr(target_os = "macos", path = "conexoes/macos.rs")]
#[cfg_attr(target_os = "linux", path = "conexoes/linux.rs")]
#[cfg_attr(target_os = "windows", path = "conexoes/windows.rs")]
mod do_sistema;
#[cfg(unix)]
mod posix;

use do_sistema::{desligar, endereco_local, identidade, sockets};

/// O que distingue um socket de internet de todos os que já houve, no computador inteiro. O descritor
/// não serve: o próximo arquivo aberto pode receber o mesmo.
type Identidade = (u32, u64);

static ENCERRADAS: Mutex<BTreeSet<Identidade>> = Mutex::new(BTreeSet::new());

fn encerradas() -> MutexGuard<'static, BTreeSet<Identidade>> {
    ENCERRADAS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Encerra as conexões do processo em que `perdido` vale para o endereço deste lado.
pub fn encerrar(perdido: impl Fn(IpAddr) -> bool) {
    let perdidas: Vec<(i32, Identidade)> = sockets()
        .into_iter()
        .filter(|&descritor| endereco_local(descritor).is_some_and(&perdido))
        .filter_map(|descritor| Some((descritor, identidade(descritor)?)))
        .collect();
    // Todas antes de fechar a primeira: quem acorda já encontra o motivo, também quando as duas pontas são
    // deste processo e o fim de uma acorda a outra.
    encerradas().extend(perdidas.iter().map(|(_, identidade)| *identidade));
    for (descritor, marcada) in perdidas {
        // O descritor pode ter sido fechado e reusado desde a lista.
        if identidade(descritor) == Some(marcada) {
            desligar(descritor);
        }
    }
}

/// Se foi a rede que encerrou o socket.
pub fn encerrada(descritor: i32) -> bool {
    let encerradas = encerradas();
    !encerradas.is_empty() && identidade(descritor).is_some_and(|i| encerradas.contains(&i))
}
