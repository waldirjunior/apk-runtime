// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Os sinais do POSIX.

use super::super::{Resultado, conferir_codigo, traduzir};
use crate::constantes::Categoria;

/// Manda o sinal à thread que chama.
pub fn levantar(sinal_android: i32) -> Resultado<()> {
    let sinal = traduzir(Categoria::Sinal, sinal_android)?;
    // SAFETY: o número é de um sinal do hospedeiro, ou 0, que só confere.
    conferir_codigo(unsafe { libc::pthread_kill(libc::pthread_self(), sinal) })
}
