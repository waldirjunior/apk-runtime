// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Espera por endereço, a primitiva sobre a qual os shims fazem mutex, variável de condição, trava
//! de leitura e escrita, `pthread_once`, semáforo e `futex`.

#[cfg_attr(target_os = "macos", path = "espera/macos.rs")]
#[cfg_attr(target_os = "linux", path = "espera/linux.rs")]
#[cfg_attr(target_os = "windows", path = "espera/windows.rs")]
mod do_sistema;

pub use do_sistema::{acordar, acordar_todas, esperar};

/// Por que a espera terminou.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fim {
    /// Alguém acordou a thread, ou o valor mudou antes de ela dormir.
    Acordada,
    /// O valor já era outro na chamada.
    OutroValor,
    TempoEsgotado,
    /// Um sinal interrompeu a espera.
    Interrompida,
}
