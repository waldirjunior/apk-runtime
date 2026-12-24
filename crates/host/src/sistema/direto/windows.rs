// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta das funções diretas no Windows.

pub mod da_libc {
    use crate::falta::falta;

    falta! {
        "sistema::direto::da_libc";
        pub fn funcoes() -> Vec<(&'static str, usize)>;
    }
}

pub mod da_libm {
    use crate::falta::falta;

    falta! {
        "sistema::direto::da_libm";
        pub fn funcoes() -> Vec<(&'static str, usize)>;
    }
}
