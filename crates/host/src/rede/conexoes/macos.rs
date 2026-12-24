// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os sockets do processo e a identidade de cada um no macOS, pelo `libproc`.

use std::ffi::c_int;

use super::Identidade;
pub use super::posix::*;

/// `PROX_FDTYPE_SOCKET` e `PROC_PIDFDSOCKETINFO`.
const TIPO_SOCKET: u32 = 2;
const INFORMACAO_DO_SOCKET: c_int = 3;
/// O tamanho de `socket_fdinfo` e onde ficam, nela, `soi_protocol` e o `insi_gencnt` dos de internet.
const TAMANHO: usize = 792;
const PROTOCOLO: usize = 180;
const GERACAO: usize = 272;

/// Os sockets que o processo tem abertos.
pub fn sockets() -> Vec<c_int> {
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

pub fn identidade(descritor: c_int) -> Option<Identidade> {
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
