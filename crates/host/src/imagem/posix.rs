// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! As trocas de páginas da reserva no POSIX.

use std::io;
use std::ptr::NonNull;

use super::Acesso;

/// # Safety
/// O trecho é de uma reserva, e nada mais o usa.
pub unsafe fn trocar(alvo: *mut u8, tamanho: usize, acesso: Acesso) -> io::Result<()> {
    let protecao = match acesso {
        Acesso::Dados => libc::PROT_READ | libc::PROT_WRITE,
        Acesso::Nenhum => libc::PROT_NONE,
    };
    // SAFETY: MAP_FIXED troca só as páginas do trecho, que é de quem chama; o kernel recusa um início
    // fora do limite de página.
    let obtido = unsafe {
        libc::mmap(
            alvo.cast(),
            tamanho,
            protecao,
            libc::MAP_PRIVATE | libc::MAP_ANON | libc::MAP_FIXED,
            -1,
            0,
        )
    };
    if obtido == libc::MAP_FAILED {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// # Safety
/// O trecho é de uma reserva, e nada mais o usa.
pub unsafe fn soltar(base: NonNull<u8>, tamanho: usize) {
    // SAFETY: pelo contrato da função.
    unsafe { libc::munmap(base.as_ptr().cast(), tamanho) };
}
