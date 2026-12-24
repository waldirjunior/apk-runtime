// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Sinais do processo. Os números, a máscara e os sinalizadores são os do Android: no conjunto, o
//! sinal `n` é o bit `n - 1`.

#[cfg_attr(target_os = "macos", path = "sinais/macos.rs")]
#[cfg_attr(target_os = "linux", path = "sinais/linux.rs")]
#[cfg_attr(target_os = "windows", path = "sinais/windows.rs")]
mod do_sistema;

#[cfg(unix)]
mod posix;

pub use do_sistema::{levantar, mudar_mascara, tratar};

/// Um sinal de outro processo ou de um filho, com os registradores da thread no ponto em que ela foi
/// interrompida.
#[derive(Clone, Copy, Debug)]
pub struct Recebido {
    pub sinal: i32,
    /// `SI_USER` ou, de um filho, `CLD_*`: os números são os mesmos nos dois sistemas.
    pub codigo: i32,
    pub errno: i32,
    pub pid: i32,
    /// O do hospedeiro.
    pub uid: u32,
    /// De um filho, o código com que ele saiu, ou o sinal que o parou ou o encerrou.
    pub estado: i32,
    /// x0 a x30.
    pub gerais: [u64; 31],
    pub sp: u64,
    pub pc: u64,
    pub pstate: u64,
}

/// O que fazer com um sinal.
#[derive(Clone, Copy, Debug)]
pub enum Acao {
    Padrao,
    Ignorar,
    /// Roda na thread interrompida: só pode fazer o que um tratador de sinal pode.
    Tratar(fn(&Recebido)),
}

/// Os `SA_*` que mudam a entrega.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Entrega {
    pub na_pilha_alternativa: bool,
    pub refaz_chamadas: bool,
    pub sem_adiar: bool,
    pub uma_vez: bool,
    pub sem_aviso_de_filho_parado: bool,
    pub sem_filho_zumbi: bool,
}

/// Como a máscara da thread muda.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mudanca {
    Bloquear,
    Liberar,
    Trocar,
}
