// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O resultado das chamadas do POSIX, com o erro do Android.

use super::{Resultado, ultimo_erro};
use crate::constantes;

/// O resultado de uma chamada que devolve -1 na falha.
pub(super) fn conferir(resultado: i32) -> Resultado<i32> {
    if resultado == -1 {
        Err(ultimo_erro())
    } else {
        Ok(resultado)
    }
}

/// Como `conferir`, para as que devolvem um tamanho.
pub(super) fn conferir_tamanho(resultado: isize) -> Resultado<usize> {
    usize::try_from(resultado).map_err(|_| ultimo_erro())
}

/// O resultado de uma chamada que devolve o próprio errno, como as de `pthread`.
pub(super) fn conferir_codigo(codigo: i32) -> Resultado<()> {
    if codigo == 0 {
        Ok(())
    } else {
        Err(constantes::errno_para_android(codigo))
    }
}
