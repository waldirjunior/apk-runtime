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
use std::ffi::c_int;
use std::net::IpAddr;
use std::sync::{Mutex, MutexGuard};

use crate::exportacoes_da_rede::endereco_local;

/// `PROX_FDTYPE_SOCKET` e `PROC_PIDFDSOCKETINFO`.
const TIPO_SOCKET: u32 = 2;
const INFORMACAO_DO_SOCKET: c_int = 3;
/// O tamanho de `socket_fdinfo` e onde ficam, nela, `soi_protocol` e o `insi_gencnt` dos de internet.
const TAMANHO: usize = 792;
const PROTOCOLO: usize = 180;
const GERACAO: usize = 272;

/// O que distingue um socket de internet de todos os que já houve, no computador inteiro. O descritor
/// não serve: o próximo arquivo aberto pode receber o mesmo.
type Identidade = (u32, u64);

static ENCERRADAS: Mutex<BTreeSet<Identidade>> = Mutex::new(BTreeSet::new());

fn encerradas() -> MutexGuard<'static, BTreeSet<Identidade>> {
    ENCERRADAS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Encerra as conexões do processo em que `perdido` vale para o endereço deste lado.
pub fn encerrar(perdido: impl Fn(IpAddr) -> bool) {
    for descritor in sockets() {
        if endereco_local(descritor).is_some_and(&perdido)
            && let Some(identidade) = identidade(descritor)
        {
            // Antes de fechar: quem acorda já encontra o motivo.
            encerradas().insert(identidade);
            // Um sentido por vez: se o outro lado já fechou o dele, o SHUT_RDWR do macOS falha na leitura
            // e deixa a escrita aberta.
            for sentido in [libc::SHUT_RD, libc::SHUT_WR] {
                // SAFETY: shutdown não recebe ponteiro. O que não está conectado não muda.
                unsafe { libc::shutdown(descritor, sentido) };
            }
        }
    }
}

/// Se foi a rede que encerrou o socket.
pub fn encerrada(descritor: c_int) -> bool {
    let encerradas = encerradas();
    !encerradas.is_empty() && identidade(descritor).is_some_and(|i| encerradas.contains(&i))
}

fn sockets() -> Vec<c_int> {
    const ITEM: usize = size_of::<libc::proc_fdinfo>();
    // Folga para o que outra thread abrir entre as duas perguntas.
    const FOLGA: usize = 32;
    // SAFETY: sem saída, a função só diz o tamanho; depois, escreve no máximo o tamanho da lista.
    unsafe {
        let eu = libc::getpid();
        let tamanho =
            libc::proc_pidinfo(eu, libc::PROC_PIDLISTFDS, 0, std::ptr::null_mut(), 0).max(0);
        let mut lista: Vec<libc::proc_fdinfo> = Vec::with_capacity(tamanho as usize / ITEM + FOLGA);
        let escritos = libc::proc_pidinfo(
            eu,
            libc::PROC_PIDLISTFDS,
            0,
            lista.as_mut_ptr().cast(),
            (lista.capacity() * ITEM) as c_int,
        );
        lista.set_len(escritos.max(0) as usize / ITEM);
        lista
            .iter()
            .filter(|d| d.proc_fdtype == TIPO_SOCKET)
            .map(|d| d.proc_fd)
            .collect()
    }
}

fn identidade(descritor: c_int) -> Option<Identidade> {
    let mut informacao = [0_u8; TAMANHO];
    // SAFETY: a função escreve no máximo o tamanho dito.
    let escritos = unsafe {
        libc::proc_pidfdinfo(
            libc::getpid(),
            descritor,
            INFORMACAO_DO_SOCKET,
            informacao.as_mut_ptr().cast(),
            TAMANHO as c_int,
        )
    };
    let protocolo = informacao[PROTOCOLO..].first_chunk()?;
    let geracao = informacao[GERACAO..].first_chunk()?;
    (escritos == TAMANHO as c_int)
        .then(|| (u32::from_ne_bytes(*protocolo), u64::from_ne_bytes(*geracao)))
}
