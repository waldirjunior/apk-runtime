// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `setjmp` e `longjmp`. O `jmp_buf` do Android tem 32 palavras; o do macOS, 48: usar as funções do
//! hospedeiro escreveria fora do bloco do app.
//!
//! O bloco guarda uma marca com o bit de "máscara salva", a máscara de sinais e os registradores que a
//! ABI manda preservar.

use host::sistema::sinais::{self, Mudanca};

use crate::exportacao::{Exportacao, tabela};
use crate::registro;

#[cfg_attr(target_arch = "aarch64", path = "saltos/arm64.rs")]
#[cfg_attr(target_arch = "x86_64", path = "saltos/x86_64.rs")]
mod do_processador;
use do_processador::{_setjmp, longjmp, setjmp};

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
