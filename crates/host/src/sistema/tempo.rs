// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Relógios e espera por tempo.

#[cfg_attr(target_os = "macos", path = "tempo/macos.rs")]
#[cfg_attr(target_os = "linux", path = "tempo/linux.rs")]
#[cfg_attr(target_os = "windows", path = "tempo/windows.rs")]
mod do_sistema;

#[cfg(unix)]
pub(super) mod posix;

pub use do_sistema::{dormir, ler, monotonico_ns};
