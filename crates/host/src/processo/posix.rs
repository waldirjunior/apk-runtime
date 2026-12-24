// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O processo no POSIX.

use crate::constantes::{self, Categoria};

pub fn pid() -> i32 {
    // SAFETY: getpid não tem pré-condição.
    unsafe { libc::getpid() }
}

/// Envia o sinal (número do Android) a um processo; devolve o errno do Android na falha.
pub fn enviar_sinal(pid: i32, sinal_android: i32) -> Result<(), i32> {
    let sinal = constantes::para_hospedeiro(Categoria::Sinal, sinal_android)
        .map_err(constantes::errno_para_android)?;
    // SAFETY: kill só recebe números; o resultado diz se o sinal foi entregue.
    if unsafe { libc::kill(pid, sinal) } == 0 {
        Ok(())
    } else {
        let errno = std::io::Error::last_os_error()
            .raw_os_error()
            .unwrap_or(libc::EINVAL);
        Err(constantes::errno_para_android(errno))
    }
}

pub fn usuario_do_hospedeiro() -> u32 {
    // SAFETY: getuid não tem pré-condição.
    unsafe { libc::getuid() }
}

pub fn grupo_do_hospedeiro() -> u32 {
    // SAFETY: getgid não tem pré-condição.
    unsafe { libc::getgid() }
}
