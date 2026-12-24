// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Descritores de arquivo do processo. O número deles é o que o Android vê; quem é dono de um usa
//! [`Descritor`], que o fecha no fim.

#[cfg_attr(unix, path = "descritores/posix.rs")]
#[cfg_attr(windows, path = "descritores/windows.rs")]
mod do_sistema;

pub use do_sistema::{Descritor, duplicar, fechar, numero};
