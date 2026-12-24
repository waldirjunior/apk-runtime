// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O processo e a máquina: identidade, ambiente, consumo, CPUs, aleatórios e fim.

#[cfg_attr(target_os = "macos", path = "processo/macos.rs")]
#[cfg_attr(target_os = "linux", path = "processo/linux.rs")]
#[cfg_attr(target_os = "windows", path = "processo/windows.rs")]
mod do_sistema;

#[cfg(unix)]
mod posix;

pub use do_sistema::{
    abortar, aleatorios, ao_terminar, consumo, consumo_da_thread, cpu_tem, limite_do_sistema,
    terminar, terminar_ja, variavel,
};

pub fn id() -> i32 {
    crate::processo::pid()
}

/// O uid do Android do processo (ADR 0012).
pub fn uid() -> u32 {
    crate::fachada::do_processo().uid()
}

/// O uid do Android de um uid do hospedeiro: o do usuário é o do app.
pub fn uid_para_android(hospedeiro: u32) -> u32 {
    crate::fachada::do_processo().uid_para_android(hospedeiro)
}

/// O consumo de recursos. Os tempos são segundos e microssegundos; a memória, em bytes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Consumo {
    pub no_usuario: (i64, i64),
    pub no_sistema: (i64, i64),
    pub maior_memoria: i64,
    pub faltas_leves: i64,
    pub faltas_pesadas: i64,
    pub trocas: i64,
    pub blocos_lidos: i64,
    pub blocos_escritos: i64,
    pub mensagens_enviadas: i64,
    pub mensagens_recebidas: i64,
    pub sinais: i64,
    pub trocas_voluntarias: i64,
    pub trocas_forcadas: i64,
}
