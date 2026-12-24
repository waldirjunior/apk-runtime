// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A memória do processo no macOS: o mapa dela e a leitura segura, pelo Mach.

use std::ffi::c_void;

use super::super::{Resultado, conferir, erro};
pub use super::posix::*;
use super::{Conselho, Regiao};

unsafe extern "C" {
    static mach_task_self_: libc::mach_port_t;
    /// De `mach/mach_vm.h`.
    fn mach_vm_read_overwrite(
        tarefa: libc::mach_port_t,
        endereco: u64,
        tamanho: u64,
        destino: u64,
        lidos: *mut u64,
    ) -> libc::kern_return_t;
    fn mach_vm_region_recurse(
        tarefa: libc::mach_port_t,
        endereco: *mut u64,
        tamanho: *mut u64,
        profundidade: *mut u32,
        informacao: *mut InformacaoDaRegiao,
        quantos: *mut u32,
    ) -> libc::kern_return_t;
}

/// `vm_region_submap_short_info_data_64_t`, de `mach/vm_region.h`.
#[repr(C, packed(4))]
#[derive(Clone, Copy, Default)]
struct InformacaoDaRegiao {
    protecao: i32,
    protecao_maxima: i32,
    heranca: u32,
    deslocamento: u64,
    etiqueta: u32,
    referencias: u32,
    sombras: u16,
    paginador_externo: u8,
    compartilhamento: u8,
    submapa: u32,
    comportamento: i32,
    objeto: u32,
    travas: u16,
    marcas: u16,
}

/// # Safety
/// Com `Livre`, o conteúdo da faixa não é mais usado.
pub unsafe fn aconselhar(endereco: usize, tamanho: usize, conselho: Conselho) -> Resultado<()> {
    let conselho = match conselho {
        Conselho::Normal => libc::MADV_NORMAL,
        Conselho::Aleatorio => libc::MADV_RANDOM,
        Conselho::Sequencial => libc::MADV_SEQUENTIAL,
        Conselho::VaiPrecisar => libc::MADV_WILLNEED,
        Conselho::Livre => libc::MADV_FREE,
    };
    // SAFETY: pelo contrato da função.
    conferir(unsafe { libc::madvise(endereco as *mut c_void, tamanho, conselho) }).map(drop)
}

/// A região que contém o endereço, ou a primeira depois dele.
pub fn regiao(endereco: usize) -> Option<Regiao> {
    /// `VM_INHERIT_SHARE`: a do que foi mapeado com `MAP_SHARED`, mesmo que só este processo o tenha.
    const HERANCA_COMPARTILHADA: u32 = 0;
    let mut inicio = endereco as u64;
    let mut tamanho = 0u64;
    let mut profundidade = 0u32;
    loop {
        let mut informacao = InformacaoDaRegiao::default();
        let mut quantos = (size_of::<InformacaoDaRegiao>() / size_of::<u32>()) as u32;
        // SAFETY: as saídas são variáveis locais, e `quantos` diz o tamanho da informação.
        let resultado = unsafe {
            mach_vm_region_recurse(
                mach_task_self_,
                &mut inicio,
                &mut tamanho,
                &mut profundidade,
                &mut informacao,
                &mut quantos,
            )
        };
        if resultado != libc::KERN_SUCCESS {
            return None;
        }
        if informacao.submapa != 0 {
            profundidade += 1;
            continue;
        }
        return Some(Regiao {
            inicio: inicio as usize,
            fim: (inicio + tamanho) as usize,
            protecao: informacao.protecao,
            anonima: informacao.paginador_externo == 0
                && informacao.heranca != HERANCA_COMPARTILHADA,
        });
    }
}

/// Copia a memória do próprio processo em `origem` para `destino` sem derrubar o processo se ela não
/// puder ser lida.
pub fn ler(origem: usize, destino: &mut [u8]) -> Resultado<()> {
    let mut lidos = 0u64;
    // SAFETY: o destino é uma fatia gravável; a origem é conferida pelo kernel, que devolve erro.
    let resultado = unsafe {
        mach_vm_read_overwrite(
            mach_task_self_,
            origem as u64,
            destino.len() as u64,
            destino.as_mut_ptr() as u64,
            &mut lidos,
        )
    };
    if resultado == libc::KERN_SUCCESS && lidos == destino.len() as u64 {
        Ok(())
    } else {
        Err(erro::EFAULT)
    }
}
