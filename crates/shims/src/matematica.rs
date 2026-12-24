// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `libm`. Quase tudo é a função do hospedeiro, que tem a mesma ABI e não define errno em nenhum dos
//! dois sistemas. Ficam aqui o que o macOS não tem ou define diferente.

use host::sistema::direto;

use crate::decimal;
use crate::exportacao::{Exportacao, tabela};
use crate::numeros::{LongoEmRegistrador, do_registrador, em_registrador};
use crate::variadicas::RealLongo;

#[cfg_attr(target_arch = "aarch64", path = "matematica/arm64.rs")]
#[cfg_attr(target_arch = "x86_64", path = "matematica/x86_64.rs")]
mod do_processador;
use do_processador::{gravar_estado, ler_estado};

unsafe extern "C" fn sincos(angulo: f64, seno: *mut f64, cosseno: *mut f64) {
    // SAFETY: como sincos(3): os dois destinos são graváveis.
    unsafe {
        *seno = angulo.sin();
        *cosseno = angulo.cos();
    }
}

unsafe extern "C" fn sincosf(angulo: f32, seno: *mut f32, cosseno: *mut f32) {
    // SAFETY: como sincosf(3): os dois destinos são graváveis.
    unsafe {
        *seno = angulo.sin();
        *cosseno = angulo.cos();
    }
}

/// O expoente binário. Para zero e para NaN, `FP_ILOGB0` e `FP_ILOGBNAN` do Android, que não são os
/// do macOS.
extern "C" fn ilogb(valor: f64) -> i32 {
    const DE_ZERO: i32 = -i32::MAX;
    const DE_NAN: i32 = i32::MAX;
    if valor == 0.0 {
        return DE_ZERO;
    }
    if !valor.is_finite() {
        return DE_NAN;
    }
    let bits = valor.abs().to_bits();
    match (bits >> 52) as i32 {
        // Subnormal: o expoente é o do bit mais alto da fração.
        0 => -1011 - bits.leading_zeros() as i32,
        expoente => expoente - 1023,
    }
}

#[expect(
    improper_ctypes_definitions,
    reason = "o vetor de 128 bits vai no registrador, como o long double do Android"
)]
extern "C" fn sqrtl(valor: LongoEmRegistrador) -> LongoEmRegistrador {
    em_registrador(decimal::raiz(RealLongo(do_registrador(valor))).0)
}

/// Os bits de exceção do estado do ponto flutuante, os números de `FE_*` do Android.
const EXCECOES: u64 = 0x9F;

extern "C" fn feclearexcept(excecoes: i32) -> i32 {
    let novo = ler_estado() & !(excecoes as u64 & EXCECOES);
    gravar_estado(novo);
    0
}

extern "C" fn fetestexcept(excecoes: i32) -> i32 {
    (ler_estado() & excecoes as u64 & EXCECOES) as i32
}

pub fn exportacoes() -> Vec<Exportacao> {
    let mut funcoes = tabela! {
        "feclearexcept" => feclearexcept,
        "fetestexcept" => fetestexcept,
        "ilogb" => ilogb,
        "sincos" => sincos,
        "sincosf" => sincosf,
        "sqrtl" => sqrtl,
    };
    funcoes.extend(
        direto::da_libm::funcoes()
            .into_iter()
            .map(|(nome, endereco)| Exportacao { nome, endereco }),
    );
    funcoes
}

#[cfg(test)]
mod testes;
