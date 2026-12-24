// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O estado do ponto flutuante em arm64, o FPSR.

use std::arch::asm;

pub fn ler_estado() -> u64 {
    let valor: u64;
    // SAFETY: ler o registrador de estado do ponto flutuante não tem efeito.
    unsafe { asm!("mrs {}, fpsr", out(reg) valor, options(nomem, nostack, preserves_flags)) };
    valor
}

pub fn gravar_estado(novo: u64) {
    // SAFETY: só muda o estado do ponto flutuante desta thread, a pedido de quem chama.
    unsafe { asm!("msr fpsr, {}", in(reg) novo, options(nomem, nostack, preserves_flags)) };
}
