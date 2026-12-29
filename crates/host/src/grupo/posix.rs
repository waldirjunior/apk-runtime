// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O grupo de processos do POSIX.

use std::ffi::c_int;
use std::io;
use std::os::unix::process::CommandExt;
use std::process::Command;

const SIGKILL: c_int = 9;
const SIGTERM: c_int = 15;

unsafe extern "C" {
    fn kill(processo: c_int, sinal: c_int) -> c_int;
}

/// O comando num grupo dele, que leva o número do primeiro processo.
pub fn a_parte(comando: &mut Command) -> io::Result<&mut Command> {
    Ok(comando.process_group(0))
}

pub fn pedir_o_fim(grupo: u32) {
    sinal(grupo, SIGTERM);
}

pub fn encerrar(grupo: u32) {
    sinal(grupo, SIGKILL);
}

pub fn existe(grupo: u32) -> bool {
    sinal(grupo, 0)
}

fn sinal(grupo: u32, sinal: c_int) -> bool {
    // SAFETY: a chamada só recebe números. O negativo é o do grupo, que é de quem o abriu.
    unsafe { kill(-(grupo as c_int), sinal) == 0 }
}
