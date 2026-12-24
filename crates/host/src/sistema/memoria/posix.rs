// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O alocador e os mapeamentos do POSIX. O `MAP_NORESERVE` não é dele, mas é só um conselho.

use std::ffi::c_void;

use super::super::{Resultado, conferir, conferir_codigo, ultimo_erro};
use super::Pedido;

/// # Safety
/// O bloco devolvido é liberado por [`liberar`]; nulo se faltar memória.
pub unsafe fn alocar(tamanho: usize) -> *mut c_void {
    // SAFETY: malloc não tem pré-condição.
    unsafe { libc::malloc(tamanho) }
}

/// # Safety
/// Como [`alocar`].
pub unsafe fn alocar_zerado(quantos: usize, tamanho: usize) -> *mut c_void {
    // SAFETY: calloc não tem pré-condição e confere o estouro da multiplicação.
    unsafe { libc::calloc(quantos, tamanho) }
}

/// # Safety
/// `bloco` é nulo ou veio deste alocador e não foi liberado.
pub unsafe fn realocar(bloco: *mut c_void, tamanho: usize) -> *mut c_void {
    // SAFETY: pelo contrato da função.
    unsafe { libc::realloc(bloco, tamanho) }
}

/// # Safety
/// Como em [`realocar`].
pub unsafe fn liberar(bloco: *mut c_void) {
    // SAFETY: pelo contrato da função.
    unsafe { libc::free(bloco) }
}

/// Um bloco alinhado, liberado por [`liberar`].
pub fn alocar_alinhado(alinhamento: usize, tamanho: usize) -> Resultado<*mut c_void> {
    let mut bloco = std::ptr::null_mut();
    // SAFETY: o endereço de saída é o da variável local.
    conferir_codigo(unsafe { libc::posix_memalign(&mut bloco, alinhamento, tamanho) })?;
    Ok(bloco)
}

pub fn tamanho_da_pagina() -> usize {
    // SAFETY: sysconf não tem pré-condição, e o nome é do POSIX.
    unsafe { libc::sysconf(libc::_SC_PAGESIZE) as usize }
}

/// # Safety
/// Com `fixo`, a faixa pedida é de quem chama e nada mais a usa.
pub unsafe fn mapear(pedido: &Pedido) -> Resultado<usize> {
    let mut opcoes = if pedido.compartilhado {
        libc::MAP_SHARED
    } else {
        libc::MAP_PRIVATE
    };
    for (pedida, opcao) in [
        (pedido.fixo, libc::MAP_FIXED),
        (pedido.sem_reserva, libc::MAP_NORESERVE),
        (pedido.descritor.is_none(), libc::MAP_ANON),
    ] {
        if pedida {
            opcoes |= opcao;
        }
    }
    // SAFETY: sem `fixo`, o sistema escolhe uma faixa livre; com ele, vale o contrato da função.
    let endereco = unsafe {
        libc::mmap(
            pedido.endereco as *mut c_void,
            pedido.tamanho,
            pedido.protecao,
            opcoes,
            pedido.descritor.unwrap_or(-1),
            pedido.deslocamento,
        )
    };
    if endereco == libc::MAP_FAILED {
        Err(ultimo_erro())
    } else {
        Ok(endereco as usize)
    }
}

/// # Safety
/// A faixa é de quem chama e nada mais a usa.
pub unsafe fn desmapear(endereco: usize, tamanho: usize) -> Resultado<()> {
    // SAFETY: pelo contrato da função.
    conferir(unsafe { libc::munmap(endereco as *mut c_void, tamanho) }).map(drop)
}

/// # Safety
/// Nada depende da proteção que a faixa tinha.
pub unsafe fn proteger(endereco: usize, tamanho: usize, protecao: i32) -> Resultado<()> {
    // SAFETY: pelo contrato da função.
    conferir(unsafe { libc::mprotect(endereco as *mut c_void, tamanho, protecao) }).map(drop)
}

pub fn travar(endereco: usize, tamanho: usize) -> Resultado<()> {
    // SAFETY: mlock não muda o conteúdo; endereço inválido volta como erro.
    conferir(unsafe { libc::mlock(endereco as *const c_void, tamanho) }).map(drop)
}

pub fn destravar(endereco: usize, tamanho: usize) -> Resultado<()> {
    // SAFETY: como em `travar`.
    conferir(unsafe { libc::munlock(endereco as *const c_void, tamanho) }).map(drop)
}
