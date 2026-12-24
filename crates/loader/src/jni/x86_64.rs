// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O que falta do repasse das funções da JNI em x86_64.

use host::falta::parar_no_processador;

macro_rules! repasse_que_falta {
    ($($nome:ident),+ $(,)?) => {$(
        pub unsafe extern "C" fn $nome<const POSICAO: usize>() {
            parar_no_processador(concat!("jni::", stringify!($nome)))
        }
    )+};
}

repasse_que_falta!(
    repasse,
    repasse_com_boolean,
    repasse_com_byte,
    repasse_com_char,
    repasse_com_short
);
