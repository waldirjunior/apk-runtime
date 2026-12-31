// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A reserva no Linux. Nenhuma página nasce nem fica gravável e executável ao mesmo tempo: a
//! reserva nasce `PROT_READ | PROT_EXEC`, e [`gravar_codigo`] troca temporariamente a faixa para
//! `PROT_READ | PROT_WRITE` durante a cópia e devolve `PROT_READ | PROT_EXEC` ao final.
//!
//! Onde a página do kernel é menor que [`PAGINA`](super::PAGINA) (4 KB em x86_64), [`reservar`]
//! alinha a base a 16 KB descartando as sobras nas pontas com `munmap`.

use std::io;
use std::ptr::NonNull;

use super::PAGINA;
pub use super::posix::*;
use crate::sistema::memoria;

/// Páginas de código novas, zeradas, contínuas e alinhadas a [`PAGINA`] (16 KB).
pub fn reservar(tamanho: usize) -> io::Result<NonNull<u8>> {
    let pagina_do_so = memoria::tamanho_da_pagina();
    let extra = PAGINA.saturating_sub(pagina_do_so);
    let total = tamanho
        .checked_add(extra)
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    // SAFETY: mapeamento anônimo novo sem endereço pedido; nasce só de leitura e execução (W^X).
    let bruto = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            total,
            libc::PROT_READ | libc::PROT_EXEC,
            libc::MAP_PRIVATE | libc::MAP_ANON,
            -1,
            0,
        )
    };
    if bruto == libc::MAP_FAILED {
        return Err(io::Error::last_os_error());
    }
    let inicio = bruto as usize;
    let alinhado = inicio.next_multiple_of(PAGINA);
    let antes = alinhado - inicio;
    if antes > 0 {
        // SAFETY: trecho inicial da reserva recém-criada, múltiplo da página do SO.
        unsafe { libc::munmap(bruto, antes) };
    }
    let depois = (inicio + total) - (alinhado + tamanho);
    if depois > 0 {
        // SAFETY: trecho final da reserva recém-criada, múltiplo da página do SO.
        unsafe { libc::munmap((alinhado + tamanho) as *mut libc::c_void, depois) };
    }
    NonNull::new(alinhado as *mut u8)
        .ok_or_else(|| io::Error::from(io::ErrorKind::AddrNotAvailable))
}

/// Copia para um trecho de código sem deixá-lo gravável e executável ao mesmo tempo, e garante que
/// o processador veja as instruções novas.
///
/// # Safety
/// O trecho é de código de uma reserva, cabe nela, e nenhuma thread o executa durante a gravação.
pub unsafe fn gravar_codigo(alvo: *mut u8, bytes: &[u8]) -> io::Result<()> {
    if bytes.is_empty() {
        return Ok(());
    }
    let pagina = memoria::tamanho_da_pagina();
    let inicio = (alvo as usize) & !(pagina - 1);
    let fim = (alvo as usize + bytes.len())
        .checked_next_multiple_of(pagina)
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    let extensao = fim - inicio;
    // SAFETY: nenhuma thread executa este trecho pelo contrato da função; tira EXEC antes de abrir
    // WRITE para manter W^X.
    if unsafe {
        libc::mprotect(
            inicio as *mut libc::c_void,
            extensao,
            libc::PROT_READ | libc::PROT_WRITE,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: `alvo` cabe na faixa agora gravável e não se sobrepõe a `bytes`.
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), alvo, bytes.len()) };
    // SAFETY: devolve o trecho a leitura e execução (sem escrita); a chamada ao kernel também
    // serializa a visibilidade das instruções novas em x86_64.
    let restaurado = unsafe {
        libc::mprotect(
            inicio as *mut libc::c_void,
            extensao,
            libc::PROT_READ | libc::PROT_EXEC,
        )
    };
    if restaurado != 0 {
        return Err(io::Error::last_os_error());
    }
    #[cfg(target_arch = "aarch64")]
    {
        unsafe extern "C" {
            fn __clear_cache(inicio: *mut libc::c_void, fim: *mut libc::c_void);
        }
        // SAFETY: faixa válida gravada acima.
        unsafe { __clear_cache(alvo.cast(), alvo.add(bytes.len()).cast()) };
    }
    Ok(())
}

/// Deixa só para leitura um trecho de dados. Recusa trechos que tenham páginas de código
/// (`PROT_EXEC`), como o macOS recusa em `MAP_JIT`.
///
/// # Safety
/// O trecho é de uma reserva.
pub unsafe fn proteger(alvo: *mut u8, tamanho: usize) -> io::Result<()> {
    let mut cursor = alvo as usize;
    let fim = cursor
        .checked_add(tamanho)
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
    while cursor < fim {
        let Some(regiao) = memoria::regiao(cursor) else {
            return Err(io::Error::from_raw_os_error(libc::ENOMEM));
        };
        if regiao.inicio > cursor {
            return Err(io::Error::from_raw_os_error(libc::ENOMEM));
        }
        if regiao.protecao & libc::PROT_EXEC != 0 {
            return Err(io::Error::from_raw_os_error(libc::EACCES));
        }
        cursor = regiao.fim.min(fim);
    }
    // SAFETY: pelo contrato da função, e confirmado acima como trecho sem permissão de execução.
    if unsafe { libc::mprotect(alvo.cast(), tamanho, libc::PROT_READ) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
