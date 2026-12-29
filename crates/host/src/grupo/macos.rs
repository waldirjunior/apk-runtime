// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O grupo de processos no macOS, com a memória que ele conta para cada um.

use std::ffi::{c_int, c_void};

#[path = "posix.rs"]
mod posix;
pub use posix::{a_parte, encerrar, existe, pedir_o_fim};

/// `rusage_info_v0`, de <sys/resource.h>.
#[repr(C)]
#[derive(Default)]
struct Consumo {
    uuid: [u8; 16],
    tempo_e_paginas: [u64; 6],
    residente: u64,
    /// O que o Monitor de Atividade mostra como a memória do processo.
    do_processo: u64,
    comeco_e_fim: [u64; 2],
}

const RUSAGE_INFO_V0: c_int = 0;
/// Quantos processos do grupo se contam. O desenho de um ícone tem três.
const MAIS_PROCESSOS: usize = 64;

unsafe extern "C" {
    fn proc_listpgrppids(grupo: c_int, processos: *mut c_void, tamanho: c_int) -> c_int;
    fn proc_pid_rusage(processo: c_int, versao: c_int, consumo: *mut c_void) -> c_int;
}

pub fn memoria(grupo: u32) -> Result<u64, String> {
    let mut processos: [c_int; MAIS_PROCESSOS] = [0; MAIS_PROCESSOS];
    // SAFETY: a lista tem o tamanho dito.
    let quantos = unsafe {
        proc_listpgrppids(
            grupo as c_int,
            processos.as_mut_ptr().cast(),
            size_of_val(&processos) as c_int,
        )
    };
    let quantos =
        usize::try_from(quantos).map_err(|_| std::io::Error::last_os_error().to_string())?;
    let processos = processos.iter().take(quantos);
    Ok(processos
        .map(|processo| {
            let mut consumo = Consumo::default();
            // SAFETY: a versão 0 escreve um `Consumo`. O processo que já saiu não escreve nada, e conta zero.
            unsafe { proc_pid_rusage(*processo, RUSAGE_INFO_V0, (&raw mut consumo).cast()) };
            consumo.do_processo
        })
        .sum())
}
