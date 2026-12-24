// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O processo do app, para os nativos de `android.os.Process` e a identidade de chamada do binder
//! (ADR 0010).

#[cfg_attr(target_os = "macos", path = "processo/macos.rs")]
#[cfg_attr(target_os = "linux", path = "processo/linux.rs")]
#[cfg_attr(target_os = "windows", path = "processo/windows.rs")]
mod do_sistema;

#[cfg(unix)]
mod posix;

pub use do_sistema::{
    definir_nome_da_thread, definir_prioridade_da_thread, devolver_memoria, enviar_sinal,
    grupo_do_hospedeiro, pid, usuario_do_hospedeiro,
};

/// O uid do Android do processo, o da fachada (ADR 0012): o do app da Instalação.
pub fn uid() -> i32 {
    crate::fachada::do_processo().uid() as i32
}

#[cfg(test)]
mod testes {
    use super::*;

    const SIGUSR2_DO_ANDROID: i32 = 12;
    const ESRCH_DO_ANDROID: i32 = 3;
    const EINVAL_DO_ANDROID: i32 = 22;

    #[test]
    fn sinal_traduzido_chega_ao_proprio_processo() {
        // SAFETY: ignorar SIGUSR2 neste processo de teste não afeta os outros testes.
        unsafe { libc::signal(libc::SIGUSR2, libc::SIG_IGN) };
        assert_eq!(enviar_sinal(pid(), SIGUSR2_DO_ANDROID), Ok(()));
    }

    #[test]
    fn processo_inexistente_e_sinal_invalido_dao_o_errno_do_android() {
        assert_eq!(enviar_sinal(i32::MAX, 0), Err(ESRCH_DO_ANDROID));
        assert_eq!(enviar_sinal(pid(), 1000), Err(EINVAL_DO_ANDROID));
    }
}
