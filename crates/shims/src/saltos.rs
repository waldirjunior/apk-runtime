// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `setjmp` e `longjmp`. O `jmp_buf` do Android tem 32 palavras; o do macOS, 48: usar as funções do
//! hospedeiro escreveria fora do bloco do app.
//!
//! O bloco guarda uma marca com o bit de "máscara salva", a máscara de sinais, x19 a x30, sp e d8 a
//! d15, os registradores que a ABI manda preservar.

use host::sistema::sinais::{self, Mudanca};

use crate::exportacao::{Exportacao, tabela};
use crate::registro;

/// A marca de um bloco preenchido. O bit mais baixo diz se a máscara de sinais foi salva.
const MARCA: u64 = 0x6170_6B73_6869_6D00;

unsafe extern "C" fn salvar_mascara(bloco: *mut [u64; 32]) {
    // SAFETY: o bloco é o jmp_buf do app, de 32 palavras.
    unsafe {
        (*bloco)[0] = MARCA | 1;
        (*bloco)[1] = sinais::mudar_mascara(None).unwrap_or(0);
    }
}

unsafe extern "C" fn conferir_e_restaurar_mascara(bloco: *const [u64; 32]) {
    // SAFETY: como em `salvar_mascara`.
    let (marca, mascara) = unsafe { ((*bloco)[0], (*bloco)[1]) };
    if marca & !1 != MARCA {
        registro::fatal("setjmp cookie mismatch");
    }
    if marca & 1 == 1 && sinais::mudar_mascara(Some((Mudanca::Trocar, mascara))).is_err() {
        registro::recusar("longjmp: a mascara de sinais nao foi restaurada");
    }
}

/// Guarda os registradores no bloco em x0 e volta com 0.
macro_rules! guardar_registradores {
    () => {
        "
        mov x2, sp
        stp x19, x20, [x0, #16]
        stp x21, x22, [x0, #32]
        stp x23, x24, [x0, #48]
        stp x25, x26, [x0, #64]
        stp x27, x28, [x0, #80]
        stp x29, x30, [x0, #96]
        str x2, [x0, #112]
        stp d8, d9, [x0, #120]
        stp d10, d11, [x0, #136]
        stp d12, d13, [x0, #152]
        stp d14, d15, [x0, #168]
        mov w0, #0
        ret
        "
    };
}

/// # Safety
/// Como `setjmp(3)`, chamada pela ABI do Android.
#[unsafe(naked)]
unsafe extern "C" fn setjmp(bloco: *mut [u64; 32]) -> i32 {
    core::arch::naked_asm!(
        "stp x0, x30, [sp, #-16]!",
        "bl {salvar}",
        "ldp x0, x30, [sp], #16",
        guardar_registradores!(),
        salvar = sym salvar_mascara,
    )
}

/// O `setjmp` que não salva a máscara de sinais.
///
/// # Safety
/// Como `_setjmp(3)`, chamada pela ABI do Android.
#[unsafe(naked)]
unsafe extern "C" fn _setjmp(bloco: *mut [u64; 32]) -> i32 {
    core::arch::naked_asm!(
        "movz x2, #{baixa}",
        "movk x2, #{segunda}, lsl #16",
        "movk x2, #{terceira}, lsl #32",
        "movk x2, #{alta}, lsl #48",
        "str x2, [x0]",
        guardar_registradores!(),
        baixa = const MARCA & 0xFFFF,
        segunda = const MARCA >> 16 & 0xFFFF,
        terceira = const MARCA >> 32 & 0xFFFF,
        alta = const MARCA >> 48,
    )
}

/// Volta ao ponto do `setjmp`, que devolve `valor`, ou 1 se ele for 0.
///
/// # Safety
/// Como `longjmp(3)`: a função que chamou `setjmp` ainda não voltou.
#[unsafe(naked)]
unsafe extern "C" fn longjmp(bloco: *const [u64; 32], valor: i32) {
    core::arch::naked_asm!(
        "stp x0, x1, [sp, #-16]!",
        "bl {restaurar}",
        "ldp x0, x1, [sp], #16",
        "ldp x19, x20, [x0, #16]",
        "ldp x21, x22, [x0, #32]",
        "ldp x23, x24, [x0, #48]",
        "ldp x25, x26, [x0, #64]",
        "ldp x27, x28, [x0, #80]",
        "ldp x29, x30, [x0, #96]",
        "ldr x2, [x0, #112]",
        "mov sp, x2",
        "ldp d8, d9, [x0, #120]",
        "ldp d10, d11, [x0, #136]",
        "ldp d12, d13, [x0, #152]",
        "ldp d14, d15, [x0, #168]",
        "cmp w1, #0",
        "csinc w0, w1, wzr, ne",
        "ret",
        restaurar = sym conferir_e_restaurar_mascara,
    )
}

// Ver `fluxos::exportacoes` sobre o `inline`.
#[inline(never)]
pub fn exportacoes() -> Vec<Exportacao> {
    tabela! {
        "_longjmp" => longjmp,
        "_setjmp" => _setjmp,
        "longjmp" => longjmp,
        "setjmp" => setjmp,
    }
}

#[cfg(test)]
mod testes;
