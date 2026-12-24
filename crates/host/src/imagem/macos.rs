// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A reserva no macOS, que só executa código sem assinatura em memória `MAP_JIT` (exceção `allow-jit`
//! do hardened runtime, a única que o Runtime pede). O `MAP_JIT` não aceita endereço pedido, e o kernel
//! aceita por cima dele um mapeamento comum (`MAP_FIXED`). No Apple Silicon, a permissão de escrita dele
//! é por thread.

use std::io;
use std::ptr::NonNull;

pub use super::posix::*;

unsafe extern "C" {
    fn pthread_jit_write_protect_np(protegido: libc::c_int);
    fn sys_icache_invalidate(inicio: *mut libc::c_void, tamanho: libc::size_t);
}

/// Páginas de código novas, zeradas, em múltiplo de página.
pub fn reservar(tamanho: usize) -> io::Result<NonNull<u8>> {
    // SAFETY: mapeamento novo, sem endereço pedido.
    let base = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            tamanho,
            libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC,
            libc::MAP_PRIVATE | libc::MAP_ANON | libc::MAP_JIT,
            -1,
            0,
        )
    };
    if base == libc::MAP_FAILED {
        return Err(io::Error::last_os_error());
    }
    NonNull::new(base.cast()).ok_or_else(|| io::Error::from(io::ErrorKind::AddrNotAvailable))
}

/// Copia para um trecho de código e o deixa pronto para executar em qualquer thread.
///
/// # Safety
/// O trecho é de código de uma reserva, cabe nela, e nenhuma thread o executa durante a gravação.
pub unsafe fn gravar_codigo(alvo: *mut u8, bytes: &[u8]) -> io::Result<()> {
    // SAFETY: a permissão de escrita vale só para esta thread, que entre as duas chamadas só
    // copia bytes, sem executar nada de uma reserva; o trecho cabe na reserva.
    unsafe {
        pthread_jit_write_protect_np(0);
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), alvo, bytes.len());
        pthread_jit_write_protect_np(1);
        sys_icache_invalidate(alvo.cast(), bytes.len());
    }
    Ok(())
}

/// Deixa só para leitura um trecho de dados. O kernel recusa o de código, que é `MAP_JIT`.
///
/// # Safety
/// O trecho é de uma reserva.
pub unsafe fn proteger(alvo: *mut u8, tamanho: usize) -> io::Result<()> {
    // SAFETY: pelo contrato da função.
    if unsafe { libc::mprotect(alvo.cast(), tamanho, libc::PROT_READ) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
