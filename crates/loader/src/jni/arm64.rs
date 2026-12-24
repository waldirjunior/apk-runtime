// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! O repasse de uma função da JNI ao ART em arm64: o ambiente do app está em x0.

/// Troca o ambiente e salta para a função do ART na posição (em bytes) da tabela dela.
#[unsafe(naked)]
pub unsafe extern "C" fn repasse<const POSICAO: usize>() {
    core::arch::naked_asm!(
        "ldr x0, [x0, #8]",
        "ldr x16, [x0]",
        "ldr x16, [x16, #{posicao}]",
        "br x16",
        posicao = const POSICAO,
    )
}

macro_rules! repasse_com_extensao {
    ($($nome:ident: $extensao:literal),+ $(,)?) => {$(
        /// O repasse que antes estende a 32 bits o quarto argumento.
        #[unsafe(naked)]
        pub unsafe extern "C" fn $nome<const POSICAO: usize>() {
            core::arch::naked_asm!(
                $extensao,
                "ldr x0, [x0, #8]",
                "ldr x16, [x0]",
                "ldr x16, [x16, #{posicao}]",
                "br x16",
                posicao = const POSICAO,
            )
        }
    )+};
}

repasse_com_extensao!(
    repasse_com_boolean: "uxtb w3, w3",
    repasse_com_byte: "sxtb w3, w3",
    repasse_com_char: "uxth w3, w3",
    repasse_com_short: "sxth w3, w3",
);
