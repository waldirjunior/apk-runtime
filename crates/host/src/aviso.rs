// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Um aviso do Runtime ao usuário, com um botão, que não espera resposta. Só para quem abriu o app sem
//! um terminal, onde a saída de erro não aparece.

#[cfg_attr(target_os = "macos", path = "aviso/macos.rs")]
#[cfg_attr(target_os = "linux", path = "aviso/linux.rs")]
#[cfg_attr(target_os = "windows", path = "aviso/windows.rs")]
mod do_sistema;

#[cfg(test)]
#[path = "aviso/linux.rs"]
mod no_linux;

pub use do_sistema::{mostrar, mostrar_e_esperar};

#[cfg(test)]
mod testes {
    use super::no_linux;

    #[test]
    #[should_panic(expected = "aviso::mostrar_e_esperar: não existe")]
    fn sem_o_aviso_que_espera_a_falta_dele_tem_nome() {
        no_linux::mostrar_e_esperar("título", "texto");
    }

    #[test]
    #[should_panic(expected = "aviso::mostrar: não existe")]
    fn sem_o_aviso_a_falta_dele_tem_nome() {
        no_linux::mostrar("título", "texto");
    }
}
